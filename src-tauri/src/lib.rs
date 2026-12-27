mod auto_backup;
mod database;
mod data;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use argon2::{password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString}, Argon2};
use rand_core::OsRng;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

const MAX_LOGIN_FAILURES: i64 = 5;
const LOCK_SECONDS: u64 = 15 * 60;
const CURRENT_SCHEMA_VERSION: i64 = 15;
// Oldest schema whose backups can be restored; initialization then applies the later migrations.
const MIN_RESTORABLE_SCHEMA_VERSION: i64 = 4;
const PRIVATE_NOTES_TABLES: [&str; 4] = ["private_notes_keyring", "private_notes_recovery", "private_notes_grants", "patient_private_notes"];
const RESTORE_CONFIRMATION: &str = "DELETE";
// Fail-closed marker written before a workspace reset moves any database file. It survives a
// rollback that could not be guaranteed, so a restart or retry refuses to open a partial
// database instead of initializing a fresh workspace over moved-away data.
const RECOVERY_MARKER: &str = "recovery-incomplete.flag";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SafeUser { id: String, display_name: String, username: String, role: String, avatar_data_url: Option<String>, profile_phone: Option<String>, profile_bio: Option<String> }
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuthStatus { requires_setup: bool, authenticated: bool, user: Option<SafeUser> }
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupInfo { name: String, kind: &'static str, created_at: Option<u64>, size_bytes: Option<u64> }
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SafeStaff { id: String, display_name: String, username: String, role: String, is_active: bool, has_credentials: bool, created_at: String, updated_at: String }
struct AuthState(Mutex<Option<SafeUser>>);

fn epoch() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() }
fn timestamp_millis() -> u128 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() }
fn now() -> String { epoch().to_string() }
fn normalize_username(value: &str) -> String { value.trim().to_lowercase() }
fn valid_username(value: &str) -> bool { let n = value.len(); n >= 3 && n <= 50 && value.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-')) }
fn valid_password(value: &str) -> bool { (10..=200).contains(&value.chars().count()) }
fn open_db(app: &AppHandle) -> Result<Connection, String> {
  app.state::<database::Startup>().0.clone()?;
  if !*app.state::<database::Ready>().0.lock().map_err(|_| "DATABASE_UNAVAILABLE")? { return Err("DATABASE_NOT_INITIALIZED".into()); }
  database::open_existing(&local_db_path(app)?)
}
fn local_db_path(app: &AppHandle) -> Result<PathBuf, String> {
  let dir = app.path().app_data_dir().map_err(|_| "DATABASE_RECOVERY_UNAVAILABLE")?;
  std::fs::create_dir_all(&dir).map_err(|_| "DATABASE_RECOVERY_UNAVAILABLE")?;
  Ok(dir.join("clinic-desk.db"))
}
fn required(db: &Connection) -> Result<bool, String> { db.query_row("SELECT NOT EXISTS(SELECT 1 FROM staff_users WHERE is_active = 1 AND length(trim(password_hash)) > 0)", [], |r| r.get(0)).map_err(|_| "AUTH_UNAVAILABLE".into()) }
fn audit_event(db: &Connection, actor: Option<&str>, action: &str, entity_type: &str, entity_id: &str, details_json: Option<&str>) -> Result<(), String> {
  db.execute("INSERT INTO audit_log (id, actor_staff_user_id, action, entity_type, entity_id, details_json, created_at) VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?4, ?5, ?6)", params![actor, action, entity_type, entity_id, details_json, now()]).map_err(|_| "AUTH_UNAVAILABLE")?; Ok(())
}
fn audit(db: &Connection, actor: Option<&str>, action: &str, entity: &str) -> Result<(), String> {
  audit_event(db, actor, action, "staff_user", entity, None)
}
fn lookup_active(db: &Connection, id: &str) -> Result<Option<SafeUser>, String> {
  db.query_row("SELECT id, display_name, username, role, avatar_data_url, profile_phone, profile_bio FROM staff_users WHERE id=?1 AND is_active=1 AND length(trim(password_hash))>0", [id], |r| Ok(SafeUser { id:r.get(0)?, display_name:r.get(1)?, username:r.get(2)?, role:r.get(3)?, avatar_data_url:r.get(4)?, profile_phone:r.get(5)?, profile_bio:r.get(6)? })).optional().map_err(|_| "AUTH_UNAVAILABLE".into())
}
fn start_session(db: &Connection, user: &SafeUser) -> Result<(), String> {
  let days: u64 = db.query_row("SELECT COALESCE(session_expiry_days, 30) FROM clinic_settings WHERE id='default'", [], |r| r.get(0)).unwrap_or(30);
  db.execute("INSERT OR REPLACE INTO auth_sessions (id, staff_user_id, expires_at, created_at) VALUES ('local', ?1, ?2, ?3)", params![user.id, epoch().saturating_add(days.saturating_mul(86_400)), now()]).map_err(|_| "AUTH_UNAVAILABLE")?; Ok(())
}
fn saved_session(db: &Connection) -> Result<Option<SafeUser>, String> {
  let id: Option<String> = db.query_row("SELECT staff_user_id FROM auth_sessions WHERE id='local' AND expires_at > ?1", [epoch()], |r| r.get(0)).optional().map_err(|_| "AUTH_UNAVAILABLE")?;
  db.execute("DELETE FROM auth_sessions WHERE expires_at <= ?1", [epoch()]).map_err(|_| "AUTH_UNAVAILABLE")?;
  match id { Some(value) => lookup_active(db, &value), None => Ok(None) }
}
// The persisted `auth_sessions` row is the authority for the native session; the in-memory entry is
// only a cache. Every resolution re-reads the persisted session, so a cached user is accepted only
// while its saved session is still present and unexpired, and the cache is cleared whenever that
// session is missing, expired, revoked, or belongs to a now-inactive/uncredentialed staff record.
// All clinic data access uses this native boundary. Direct disk access remains outside it.
fn resolve_session_user(db: &Connection, cache: &Mutex<Option<SafeUser>>) -> Result<Option<SafeUser>, String> {
  let user = saved_session(db)?;
  *cache.lock().map_err(|_| "AUTH_UNAVAILABLE")? = user.clone();
  Ok(user)
}

// --- Staff credential and access helpers -------------------------------------------------

fn hash_password(password: &str) -> Result<String, String> {
  let salt = SaltString::generate(&mut OsRng);
  Argon2::default().hash_password(password.as_bytes(), &salt).map(|value| value.to_string()).map_err(|_| "STAFF_UNAVAILABLE".into())
}

// Verifies a password and counts failures toward the shared sign-in lockout.
fn verify_password_with_lockout(db: &Connection, id: &str, password: &str) -> Result<(), String> {
  let row: Option<(String, i64, Option<String>)> = db.query_row("SELECT password_hash,failed_login_count,locked_until FROM staff_users WHERE id=?1 AND is_active=1 AND length(trim(password_hash))>0", [id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|_| "AUTH_UNAVAILABLE")?;
  let Some((hash,failures,locked)) = row else { return Err("AUTH_INVALID_CREDENTIALS".into()) };
  if locked.and_then(|v| v.parse::<u64>().ok()).is_some_and(|v| v > epoch()) { return Err("AUTH_ACCOUNT_LOCKED".into()); }
  let valid = PasswordHash::new(&hash).ok().and_then(|h| Argon2::default().verify_password(password.as_bytes(), &h).ok()).is_some();
  if !valid { let next = failures + 1; let until = (next >= MAX_LOGIN_FAILURES).then(|| (epoch()+LOCK_SECONDS).to_string()); db.execute("UPDATE staff_users SET failed_login_count=?1, locked_until=?2, updated_at=?3 WHERE id=?4", params![next,until,now(),id]).map_err(|_| "AUTH_UNAVAILABLE")?; let code = if next >= MAX_LOGIN_FAILURES { "AUTH_ACCOUNT_LOCKED" } else { "AUTH_INVALID_CREDENTIALS" }; return Err(code.into()); }
  db.execute("UPDATE staff_users SET failed_login_count=0, locked_until=NULL WHERE id=?1", [id]).map_err(|_| "AUTH_UNAVAILABLE")?;
  Ok(())
}

fn invalidate_staff_sessions(db: &Connection, staff_user_id: &str) -> Result<(), String> {
  db.execute("DELETE FROM auth_sessions WHERE staff_user_id=?1", [staff_user_id]).map_err(|_| "STAFF_UNAVAILABLE".to_string())?;
  Ok(())
}

fn active_credentialed_admin_count(db: &Connection) -> Result<i64, String> {
  db.query_row("SELECT count(*) FROM staff_users WHERE role='admin' AND is_active=1 AND length(trim(password_hash))>0", [], |r| r.get(0)).map_err(|_| "STAFF_UNAVAILABLE".into())
}

fn remaining_credentialed_admins(db: &Connection, exclude_id: &str) -> Result<i64, String> {
  db.query_row("SELECT count(*) FROM staff_users WHERE id<>?1 AND role='admin' AND is_active=1 AND length(trim(password_hash))>0", [exclude_id], |r| r.get(0)).map_err(|_| "STAFF_UNAVAILABLE".into())
}

fn staff_is_active(db: &Connection, id: &str) -> Result<bool, String> {
  db.query_row("SELECT EXISTS(SELECT 1 FROM staff_users WHERE id=?1 AND is_active=1)", [id], |r| r.get::<_, i64>(0)).map(|value| value == 1).map_err(|_| "STAFF_UNAVAILABLE".into())
}

fn staff_has_credentials(db: &Connection, id: &str) -> Result<bool, String> {
  db.query_row("SELECT EXISTS(SELECT 1 FROM staff_users WHERE id=?1 AND is_active=1 AND length(trim(password_hash))>0)", [id], |r| r.get::<_, i64>(0)).map(|value| value == 1).map_err(|_| "STAFF_UNAVAILABLE".into())
}

fn normalize_staff_role(role: &str) -> Option<String> {
  match role.trim().to_lowercase().as_str() {
    "admin" => Some("admin".into()),
    "doctor" | "practitioner" => Some("doctor".into()),
    "receptionist" => Some("receptionist".into()),
    _ => None,
  }
}

fn staff_exists(db: &Connection, id: &str) -> Result<bool, String> {
  db.query_row("SELECT EXISTS(SELECT 1 FROM staff_users WHERE id=?1)", [id], |r| r.get::<_, i64>(0)).map(|value| value == 1).map_err(|_| "STAFF_UNAVAILABLE".into())
}

fn staff_username_taken(db: &Connection, username: &str, exclude_id: Option<&str>) -> Result<bool, String> {
  match exclude_id {
    Some(id) => db.query_row("SELECT EXISTS(SELECT 1 FROM staff_users WHERE username=?1 AND id<>?2)", params![username, id], |r| r.get::<_, i64>(0)).map(|value| value == 1),
    None => db.query_row("SELECT EXISTS(SELECT 1 FROM staff_users WHERE username=?1)", [username], |r| r.get::<_, i64>(0)).map(|value| value == 1),
  }.map_err(|_| "STAFF_UNAVAILABLE".into())
}

fn assert_credentialed_admin_retained(db: &Connection, target_id: &str, new_role: &str, new_active: bool) -> Result<(), String> {
  let current: Option<(String, i64)> = db.query_row("SELECT role, is_active FROM staff_users WHERE id=?1", [target_id], |r| Ok((r.get(0)?, r.get(1)?))).optional().map_err(|_| "STAFF_UNAVAILABLE")?;
  let Some((current_role, current_active)) = current else { return Err("STAFF_NOT_FOUND".into()); };
  let was_credentialed_admin = current_role == "admin" && current_active == 1 && staff_has_credentials(db, target_id)?;
  let remains_credentialed_admin = new_role == "admin" && new_active;
  if was_credentialed_admin && !remains_credentialed_admin && remaining_credentialed_admins(db, target_id)? == 0 { return Err("STAFF_LAST_ADMIN_REQUIRED".into()); }
  Ok(())
}

fn lookup_staff(db: &Connection, id: &str) -> Result<Option<SafeStaff>, String> {
  db.query_row("SELECT id, display_name, username, role, is_active, (length(trim(COALESCE(password_hash, ''))) > 0), created_at, updated_at FROM staff_users WHERE id=?1", [id], |r| Ok(SafeStaff {
    id: r.get(0)?, display_name: r.get(1)?, username: r.get(2)?, role: r.get(3)?, is_active: r.get::<_, i64>(4)? == 1, has_credentials: r.get::<_, i64>(5)? == 1, created_at: r.get(6)?, updated_at: r.get(7)?,
  })).optional().map_err(|_| "STAFF_UNAVAILABLE".into())
}

// Resolves the caller from the saved session (never from a stale cache) and requires an admin role.
// A cached admin whose saved session expired or was revoked is refused and the stale cache cleared.
fn require_admin_session(db: &Connection, cache: &Mutex<Option<SafeUser>>) -> Result<SafeUser, String> {
  match resolve_session_user(db, cache)? {
    Some(user) if user.role == "admin" => Ok(user),
    _ => Err("DANGER_ZONE_FORBIDDEN".into()),
  }
}

fn require_admin_user(db: &Connection, state: &State<AuthState>) -> Result<SafeUser, String> {
  require_admin_session(db, &state.0)
}

fn require_admin_conn(app: &AppHandle, state: &State<AuthState>) -> Result<(Connection, SafeUser), String> {
  let db = open_db(app).map_err(|_| "DANGER_ZONE_FORBIDDEN")?;
  let user = require_admin_user(&db, state)?;
  Ok((db, user))
}

#[tauri::command]
fn auth_status(app: AppHandle, state: State<AuthState>) -> Result<AuthStatus, String> {
  let db = open_db(&app)?; let requires_setup = required(&db)?;
  let user = resolve_session_user(&db, &state.0)?;
  Ok(AuthStatus { requires_setup, authenticated: user.is_some(), user })
}
#[tauri::command]
fn current_user(app: AppHandle, state: State<AuthState>) -> Result<Option<SafeUser>, String> {
  let db = open_db(&app)?;
  resolve_session_user(&db, &state.0)
}
#[tauri::command]
fn bootstrap_first_admin(app: AppHandle, state: State<AuthState>, display_name: String, username: String, password: String, specialty_id: String) -> Result<SafeUser, String> {
  let user = bootstrap_first_admin_core(&mut open_db(&app)?, &display_name, &username, &password, &specialty_id)?;
  *state.0.lock().map_err(|_| "AUTH_UNAVAILABLE")? = Some(user.clone());
  Ok(user)
}
fn bootstrap_first_admin_core(db: &mut Connection, display_name: &str, username: &str, password: &str, specialty_id: &str) -> Result<SafeUser, String> {
  let name = display_name.trim().to_owned(); let username = normalize_username(&username);
  if name.is_empty() { return Err("AUTH_DISPLAY_NAME_REQUIRED".into()); }
  if !valid_username(&username) { return Err("AUTH_USERNAME_INVALID".into()); }
  if !valid_password(&password) { return Err("AUTH_PASSWORD_WEAK".into()); }
  if !data::specialties::known(specialty_id)? { return Err("SPECIALTY_INVALID".into()); }
  let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(|_| "AUTH_UNAVAILABLE")?;
  let exists: i64 = tx.query_row("SELECT count(*) FROM staff_users WHERE is_active=1 AND length(trim(password_hash))>0", [], |r| r.get(0)).map_err(|_| "AUTH_UNAVAILABLE")?;
  if exists > 0 { return Err("AUTH_SETUP_COMPLETE".into()); }
  let salt = SaltString::generate(&mut OsRng);
  let hash = Argon2::default().hash_password(password.as_bytes(), &salt).map_err(|_| "AUTH_UNAVAILABLE")?.to_string();
  let id = format!("staff-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()); let stamp = now();
  tx.execute("INSERT INTO staff_users (id, username, password_hash, display_name, role, is_active, created_at, updated_at, password_updated_at) VALUES (?1, ?2, ?3, ?4, 'admin', 1, ?5, ?5, ?5)", params![id, username, hash, name, stamp]).map_err(|_| "AUTH_USERNAME_TAKEN")?;
  data::specialties::bootstrap(&tx, specialty_id)?;
  audit(&tx, Some(&id), "auth.bootstrap", &id)?;
  let user = SafeUser { id, display_name:name, username, role:"admin".into(), avatar_data_url:None, profile_phone:None, profile_bio:None };
  start_session(&tx, &user)?;
  tx.commit().map_err(|_| "AUTH_UNAVAILABLE")?;
  Ok(user)
}
#[tauri::command]
fn sign_in(app: AppHandle, state: State<AuthState>, notes: State<data::private_notes::NotesState>, username: String, password: String) -> Result<SafeUser, String> {
  let db = open_db(&app)?; let username = normalize_username(&username);
  let row: Option<(String,String,String,String)> = db.query_row("SELECT id,display_name,username,role FROM staff_users WHERE username=?1 AND is_active=1 AND length(trim(password_hash))>0", [username], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(|_| "AUTH_UNAVAILABLE")?;
  let Some((id,name,username,role)) = row else { return Err("AUTH_INVALID_CREDENTIALS".into()) };
  verify_password_with_lockout(&db, &id, &password)?;
  data::private_notes::forget(&notes.0)?;
  db.execute("UPDATE staff_users SET failed_login_count=0, locked_until=NULL, updated_at=?1 WHERE id=?2", params![now(),id]).map_err(|_| "AUTH_UNAVAILABLE")?; audit(&db, Some(&id), "auth.sign_in", &id)?;
  let user=SafeUser{id,display_name:name,username,role,avatar_data_url:None,profile_phone:None,profile_bio:None}; start_session(&db, &user)?; *state.0.lock().map_err(|_| "AUTH_UNAVAILABLE")?=Some(user.clone()); Ok(user)
}
#[tauri::command]
fn sign_out(app: AppHandle, state: State<AuthState>, notes: State<data::private_notes::NotesState>) -> Result<(), String> { data::private_notes::forget(&notes.0)?; let db=open_db(&app)?; db.execute("DELETE FROM auth_sessions WHERE id='local'", []).map_err(|_| "AUTH_UNAVAILABLE")?; if let Some(user)=state.0.lock().map_err(|_| "AUTH_UNAVAILABLE")?.take() { audit(&db,Some(&user.id),"auth.sign_out",&user.id)?; } Ok(()) }
#[tauri::command]
fn update_profile(app: AppHandle, state: State<AuthState>, display_name: String, profile_phone: Option<String>, profile_bio: Option<String>, avatar_data_url: Option<String>) -> Result<SafeUser, String> {
  let name = display_name.trim().to_owned(); if name.is_empty() { return Err("PROFILE_DISPLAY_NAME_REQUIRED".into()); }
  if avatar_data_url.as_ref().is_some_and(|value| !value.starts_with("data:image/") || value.len() > 2_800_000) { return Err("PROFILE_AVATAR_INVALID".into()); }
  let db = open_db(&app)?;
  // Require the saved session to still be valid; a cached profile user alone is not enough.
  let current = resolve_session_user(&db, &state.0)?.ok_or("AUTH_INVALID_CREDENTIALS")?;
  db.execute("UPDATE staff_users SET display_name=?1, profile_phone=?2, profile_bio=?3, avatar_data_url=?4, updated_at=?5 WHERE id=?6", params![name, profile_phone.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty()), profile_bio.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty()), avatar_data_url, now(), current.id]).map_err(|_| "AUTH_UNAVAILABLE")?;
  let user = lookup_active(&db, &current.id)?.ok_or("AUTH_UNAVAILABLE")?; *state.0.lock().map_err(|_| "AUTH_UNAVAILABLE")? = Some(user.clone()); Ok(user)
}
#[tauri::command]
fn change_password(app: AppHandle, state: State<AuthState>, current_password: String, new_password: String) -> Result<(), String> {
  change_password_core(&mut open_db(&app)?, &state.0, &current_password, &new_password)
}
fn change_password_core(db: &mut Connection, cache: &Mutex<Option<SafeUser>>, current_password: &str, new_password: &str) -> Result<(), String> {
  if !valid_password(new_password) { return Err("AUTH_PASSWORD_WEAK".into()); }
  let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(|_| "AUTH_UNAVAILABLE")?;
  // Require the saved session to still be valid; a cached profile user alone is not enough.
  let current = resolve_session_user(&tx, cache)?.ok_or("AUTH_INVALID_CREDENTIALS")?;
  let hash: String = tx.query_row("SELECT password_hash FROM staff_users WHERE id=?1 AND is_active=1", [&current.id], |r| r.get(0)).map_err(|_| "AUTH_INVALID_CREDENTIALS")?;
  let valid = PasswordHash::new(&hash).ok().and_then(|value| Argon2::default().verify_password(current_password.as_bytes(), &value).ok()).is_some();
  if !valid { return Err("AUTH_INVALID_CREDENTIALS".into()); }
  let next_hash = hash_password(new_password).map_err(|_| "AUTH_UNAVAILABLE")?;
  tx.execute("UPDATE staff_users SET password_hash=?1, password_updated_at=?2, updated_at=?2 WHERE id=?3", params![next_hash, now(), current.id]).map_err(|_| "AUTH_UNAVAILABLE")?;
  // Confidential-notes access is wrapped by the password, so both change together or not at all.
  data::private_notes::rewrap(&tx, &current.id, current_password, new_password)?;
  audit(&tx, Some(&current.id), "auth.change_password", &current.id)?;
  tx.commit().map_err(|_| "AUTH_UNAVAILABLE".into())
}

fn recovery_marker_path(app: &AppHandle) -> Result<PathBuf, String> {
  Ok(local_db_path(app)?.parent().ok_or("DATABASE_RECOVERY_UNAVAILABLE")?.join(RECOVERY_MARKER))
}
// Decides the fate of the fail-closed marker from the outcome of the guarded move. The marker is
// removed only when the workspace is provably intact (the move succeeded, or a partial move was
// fully rolled back). Any other error means the rollback could not be guaranteed, so the marker
// stays and the partial state can never be mistaken for a fresh workspace.
fn finalize_recovery_marker(marker: &Path, result: &Result<(), String>) {
  let intact = match result { Ok(()) => true, Err(code) => code == "RESTORE_UNAVAILABLE" };
  if intact { let _ = std::fs::remove_file(marker); }
}
// Writes the fail-closed marker before moving any file, then delegates to `stage_database_recovery`.
// A retry that finds the marker refuses to run, so a previously partial move is never resumed as if
// the workspace were empty.
fn guarded_stage_database_recovery(database_path: &Path, directory: &Path, backup_name: &str, marker: &Path) -> Result<(), String> {
  if marker.exists() { return Err("RESTORE_ROLLBACK_FAILED".into()); }
  std::fs::write(marker, b"1").map_err(|_| "RESTORE_UNAVAILABLE".to_string())?;
  let result = stage_database_recovery(database_path, directory, backup_name);
  finalize_recovery_marker(marker, &result);
  result
}
#[tauri::command]
fn reset_local_database(app: AppHandle, state: State<AuthState>, notes: State<data::private_notes::NotesState>) -> Result<String, String> {
  let ready = app.state::<database::Ready>();
  let mut initialized = ready.0.lock().map_err(|_| "DATABASE_RECOVERY_UNAVAILABLE")?;
  let database_path = local_db_path(&app)?;
  let marker = recovery_marker_path(&app)?;
  if marker.exists() { return Err("DATABASE_RECOVERY_ROLLBACK_INCOMPLETE".into()); }
  database::authorize_reset(&database_path, &state.0)?;
  if !database_path.exists() { return Ok(String::new()); }
  let backup_dir = database_path.parent().ok_or("DATABASE_RECOVERY_UNAVAILABLE")?.join("backups");
  std::fs::create_dir_all(&backup_dir).map_err(|_| "DATABASE_RECOVERY_UNAVAILABLE")?;
  let backup_name = unique_backup_name(&backup_dir);
  match guarded_stage_database_recovery(&database_path, &backup_dir, &backup_name, &marker) {
    Ok(()) => { *initialized = false; data::private_notes::forget(&notes.0)?; *state.0.lock().map_err(|_| "AUTH_UNAVAILABLE")? = None; Ok(backup_name) },
    Err(code) => Err(recovery_error(code)),
  }
}

fn backup_directory(app: &AppHandle) -> Result<PathBuf, String> {
  let database_path = local_db_path(app).map_err(|_| "BACKUP_UNAVAILABLE")?;
  let directory = database_path.parent().ok_or("BACKUP_UNAVAILABLE")?.join("backups");
  std::fs::create_dir_all(&directory).map_err(|_| "BACKUP_UNAVAILABLE")?;
  Ok(directory)
}
fn is_backup_name(name: &str) -> bool {
  Path::new(name).file_name().and_then(|value| value.to_str()) == Some(name)
    && name.starts_with("clinic-desk-") && name.ends_with(".db")
}
// The type and time shown to administrators come from the managed file name. An unknown shape is
// still listed, without a time.
fn backup_info(directory: &Path, name: String) -> BackupInfo {
  let body = name.trim_start_matches("clinic-desk-").trim_end_matches(".db");
  let (kind, stamp) = [("auto-", "auto"), ("before-upgrade-", "upgrade"), ("backup-", "manual"), ("safety-", "safety"), ("before-restore-", "safety"), ("before-factory-reset-", "safety")]
    .into_iter().find_map(|(prefix, kind)| body.strip_prefix(prefix).map(|rest| (kind, rest))).unwrap_or(("other", body));
  let created_at = stamp.split('-').next().and_then(|value| value.parse().ok());
  let size_bytes = std::fs::metadata(directory.join(&name)).ok().map(|data| data.len());
  BackupInfo { kind, created_at, size_bytes, name }
}
// True when no managed backup (and no orphaned `-wal`/`-shm` sidecar) already occupies `name`.
// SQLite attaches sidecars by file name, so a name whose `-wal`/`-shm` exist without a `.db` must be
// treated as taken: publishing a new `.db` there would make SQLite associate the stale sidecars with
// the new backup.
fn backup_name_is_free(directory: &Path, name: &str) -> bool {
  !directory.join(name).exists()
    && !directory.join(format!("{name}-wal")).exists()
    && !directory.join(format!("{name}-shm")).exists()
}
fn unique_backup_name(directory: &Path) -> String {
  let base = timestamp_millis();
  for attempt in 0..1000u32 {
    let name = if attempt == 0 { format!("clinic-desk-{base}.db") } else { format!("clinic-desk-{base}-{attempt}.db") };
    if backup_name_is_free(directory, &name) { return name; }
  }
  format!("clinic-desk-{base}-overflow.db")
}
fn recovery_error(code: String) -> String {
  if code == "RESTORE_ROLLBACK_FAILED" { "DATABASE_RECOVERY_ROLLBACK_INCOMPLETE".to_string() } else { "DATABASE_RECOVERY_UNAVAILABLE".to_string() }
}
fn stage_database_recovery(database_path: &Path, directory: &Path, backup_name: &str) -> Result<(), String> {
  let pairs = DATABASE_FILE_SUFFIXES.iter()
    .map(|suffix| (PathBuf::from(format!("{}{suffix}", database_path.display())), directory.join(format!("{backup_name}{suffix}"))))
    .filter(|(source, _)| source.exists())
    .collect::<Vec<_>>();
  move_files_with_rollback(&pairs)
}
const DATABASE_FILE_SUFFIXES: [&str; 3] = ["-wal", "-shm", ""];
fn move_files_with_rollback(pairs: &[(PathBuf, PathBuf)]) -> Result<(), String> {
  let mut moved: Vec<usize> = Vec::new();
  for (index, (source, target)) in pairs.iter().enumerate() {
    match std::fs::rename(source, target) {
      Ok(()) => moved.push(index),
      Err(_) => return Err(rollback_moved_files(pairs, &moved)),
    }
  }
  Ok(())
}
fn rollback_moved_files(pairs: &[(PathBuf, PathBuf)], moved: &[usize]) -> String {
  let mut guaranteed = true;
  for index in moved.iter().rev() {
    let (source, target) = &pairs[*index];
    if std::fs::rename(target, source).is_err() { guaranteed = false; }
  }
  if guaranteed { "RESTORE_UNAVAILABLE".to_string() } else { "RESTORE_ROLLBACK_FAILED".to_string() }
}
// Moves WAL/SHM first and the main database file last, so the database itself only
// disappears after every other rename has already succeeded. Any partial failure rolls
// back the files already moved; if that rollback cannot be guaranteed the caller must
// fail startup rather than let the app create a fresh empty database.
fn move_current_database_to_backup(app: &AppHandle, name: &str) -> Result<(), String> {
  let database_path = local_db_path(app).map_err(|_| "RESTORE_UNAVAILABLE")?;
  let directory = backup_directory(app).map_err(|_| "RESTORE_UNAVAILABLE")?;
  stage_database_recovery(&database_path, &directory, name)
}
// Produces a consistent, standalone SQLite snapshot of `source` at `destination` using
// VACUUM INTO. The source is opened read-only, so it is never mutated (and never
// checkpointed); any committed content still living in a `-wal` sidecar — which is present
// for safety/recovery copies that were moved out of a live database — is folded into the
// snapshot. The destination is removed first so a failed attempt leaves no partial file.
fn snapshot_sqlite_database(source: &Path, destination: &Path) -> Result<(), String> {
  if !source.is_file() { return Err("RESTORE_INVALID_BACKUP".into()); }
  if destination.exists() { std::fs::remove_file(destination).map_err(|_| "RESTORE_UNAVAILABLE".to_string())?; }
  let db = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|_| "RESTORE_INVALID_BACKUP".to_string())?;
  database::configure(&db)?;
  let target = destination.to_string_lossy().to_string();
  db.execute("VACUUM INTO ?1", [target]).map_err(|_| {
    let _ = std::fs::remove_file(destination);
    "RESTORE_UNAVAILABLE".to_string()
  })?;
  Ok(())
}
// Copies (never moves) the safety snapshot back over the live database, so the safety
// backup remains available even after a rollback.
fn copy_backup_files_to_database(app: &AppHandle, name: &str) -> Result<(), String> {
  let database_path = local_db_path(app).map_err(|_| "RESTORE_UNAVAILABLE")?;
  let directory = backup_directory(app).map_err(|_| "RESTORE_UNAVAILABLE")?;
  for suffix in ["", "-wal", "-shm"] {
    let source = directory.join(format!("{name}{suffix}"));
    if source.exists() {
      let target = PathBuf::from(format!("{}{suffix}", database_path.display()));
      let _ = std::fs::remove_file(&target);
      std::fs::copy(&source, &target).map_err(|_| "RESTORE_UNAVAILABLE".to_string())?;
    }
  }
  Ok(())
}

const REQUIRED_TABLES: [&str; 8] = ["clinic_settings", "practitioners", "staff_users", "patients", "appointments", "working_hours", "audit_log", "auth_sessions"];
const REQUIRED_COLUMNS: [(&str, &str); 20] = [
  ("clinic_settings", "clinic_name"), ("clinic_settings", "session_expiry_days"),
  ("staff_users", "username"), ("staff_users", "password_hash"), ("staff_users", "role"), ("staff_users", "is_active"),
  ("staff_users", "failed_login_count"), ("staff_users", "locked_until"), ("staff_users", "password_updated_at"),
  ("staff_users", "avatar_data_url"), ("staff_users", "profile_phone"), ("staff_users", "profile_bio"),
  ("patients", "full_name"), ("patients", "created_at"), ("patients", "updated_at"),
  ("appointments", "patient_id"), ("appointments", "practitioner_id"), ("appointments", "starts_at"), ("appointments", "ends_at"), ("appointments", "status"),
];

fn sqlite_table_exists(db: &Connection, table: &str) -> Result<bool, String> {
  db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)", [table], |r| r.get::<_, i64>(0)).map(|value| value == 1).map_err(|_| "RESTORE_INVALID_BACKUP".into())
}
fn sqlite_column_exists(db: &Connection, table: &str, column: &str) -> Result<bool, String> {
  db.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info(?1) WHERE name=?2)", params![table, column], |r| r.get::<_, i64>(0)).map(|value| value == 1).map_err(|_| "RESTORE_INVALID_BACKUP".into())
}
type MigrationRows = BTreeMap<i64, (bool, Option<Vec<u8>>)>;
fn read_migration_rows(db: &Connection) -> Result<MigrationRows, String> {
  let mut rows = MigrationRows::new();
  if !sqlite_table_exists(db, "_sqlx_migrations")? { return Ok(rows); }
  let mut statement = db.prepare("SELECT version, success, checksum FROM _sqlx_migrations").map_err(|_| "RESTORE_INVALID_BACKUP")?;
  let mut result = statement.query([]).map_err(|_| "RESTORE_INVALID_BACKUP")?;
  while let Some(row) = result.next().map_err(|_| "RESTORE_INVALID_BACKUP")? {
    let version: i64 = row.get(0).map_err(|_| "RESTORE_INVALID_BACKUP")?;
    let success: i64 = row.get(1).map_err(|_| "RESTORE_INVALID_BACKUP")?;
    let checksum: Option<Vec<u8>> = row.get(2).map_err(|_| "RESTORE_INVALID_BACKUP")?;
    rows.insert(version, (success == 1, checksum));
  }
  Ok(rows)
}
fn migration_checksums(rows: &MigrationRows) -> BTreeMap<i64, Vec<u8>> {
  rows.iter()
    .filter(|(_, (success, _))| *success)
    .filter_map(|(version, (_, checksum))| checksum.clone().map(|value| (*version, value)))
    .collect()
}
fn migration_reference_from_path(path: &Path) -> Option<BTreeMap<i64, Vec<u8>>> {
  if !path.is_file() { return None; }
  let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
  database::configure(&db).ok()?;
  let rows = read_migration_rows(&db).ok()?;
  Some(migration_checksums(&rows))
}
fn validate_restore_candidate(path: &Path, reference: Option<&BTreeMap<i64, Vec<u8>>>) -> Result<(), String> {
  if !path.is_file() { return Err("RESTORE_INVALID_BACKUP".into()); }
  let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|_| "RESTORE_INVALID_BACKUP")?;
  database::configure(&db)?;
  let integrity: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0)).map_err(|_| "RESTORE_INVALID_BACKUP")?;
  if integrity != "ok" { return Err("RESTORE_INTEGRITY_FAILED".into()); }
  let foreign_key_violations: i64 = db.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r.get(0)).map_err(|_| "RESTORE_INVALID_BACKUP")?;
  if foreign_key_violations != 0 { return Err("RESTORE_FOREIGN_KEY_FAILED".into()); }
  for table in REQUIRED_TABLES { if !sqlite_table_exists(&db, table)? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); } }
  for (table, column) in REQUIRED_COLUMNS { if !sqlite_column_exists(&db, table, column)? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); } }
  if !sqlite_table_exists(&db, "_sqlx_migrations")? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); }
  let rows = read_migration_rows(&db)?;
  if rows.keys().any(|version| *version > CURRENT_SCHEMA_VERSION) { return Err("RESTORE_SCHEMA_TOO_NEW".into()); }
  let newest = rows.keys().max().copied().unwrap_or(0).max(MIN_RESTORABLE_SCHEMA_VERSION);
  if newest >= 5 { for table in PRIVATE_NOTES_TABLES { if !sqlite_table_exists(&db, table)? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); } } }
  if newest >= 6 && !sqlite_table_exists(&db, "practitioner_time_off")? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); }
  if newest >= 7 && !sqlite_table_exists(&db, "appointment_queue")? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); }
  if newest >= 8 {for table in ["patient_medical_profiles","patient_measurements"] {if !sqlite_table_exists(&db,table)?{return Err("RESTORE_INCOMPATIBLE_SCHEMA".into());}}}
  if newest >= 9 && (!sqlite_table_exists(&db,"appointment_series")? || !sqlite_column_exists(&db,"appointments","series_id")?) { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); }
  if newest >= 10 {for table in ["patient_attachments","patient_attachment_bytes"] {if !sqlite_table_exists(&db,table)?{return Err("RESTORE_INCOMPATIBLE_SCHEMA".into());}}}
  if newest >= 11 && (!sqlite_table_exists(&db,"clinic_specialties")? || !sqlite_column_exists(&db,"clinic_settings","specialties_revision")?) { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); }
  if newest >= 11 { for column in ["specialty_id","is_primary","position"] { if !sqlite_column_exists(&db,"clinic_specialties",column)? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); } } }
  if newest >= 12 && !sqlite_column_exists(&db,"patient_measurements","extra_json")? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); }
  if newest >= 13 {
    for table in ["clinical_courses","clinical_entries"] {
      if !sqlite_table_exists(&db,table)? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); }
      for column in ["id","patient_id","template_id","template_version","values_json","author_staff_user_id","revision","created_at","updated_at"] { if !sqlite_column_exists(&db,table,column)? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); } }
    }
    for column in ["status","started_on","ended_on"] { if !sqlite_column_exists(&db,"clinical_courses",column)? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); } }
    for column in ["recorded_at","course_id","appointment_id"] { if !sqlite_column_exists(&db,"clinical_entries",column)? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); } }
  }
  if newest >= 14 {
    for (table, columns) in [
      ("billing_services", &["id","name","price_minor","is_active","revision","created_at","updated_at"][..]),
      ("invoices", &["number","id","patient_id","appointment_id","practitioner_id","subtotal_minor","discount_minor","status","void_reason","voided_by","voided_at","issued_by","issued_at","revision"][..]),
      ("invoice_items", &["invoice_id","position","service_id","description","quantity","unit_price_minor"][..]),
      ("invoice_payments", &["receipt_number","invoice_id","kind","amount_minor","method","received_by","paid_at"][..]),
    ] {
      if !sqlite_table_exists(&db,table)? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); }
      for column in columns { if !sqlite_column_exists(&db,table,column)? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); } }
    }
  }
  if newest >= 15 {
    for (table, columns) in [
      ("visits", &["id","patient_id","appointment_id","practitioner_id","practitioner_name","complaint","diagnosis","advice","notes","follow_up_on","author_staff_user_id","visited_at","updated_at","revision"][..]),
      ("prescription_items", &["visit_id","position","medicine","dose","frequency","duration","instructions"][..]),
    ] {
      if !sqlite_table_exists(&db,table)? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); }
      for column in columns { if !sqlite_column_exists(&db,table,column)? { return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()); } }
    }
  }
  for version in 1..=newest {
    match rows.get(&version) {
      Some((true, _)) => {}
      _ => return Err("RESTORE_INCOMPATIBLE_SCHEMA".into()),
    }
  }
  if let Some(reference) = reference {
    let candidate = migration_checksums(&rows);
    for (version, expected) in reference {
      if let Some(actual) = candidate.get(version) {
        if !database::same_migration(*version, actual, expected) { return Err("RESTORE_CHECKSUM_MISMATCH".into()); }
      }
    }
  }
  Ok(())
}
fn apply_pending_restore(app: &AppHandle) -> Result<(), String> {
  let database_path = local_db_path(app).map_err(|_| "RESTORE_UNAVAILABLE")?;
  let directory = database_path.parent().ok_or("RESTORE_UNAVAILABLE")?.to_path_buf();
  let pending = directory.join("restore-pending.db");
  let marker = directory.join("restore-pending.flag");
  let factory_reset = directory.join("factory-reset.flag");
  // A previous workspace reset left an incomplete move: refuse to open (or create) a database so a
  // partial file set is never mistaken for a fresh workspace. Manual recovery from the preserved
  // safety copies is required, matching the restore rollback-failure contract.
  if directory.join(RECOVERY_MARKER).exists() { return Err("RESTORE_ROLLBACK_FAILED".into()); }
  if factory_reset.exists() {
    let before = format!("clinic-desk-before-factory-reset-{}.db", timestamp_millis());
    match move_current_database_to_backup(app, &before) {
      Ok(()) => {
        let _ = std::fs::remove_file(&pending);
        let _ = std::fs::remove_file(&marker);
        let _ = std::fs::remove_file(factory_reset);
        return Ok(());
      }
      Err(code) if code == "RESTORE_UNAVAILABLE" => return Ok(()),
      Err(_) => return Err("RESTORE_ROLLBACK_FAILED".into()),
    }
  }
  if !marker.exists() { return Ok(()); }
  if !pending.exists() { let _ = std::fs::remove_file(&marker); return Ok(()); }
  let reference = migration_reference_from_path(&database_path);
  if validate_restore_candidate(&pending, reference.as_ref()).is_err() {
    let _ = std::fs::remove_file(&pending);
    let _ = std::fs::remove_file(&marker);
    return Ok(());
  }
  let safety = format!("clinic-desk-before-restore-{}.db", timestamp_millis());
  match move_current_database_to_backup(app, &safety) {
    Ok(()) => {}
    Err(code) if code == "RESTORE_UNAVAILABLE" => return Ok(()),
    Err(_) => return Err("RESTORE_ROLLBACK_FAILED".into()),
  }
  match std::fs::rename(&pending, &database_path) {
    Ok(()) => { let _ = std::fs::remove_file(&marker); Ok(()) }
    Err(_) => match copy_backup_files_to_database(app, &safety) {
      Ok(()) => {
        let _ = std::fs::remove_file(&pending);
        let _ = std::fs::remove_file(&marker);
        Ok(())
      }
      Err(_) => Err("RESTORE_ROLLBACK_FAILED".into()),
    },
  }
}
#[tauri::command]
fn list_local_backups(app: AppHandle, state: State<AuthState>) -> Result<Vec<BackupInfo>, String> {
  require_admin(&app, &state)?;
  let directory = backup_directory(&app)?;
  let mut backups = std::fs::read_dir(&directory).map_err(|_| "BACKUP_UNAVAILABLE")?
    .filter_map(Result::ok)
    .filter_map(|entry| entry.file_name().into_string().ok())
    .filter(|name| is_backup_name(name))
    .map(|name| backup_info(&directory, name))
    .collect::<Vec<_>>();
  backups.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.name.cmp(&a.name)));
  Ok(backups)
}
#[tauri::command]
async fn create_local_backup(app: AppHandle) -> Result<BackupInfo, String> {
  tauri::async_runtime::spawn_blocking(move || create_local_backup_worker(app.clone(), app.state::<AuthState>())).await.map_err(|_| "BACKUP_UNAVAILABLE".to_string())?
}
fn create_local_backup_worker(app: AppHandle, state: State<AuthState>) -> Result<BackupInfo, String> {
  let user = require_admin(&app, &state)?;
  let directory = backup_directory(&app)?;
  let name = format!("clinic-desk-backup-{}.db", timestamp_millis());
  let destination = directory.join(&name);
  let db = open_db(&app).map_err(|_| "BACKUP_UNAVAILABLE")?;
  db.execute("VACUUM INTO ?1", [destination.to_string_lossy().to_string()]).map_err(|_| "BACKUP_UNAVAILABLE")?;
  audit_event(&db, Some(&user.id), "backup.create", "local_backup", "local_database", Some("{\"backupCount\":1}"))?;
  Ok(backup_info(&directory, name))
}
#[tauri::command]
async fn schedule_local_restore(app: AppHandle, backup_name: String, confirmation: String) -> Result<(), String> {
  tauri::async_runtime::spawn_blocking(move || schedule_local_restore_worker(app.clone(), app.state::<AuthState>(), backup_name, confirmation)).await.map_err(|_| "BACKUP_UNAVAILABLE".to_string())?
}
fn schedule_local_restore_worker(app: AppHandle, state: State<AuthState>, backup_name: String, confirmation: String) -> Result<(), String> {
  if confirmation != RESTORE_CONFIRMATION { return Err("DANGER_ZONE_CONFIRMATION_REQUIRED".into()); }
  let (db, user) = require_admin_conn(&app, &state)?;
  if !is_backup_name(&backup_name) { return Err("RESTORE_INVALID_BACKUP".into()); }
  let source = backup_directory(&app)?.join(&backup_name);
  let reference = migration_reference_from_path(&local_db_path(&app)?);
  validate_restore_candidate(&source, reference.as_ref())?;
  let database_path = local_db_path(&app).map_err(|_| "RESTORE_UNAVAILABLE")?;
  let directory = database_path.parent().ok_or("RESTORE_UNAVAILABLE")?;
  let pending = directory.join("restore-pending.db");
  let marker = directory.join("restore-pending.flag");
  snapshot_sqlite_database(&source, &pending)?;
  if let Err(error) = validate_restore_candidate(&pending, reference.as_ref()) {
    let _ = std::fs::remove_file(&pending);
    return Err(error);
  }
  if let Err(error) = reassert_admin_after_dialog(&app, &state, &user.id) { let _ = std::fs::remove_file(&pending); return Err(error); }
  if let Err(error) = audit_event(&db, Some(&user.id), "backup.restore", "local_backup", "local_database", Some("{\"backupCount\":1}")) { let _ = std::fs::remove_file(&pending); return Err(error); }
  std::fs::write(&marker, &backup_name).map_err(|_| { let _ = std::fs::remove_file(&pending); "RESTORE_UNAVAILABLE".to_string() })?;
  drop(db);
  app.restart()
}
fn require_admin(app: &AppHandle, state: &State<AuthState>) -> Result<SafeUser, String> {
  let db = open_db(app).map_err(|_| "DANGER_ZONE_FORBIDDEN")?;
  require_admin_user(&db, state)
}
fn create_safety_backup(app: &AppHandle) -> Result<String, String> {
  let name = format!("clinic-desk-safety-{}.db", timestamp_millis()); let destination = backup_directory(app).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?.join(&name); let db = open_db(app).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?;
  db.execute("VACUUM INTO ?1", [destination.to_string_lossy().to_string()]).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; Ok(name)
}
#[tauri::command]
async fn danger_zone_action(app: AppHandle, action: String, confirmation: String) -> Result<String, String> {
  tauri::async_runtime::spawn_blocking(move || danger_zone_action_worker(app.clone(), app.state::<AuthState>(), action, confirmation)).await.map_err(|_| "BACKUP_UNAVAILABLE".to_string())?
}
fn danger_zone_action_worker(app: AppHandle, state: State<AuthState>, action: String, confirmation: String) -> Result<String, String> {
  if confirmation != "DELETE" { return Err("DANGER_ZONE_CONFIRMATION_REQUIRED".into()); }
  if !matches!(action.as_str(), "appointments" | "patients" | "practitioners" | "operational" | "factory_reset") { return Err("DANGER_ZONE_INVALID_ACTION".into()); }
  let user = require_admin(&app, &state)?; let backup = create_safety_backup(&app)?;
  let _verified = reassert_admin_after_dialog(&app, &state, &user.id)?;
  let details = serde_json::json!({ "safetyBackupCount": 1 }).to_string();
  if action == "factory_reset" { let db=open_db(&app).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; audit_event(&db,Some(&user.id),"danger.factory_reset","local_database","local_database",Some(&details))?; let dir=local_db_path(&app).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?.parent().ok_or("DANGER_ZONE_UNAVAILABLE")?.to_path_buf(); std::fs::write(dir.join("factory-reset.flag"),"1").map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; app.restart() }
  let mut db = open_db(&app).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?;
  delete_clinic_data_core(&mut db, &state.0, &action)?;
  Ok(backup)
}
fn delete_clinic_data_core(db: &mut Connection, cache: &Mutex<Option<SafeUser>>, action: &str) -> Result<(), String> {
  let tx=db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?;
  let user=require_admin_session(&tx,cache)?;
  audit_event(&tx,Some(&user.id),&format!("danger.{action}"),"clinic_data","clinic_data",Some("{\"safetyBackupCount\":1}"))?;
  match action {
    "appointments" => { tx.execute("DELETE FROM appointments", []).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; }
    "patients" => { tx.execute("DELETE FROM appointments", []).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; tx.execute("DELETE FROM invoices", []).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; tx.execute("DELETE FROM patients", []).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; }
    "practitioners" => { tx.execute("DELETE FROM appointments", []).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; tx.execute("DELETE FROM working_hours", []).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; tx.execute("DELETE FROM practitioners", []).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; }
    "operational" => { tx.execute("DELETE FROM appointments", []).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; tx.execute("DELETE FROM invoices", []).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; tx.execute("DELETE FROM patients", []).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; tx.execute("DELETE FROM working_hours", []).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; tx.execute("DELETE FROM practitioners", []).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; }
    _ => return Err("DANGER_ZONE_INVALID_ACTION".into()),
  }
  tx.execute("DELETE FROM appointment_series WHERE NOT EXISTS(SELECT 1 FROM appointments WHERE series_id=appointment_series.id)",[]).map_err(|_|"DANGER_ZONE_UNAVAILABLE")?;
  tx.commit().map_err(|_| "DANGER_ZONE_UNAVAILABLE".into())
}
#[tauri::command]
async fn delete_local_backup(app: AppHandle, backup_name: String, confirmation: String) -> Result<(), String> {
  tauri::async_runtime::spawn_blocking(move || delete_local_backup_worker(app.clone(), app.state::<AuthState>(), backup_name, confirmation)).await.map_err(|_| "BACKUP_UNAVAILABLE".to_string())?
}
fn delete_local_backup_worker(app: AppHandle, state: State<AuthState>, backup_name: String, confirmation: String) -> Result<(), String> {
  if confirmation != "DELETE" { return Err("DANGER_ZONE_CONFIRMATION_REQUIRED".into()); } let user = require_admin(&app,&state)?; if !is_backup_name(&backup_name) { return Err("RESTORE_INVALID_BACKUP".into()); }
  let path=backup_directory(&app)?.join(&backup_name); if !path.is_file() { return Err("RESTORE_INVALID_BACKUP".into()); }
  let db=open_db(&app).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; audit_event(&db,Some(&user.id),"backup.delete","local_backup","local_database",Some("{\"backupCount\":1}"))?;
  std::fs::remove_file(&path).map_err(|_| "DANGER_ZONE_UNAVAILABLE".to_owned())?; Ok(())
}
#[tauri::command]
fn export_clinic_data(app: AppHandle, state: State<AuthState>, kind: String) -> Result<String, String> {
  let user=require_admin(&app,&state)?; let dir=local_db_path(&app).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?.parent().ok_or("DANGER_ZONE_UNAVAILABLE")?.join("exports"); std::fs::create_dir_all(&dir).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?; let db=open_db(&app).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?;
  let file=format!("clinic-desk-{}-{}.csv",kind,timestamp_millis());
  let csv=clinic_csv(&db,&state.0,&kind)?;
  std::fs::write(dir.join(&file),csv).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?;
  audit_event(&db,Some(&user.id),"data.export","clinic_data",&kind,None)?;Ok(file)
}
fn clinic_csv(db:&Connection,cache:&Mutex<Option<SafeUser>>,kind:&str)->Result<String,String> {
  require_admin_session(db,cache)?;
  let (sql,header,count)=match kind {
    "patients"=>("SELECT id, full_name, COALESCE(phone,''), COALESCE(date_of_birth,'') FROM patients ORDER BY full_name","id,full_name,phone,date_of_birth\n",4),
    "appointments"=>("SELECT id, patient_id, practitioner_id, starts_at, ends_at, status, COALESCE(reason,'') FROM appointments ORDER BY starts_at DESC","id,patient_id,practitioner_id,starts_at,ends_at,status,reason\n",7),
    _=>return Err("DANGER_ZONE_INVALID_ACTION".into())
  };
  let mut csv=header.to_owned();let mut statement=db.prepare(sql).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?;
  let rows=statement.query_map([],move |row|{let mut values=Vec::new();for index in 0..count {values.push(row.get::<_,String>(index)?);}Ok(values)}).map_err(|_| "DANGER_ZONE_UNAVAILABLE")?;
  for row in rows {let values=row.map_err(|_| "DANGER_ZONE_UNAVAILABLE")?;csv.push_str(&values.into_iter().map(|value|format!("\"{}\"",value.replace('"',"\"\""))).collect::<Vec<_>>().join(","));csv.push('\n');}Ok(csv)
}

// --- External backup export / import (native dialogs) ----------------------------------------------
// Dialogs and filesystem work stay native: the frontend passes a managed backup name (validated) or
// nothing at all, and never a filesystem path. No `dialog`/`fs` permission is granted to the webview.

// True when both paths resolve to the same file. A destination that does not exist yet cannot be
// canonicalized, so fall back to a direct comparison; a path equal to the live database always exists.
fn paths_refer_to_same_file(a: &Path, b: &Path) -> bool {
  match (a.canonicalize(), b.canonicalize()) { (Ok(left), Ok(right)) => left == right, _ => a == b }
}
// True when `candidate` lands inside `root`. The candidate is resolved as far as it exists: the path
// itself when it exists, otherwise its nearest existing ancestor, so a not-yet-created destination —
// or one reached through a symlinked parent — is judged by where it would actually land rather than by
// its textual form. `canonicalize` also resolves symlinks, so a chosen alias of a real path is caught.
fn path_is_within_root(root: &Path, candidate: &Path) -> bool {
  let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
  let resolved = candidate.canonicalize().ok().or_else(|| {
    let mut ancestor = candidate.parent();
    while let Some(current) = ancestor {
      if let Ok(value) = current.canonicalize() { return Some(value); }
      ancestor = current.parent();
    }
    None
  });
  resolved.map_or(false, |path| path.starts_with(&root))
}
// Export must never overwrite anything the app manages: the live database and its WAL/SHM sidecars,
// the restore markers, the CSV exports, every managed backup, or any subdirectory of them. The whole
// canonical app-data directory is rejected, including symlinked parents and existing files that
// resolve back in; destinations outside app-data are unaffected.
fn is_inside_app_data_directory(app: &AppHandle, candidate: &Path) -> Result<bool, String> {
  let root = local_db_path(app).map_err(|_| "BACKUP_UNAVAILABLE")?.parent().ok_or("BACKUP_UNAVAILABLE")?.to_path_buf();
  Ok(path_is_within_root(&root, candidate))
}
// Atomically reserves a unique sibling directory for an in-progress snapshot. `create_dir` fails on
// an existing entry, so two concurrent snapshots (or an entry that happens to share the timestamp)
// can never be handed the same path and can never destroy each other's file.
fn create_unique_staging_dir(parent: &Path, prefix: &str) -> Result<PathBuf, String> {
  let base = format!("{prefix}{}-{}", std::process::id(), timestamp_millis());
  for attempt in 0..1000u32 {
    let candidate = parent.join(if attempt == 0 { base.clone() } else { format!("{base}-{attempt}") });
    match std::fs::create_dir(&candidate) {
      Ok(()) => return Ok(candidate),
      Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
      Err(_) => return Err("BACKUP_UNAVAILABLE".to_string()),
    }
  }
  Err("BACKUP_UNAVAILABLE".to_string())
}
fn create_unique_export_temp(parent: &Path) -> Result<PathBuf, String> {
  create_unique_staging_dir(parent, ".clinic-desk-export-")
}
// Writes a standalone snapshot of `source` to `destination` without ever leaving a partial file at the
// destination and without ever destroying another export's in-progress file: the snapshot is built in
// a freshly reserved, uniquely named sibling directory and moved into place only on success, so a
// failed export leaves any existing external file untouched.
fn write_backup_snapshot(source: &Path, destination: &Path) -> Result<(), String> {
  let parent = destination.parent().ok_or("BACKUP_UNAVAILABLE")?;
  std::fs::create_dir_all(parent).map_err(|_| "BACKUP_UNAVAILABLE".to_string())?;
  let temporary = create_unique_export_temp(parent)?;
  let staged = temporary.join("snapshot.db");
  let result = snapshot_sqlite_database(source, &staged);
  if result.is_ok() && std::fs::rename(&staged, destination).is_ok() {
    let _ = std::fs::remove_dir(&temporary);
    return Ok(());
  }
  let _ = std::fs::remove_file(&staged);
  let _ = std::fs::remove_dir(&temporary);
  Err(result.err().unwrap_or_else(|| "BACKUP_UNAVAILABLE".to_string()))
}
// Publishes a staged snapshot as a NEW managed backup without ever replacing an existing entry.
// Candidate names whose `.db` or orphaned `-wal`/`-shm` sidecar already exists are skipped (see
// `backup_name_is_free`), so SQLite can never attach stale sidecars to the published backup. For a
// free name, `hard_link` is atomic and fails when the destination already exists, so a pre-existing
// managed backup — or one a concurrent import published in the same millisecond — is never removed or
// overwritten; on a name clash the next candidate (`-1`, `-2`, …) is tried. `base` is the millisecond
// stamp, passed in so tests can force two imports to share a candidate name.
fn publish_staged_backup(staged: &Path, directory: &Path, base: u128) -> Result<String, String> {
  publish_staged_backup_as(staged, directory, "clinic-desk-", base)
}
fn publish_staged_backup_as(staged: &Path, directory: &Path, prefix: &str, base: u128) -> Result<String, String> {
  for attempt in 0..1000u32 {
    let name = if attempt == 0 { format!("{prefix}{base}.db") } else { format!("{prefix}{base}-{attempt}.db") };
    if !backup_name_is_free(directory, &name) { continue; }
    match std::fs::hard_link(staged, &directory.join(&name)) {
      Ok(()) => return Ok(name),
      Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
      Err(_) => return Err("BACKUP_UNAVAILABLE".to_string()),
    }
  }
  Err("BACKUP_UNAVAILABLE".to_string())
}
// Imports `source` as a new managed backup: the consistent snapshot is built and validated inside a
// freshly reserved staging directory (never at the final path) and only then published with an
// exclusive, no-overwrite link. A failed or colliding import therefore leaves every existing managed
// backup untouched, including on the error path.
fn publish_imported_backup(source: &Path, directory: &Path, reference: Option<&BTreeMap<i64, Vec<u8>>>) -> Result<String, String> {
  let staging = create_unique_staging_dir(directory, ".clinic-desk-import-")?;
  let staged = staging.join("snapshot.db");
  let result = snapshot_sqlite_database(source, &staged)
    .and_then(|()| validate_restore_candidate(&staged, reference))
    .and_then(|()| publish_staged_backup(&staged, directory, timestamp_millis()));
  let _ = std::fs::remove_file(&staged);
  let _ = std::fs::remove_dir(&staging);
  result
}
// Records an audit entry for a completed export/import, but never turns an already-applied side effect
// into a reported failure. Tradeoff: if the insert fails we keep the success result and log the miss,
// accepting an unrecorded (but performed) backup action instead of inviting a retry that could
// duplicate it.
fn record_audit_lossy(db: &Connection, actor: &str, action: &str) {
  if let Err(code) = audit_event(db, Some(actor), action, "local_backup", "local_database", Some("{\"backupCount\":1}")) {
    log::warn!("audit write failed for {action}: {code}");
  }
}
// The native dialog blocks for an unbounded time. Before any filesystem side effect, re-assert on a
// fresh connection that a valid saved session still resolves to the SAME administrator id that opened
// the dialog. This catches a session that expired, was signed out, was deactivated/reset, or was
// replaced by a different user while the dialog was open. It is an identity check, not a
// session-instance check: the native session is a single row with no per-login identifier, so the same
// admin signing out and back in during the dialog still passes. Distinguishing that would require a
// stable per-session identifier.
fn reassert_admin_after_dialog(app: &AppHandle, state: &State<AuthState>, expected_admin_id: &str) -> Result<Connection, String> {
  let db = open_db(app).map_err(|_| "DANGER_ZONE_FORBIDDEN")?;
  let user = require_admin_user(&db, state)?;
  if user.id != expected_admin_id { return Err("DANGER_ZONE_FORBIDDEN".into()); }
  Ok(db)
}
// Admin-only. Opens a native save dialog for a managed backup and writes a standalone copy to the
// chosen location. Returns the chosen file name for feedback, or `None` when the user cancels.
#[tauri::command]
async fn export_local_backup(app: AppHandle, backup_name: String) -> Result<Option<String>, String> {
  tauri::async_runtime::spawn_blocking(move || export_local_backup_worker(app.clone(), backup_name)).await.map_err(|_| "BACKUP_UNAVAILABLE".to_string())?
}
fn export_local_backup_worker(app: AppHandle, backup_name: String) -> Result<Option<String>, String> {
  let state = app.state::<AuthState>();
  let user = { let (_db, user) = require_admin_conn(&app, &state)?; user };
  if !is_backup_name(&backup_name) { return Err("RESTORE_INVALID_BACKUP".into()); }
  let source = backup_directory(&app)?.join(&backup_name);
  if !source.is_file() { return Err("RESTORE_INVALID_BACKUP".into()); }
  let selected = app.dialog().file().add_filter("Clinic backup", &["db"]).set_file_name(&backup_name).blocking_save_file();
  let Some(file_path) = selected else { return Ok(None); };
  let destination = file_path.into_path().map_err(|_| "BACKUP_UNAVAILABLE".to_string())?;
  // Re-validate the session and the guarded inputs after the dialog closes and before any write.
  let db = reassert_admin_after_dialog(&app, &state, &user.id)?;
  if !source.is_file() { return Err("RESTORE_INVALID_BACKUP".into()); }
  let database_path = local_db_path(&app).map_err(|_| "RESTORE_UNAVAILABLE")?;
  if is_inside_app_data_directory(&app, &destination)?
    || paths_refer_to_same_file(&destination, &database_path)
    || paths_refer_to_same_file(&destination, &source) {
    return Err("BACKUP_DESTINATION_PROTECTED".into());
  }
  write_backup_snapshot(&source, &destination)?;
  record_audit_lossy(&db, &user.id, "backup.export");
  Ok(destination.file_name().and_then(|value| value.to_str()).map(str::to_owned))
}
// Admin-only. Opens a native open dialog, validates the chosen file as a restore candidate
// (integrity, foreign keys, schema, migration versions and checksums) and imports it as a NEW managed
// backup. The live database is never touched here; the user applies it later through the confirmed
// restore flow. Returns the new backup, or `None` when the user cancels.
#[tauri::command]
async fn import_local_backup(app: AppHandle) -> Result<Option<BackupInfo>, String> {
  tauri::async_runtime::spawn_blocking(move || import_local_backup_worker(app.clone())).await.map_err(|_| "BACKUP_UNAVAILABLE".to_string())?
}
fn import_local_backup_worker(app: AppHandle) -> Result<Option<BackupInfo>, String> {
  let state = app.state::<AuthState>();
  let user = { let (_db, user) = require_admin_conn(&app, &state)?; user };
  let selected = app.dialog().file().add_filter("Clinic backup", &["db"]).blocking_pick_file();
  let Some(file_path) = selected else { return Ok(None); };
  let source = file_path.into_path().map_err(|_| "RESTORE_INVALID_BACKUP".to_string())?;
  // Re-validate the session after the dialog closes and before the filesystem work.
  let db = reassert_admin_after_dialog(&app, &state, &user.id)?;
  if !source.is_file() { return Err("RESTORE_INVALID_BACKUP".into()); }
  let directory = backup_directory(&app)?;
  let reference = migration_reference_from_path(&local_db_path(&app)?);
  let name = publish_imported_backup(&source, &directory, reference.as_ref())?;
  record_audit_lossy(&db, &user.id, "backup.import");
  Ok(Some(backup_info(&directory, name)))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .manage(AuthState(Mutex::new(None)))
    .manage(database::Ready(Mutex::new(false)))
    .manage(auto_backup::AutoBackup(Mutex::new(auto_backup::Failures::default())))
    .manage(data::private_notes::NotesState(Mutex::new(None)))
    .invoke_handler(tauri::generate_handler![
      data::reports::reports_load,
      data::visits::visits_list,
      data::visits::visit_suggestions,
      data::visits::visit_save,
      data::visits::visit_delete,
      data::billing::billing_services_list,
      data::billing::billing_service_save,
      data::billing::billing_invoice_create,
      data::billing::billing_payment_add,
      data::billing::billing_invoice_void,
      data::billing::billing_patient,
      data::billing::billing_outstanding,
      data::billing::billing_collection,
      data::patients::patients_find,
      data::patients::patients_search,
      data::patients::patients_duplicates,
      data::patients::patients_recent,
      data::patients::patients_save,
      data::patients::patients_archive,
      data::appointments::appointments_find,
      data::appointment_reads::appointments_range,
      data::appointment_reads::appointments_dashboard,
      data::appointment_reads::appointments_notifications,
      data::appointments::appointments_search,
      data::appointments::appointments_by_patient,
      data::appointments::appointments_save,
      data::time_off::time_off_list,
      data::time_off::time_off_preview,
      data::time_off::time_off_save,
      data::time_off::time_off_delete,
      data::time_off::time_off_check_appointment,
      data::queue::queue_load,
      data::queue::queue_act,
      data::attachments::attachments_list,
      data::attachments::attachments_total,
      data::attachments::attachments_image,
      data::attachments::attachments_upload,
      data::attachments::attachments_save_copy,
      data::attachments::attachments_delete,
      data::series::series_preview,
      data::series::series_save,
      data::series::series_cancel,
      data::medical::medical_load,
      data::medical::medical_save_profile,
      data::medical::medical_save_measurement,
      data::medical::medical_delete_measurement,
      data::practitioners::practitioners_list,
      data::practitioners::practitioners_find,
      data::practitioners::practitioners_save,
      data::private_notes::private_notes_status,
      data::private_notes::private_notes_touch,
      data::private_notes::private_notes_lock,
      data::private_notes::private_notes_enable,
      data::private_notes::private_notes_replace_recovery_key,
      data::private_notes::private_notes_unlock,
      data::private_notes::private_notes_issue_code,
      data::private_notes::private_notes_redeem_code,
      data::private_notes::private_notes_list,
      data::private_notes::private_notes_save,
      data::private_notes::private_notes_delete,
      data::private_notes::recover_admin_access,
      data::settings::settings_get,
      data::settings::settings_save,
      data::staff::staff_list,
      data::staff::staff_find,
      database::initialize_database,
      auth_status,
      bootstrap_first_admin,
      data::specialties::specialties_get,
      data::specialties::specialties_preview,
      data::specialties::specialties_save,
      data::clinical::clinical_records_list,
      data::clinical::clinical_course_save,
      data::clinical::clinical_entry_save,
      data::clinical::clinical_course_delete,
      data::clinical::clinical_entry_delete,
      sign_in,
      sign_out,
      current_user,
      update_profile,
      change_password,
      data::staff::admin_create_staff,
      data::staff::admin_update_staff,
      data::staff::admin_create_staff_credentials,
      data::staff::admin_reset_staff_password,
      data::staff::admin_set_staff_access,
      reset_local_database,
      list_local_backups,
      auto_backup::auto_backup_status,
      create_local_backup,
      schedule_local_restore,
      danger_zone_action,
      delete_local_backup,
      export_clinic_data,
      export_local_backup,
      import_local_backup,
    ])
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_updater::Builder::new().build())
    .setup(|app| {
      // Restore precedes native initialization; failures reach DatabaseRecoveryGate.
      let startup = apply_pending_restore(app.handle());
      app.manage(database::Startup(startup));
      if cfg!(debug_assertions) {
        app.handle().plugin(tauri_plugin_log::Builder::default().level(log::LevelFilter::Info).build())?;
      }
      auto_backup::start(app.handle().clone());
      Ok(())
    })
    .run(tauri::generate_context!())
    .expect("error while building tauri application");
}

#[cfg(test)]
mod tests {
  use super::*;

  fn test_db() -> Connection {
    let db = Connection::open_in_memory().expect("in-memory database");
    for (_,sql) in database::MIGRATIONS { db.execute_batch(sql).unwrap(); }
    db
  }

  fn insert_staff(db: &Connection, id: &str, username: &str, role: &str, active: bool, credential: Option<&str>) {
    db.execute(
      "INSERT INTO staff_users (id, username, password_hash, display_name, role, is_active, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, '0', '0')",
      params![id, username, credential.unwrap_or(""), id, role, if active { 1 } else { 0 }],
    ).expect("insert staff");
  }

  fn temp_path(label: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("clinic-desk-test-{label}-{}-{}.db", std::process::id(), timestamp_millis()));
    path
  }

  #[test]
  fn username_normalization_and_validation() {
    assert_eq!(normalize_username("  Admin.User "), "admin.user");
    assert!(valid_username("ab.c"));
    assert!(valid_username("a_b-c"));
    assert!(!valid_username("ab"));
    assert!(!valid_username("has space"));
    assert!(!valid_username(&"a".repeat(51)));
  }

  #[test]
  fn password_policy_requires_ten_to_two_hundred_characters() {
    assert!(!valid_password("short"));
    assert!(valid_password("0123456789"));
    assert!(valid_password(&"x".repeat(200)));
    assert!(!valid_password(&"x".repeat(201)));
  }

  #[test]
  fn hashing_uses_random_salt_and_verifies() {
    let first = hash_password("correct horse battery").unwrap();
    let second = hash_password("correct horse battery").unwrap();
    assert_ne!(first, second);
    let parsed = PasswordHash::new(&first).unwrap();
    assert!(Argon2::default().verify_password(b"correct horse battery", &parsed).is_ok());
    assert!(Argon2::default().verify_password(b"wrong", &parsed).is_err());
  }

  #[test]
  fn backup_names_reject_paths_and_foreign_names() {
    assert!(is_backup_name("clinic-desk-backup-1.db"));
    assert!(is_backup_name("clinic-desk-safety-1.db"));
    assert!(!is_backup_name("../clinic-desk-backup-1.db"));
    assert!(!is_backup_name("other.db"));
    assert!(!is_backup_name("clinic-desk-backup-1.db.tmp"));
    assert!(!is_backup_name(""));
  }

  #[test]
  fn credentialed_admin_counts_ignore_inactive_and_empty() {
    let db = test_db();
    insert_staff(&db, "a1", "admin1", "admin", true, Some("hash"));
    insert_staff(&db, "a2", "admin2", "admin", false, Some("hash"));
    insert_staff(&db, "a3", "admin3", "admin", true, None);
    insert_staff(&db, "d1", "doctor1", "doctor", true, Some("hash"));
    assert_eq!(active_credentialed_admin_count(&db).unwrap(), 1);
    assert_eq!(remaining_credentialed_admins(&db, "a1").unwrap(), 0);
    insert_staff(&db, "a4", "admin4", "admin", true, Some("hash"));
    assert_eq!(active_credentialed_admin_count(&db).unwrap(), 2);
    assert_eq!(remaining_credentialed_admins(&db, "a1").unwrap(), 1);
  }

  #[test]
  fn staff_credential_and_active_state_queries() {
    let db = test_db();
    insert_staff(&db, "a1", "admin1", "admin", true, Some("hash"));
    insert_staff(&db, "r1", "recept1", "receptionist", true, None);
    insert_staff(&db, "r2", "recept2", "receptionist", false, None);
    assert!(staff_is_active(&db, "a1").unwrap());
    assert!(!staff_is_active(&db, "r2").unwrap());
    assert!(!staff_is_active(&db, "missing").unwrap());
    assert!(staff_has_credentials(&db, "a1").unwrap());
    assert!(!staff_has_credentials(&db, "r1").unwrap());
  }

  #[test]
  fn session_invalidation_removes_only_target_sessions() {
    let db = test_db();
    insert_staff(&db, "a1", "admin1", "admin", true, Some("hash"));
    insert_staff(&db, "d1", "doctor1", "doctor", true, Some("hash"));
    db.execute("INSERT INTO auth_sessions (id, staff_user_id, expires_at, created_at) VALUES ('local', 'a1', 9999999999, '0')", []).unwrap();
    db.execute("INSERT INTO auth_sessions (id, staff_user_id, expires_at, created_at) VALUES ('device-2', 'd1', 9999999999, '0')", []).unwrap();
    invalidate_staff_sessions(&db, "d1").unwrap();
    let remaining: i64 = db.query_row("SELECT count(*) FROM auth_sessions WHERE staff_user_id='a1'", [], |r| r.get(0)).unwrap();
    let removed: i64 = db.query_row("SELECT count(*) FROM auth_sessions WHERE staff_user_id='d1'", [], |r| r.get(0)).unwrap();
    assert_eq!(remaining, 1);
    assert_eq!(removed, 0);
  }

  fn admin_user(id: &str) -> SafeUser {
    SafeUser { id: id.into(), display_name: id.into(), username: id.into(), role: "admin".into(), avatar_data_url: None, profile_phone: None, profile_bio: None }
  }

  #[test]
  fn expired_saved_session_clears_a_cached_admin_and_is_refused() {
    let db = test_db();
    insert_staff(&db, "a1", "admin1", "admin", true, Some("hash"));
    db.execute("INSERT INTO auth_sessions (id, staff_user_id, expires_at, created_at) VALUES ('local', 'a1', 1, '0')", []).unwrap();
    let cache = Mutex::new(Some(admin_user("a1")));
    assert_eq!(require_admin_session(&db, &cache).err(), Some("DANGER_ZONE_FORBIDDEN".to_string()));
    assert!(cache.lock().unwrap().is_none(), "an expired saved session must clear the cached user");
    let rows: i64 = db.query_row("SELECT count(*) FROM auth_sessions", [], |r| r.get(0)).unwrap();
    assert_eq!(rows, 0, "the expired saved session row must be removed");
  }

  #[test]
  fn revoked_saved_session_clears_a_cached_admin_and_is_refused() {
    let db = test_db();
    insert_staff(&db, "a1", "admin1", "admin", true, Some("hash"));
    // No `auth_sessions` row: the native session was revoked (sign-out, reset, or deactivation).
    let cache = Mutex::new(Some(admin_user("a1")));
    assert_eq!(require_admin_session(&db, &cache).err(), Some("DANGER_ZONE_FORBIDDEN".to_string()));
    assert!(cache.lock().unwrap().is_none(), "a revoked saved session must clear the cached user");
  }

  #[test]
  fn valid_persisted_session_resolves_with_an_empty_cache() {
    let db = test_db();
    insert_staff(&db, "a1", "admin1", "admin", true, Some("hash"));
    db.execute("INSERT INTO auth_sessions (id, staff_user_id, expires_at, created_at) VALUES ('local', 'a1', 9999999999, '0')", []).unwrap();
    let cache = Mutex::new(None);
    let user = resolve_session_user(&db, &cache).unwrap().expect("a valid saved session must resolve");
    assert_eq!(user.id, "a1");
    assert!(cache.lock().unwrap().is_some(), "the resolved session must be cached for the next call");
    assert_eq!(require_admin_session(&db, &cache).unwrap().id, "a1");
  }

  #[test]
  fn saved_session_overrides_a_stale_cached_user() {
    let db = test_db();
    insert_staff(&db, "a1", "admin1", "admin", true, Some("hash"));
    insert_staff(&db, "a2", "admin2", "admin", true, Some("hash"));
    db.execute("INSERT INTO auth_sessions (id, staff_user_id, expires_at, created_at) VALUES ('local', 'a2', 9999999999, '0')", []).unwrap();
    let cache = Mutex::new(Some(admin_user("a1")));
    assert_eq!(resolve_session_user(&db, &cache).unwrap().unwrap().id, "a2", "the persisted session is authoritative over the cache");
  }

  #[test]
  fn deactivated_user_saved_session_is_refused() {
    let db = test_db();
    insert_staff(&db, "a1", "admin1", "admin", false, Some("hash"));
    db.execute("INSERT INTO auth_sessions (id, staff_user_id, expires_at, created_at) VALUES ('local', 'a1', 9999999999, '0')", []).unwrap();
    let cache = Mutex::new(Some(admin_user("a1")));
    assert!(resolve_session_user(&db, &cache).unwrap().is_none(), "a saved session for an inactive user must not resolve");
    assert!(cache.lock().unwrap().is_none());
  }

  #[test]
  fn staff_role_normalization_accepts_product_aliases() {
    assert_eq!(normalize_staff_role("admin").as_deref(), Some("admin"));
    assert_eq!(normalize_staff_role("doctor").as_deref(), Some("doctor"));
    assert_eq!(normalize_staff_role("Practitioner").as_deref(), Some("doctor"));
    assert_eq!(normalize_staff_role("receptionist").as_deref(), Some("receptionist"));
    assert!(normalize_staff_role("owner").is_none());
  }

  #[test]
  fn username_uniqueness_is_case_insensitive_and_excludes_self() {
    let db = test_db();
    insert_staff(&db, "a1", "admin1", "admin", true, Some("hash"));
    insert_staff(&db, "r1", "recept1", "receptionist", true, None);
    assert!(staff_username_taken(&db, "ADMIN1", None).unwrap());
    assert!(!staff_username_taken(&db, "admin1", Some("a1")).unwrap());
    assert!(staff_username_taken(&db, "admin1", Some("r1")).unwrap());
    assert!(!staff_username_taken(&db, "freshname", None).unwrap());
  }

  #[test]
  fn last_credentialed_admin_protection_on_staff_update() {
    let db = test_db();
    insert_staff(&db, "a1", "admin1", "admin", true, Some("hash"));
    insert_staff(&db, "a2", "admin2", "admin", true, Some("hash"));
    insert_staff(&db, "r1", "recept1", "receptionist", true, None);
    assert!(assert_credentialed_admin_retained(&db, "a1", "doctor", true).is_ok());
    assert!(assert_credentialed_admin_retained(&db, "r1", "doctor", false).is_ok());
    assert!(assert_credentialed_admin_retained(&db, "a2", "admin", true).is_ok());
    db.execute("UPDATE staff_users SET is_active=0 WHERE id='a1'", []).unwrap();
    assert_eq!(assert_credentialed_admin_retained(&db, "a2", "doctor", true).unwrap_err(), "STAFF_LAST_ADMIN_REQUIRED");
    assert_eq!(assert_credentialed_admin_retained(&db, "a2", "admin", false).unwrap_err(), "STAFF_LAST_ADMIN_REQUIRED");
  }

  #[test]
  fn lookup_staff_returns_safe_fields_only() {
    let db = test_db();
    insert_staff(&db, "a1", "admin1", "admin", true, Some("secret-hash"));
    insert_staff(&db, "r1", "recept1", "receptionist", true, None);
    let staff = lookup_staff(&db, "a1").unwrap().unwrap();
    assert_eq!(staff.id, "a1");
    assert_eq!(staff.username, "admin1");
    assert_eq!(staff.role, "admin");
    assert!(staff.is_active);
    assert!(staff.has_credentials, "safe staff must expose credential presence as a boolean");
    assert!(!lookup_staff(&db, "r1").unwrap().unwrap().has_credentials);
    assert!(lookup_staff(&db, "missing").unwrap().is_none());
  }

  fn unique_dir(label: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("clinic-desk-test-{label}-{}-{}", std::process::id(), timestamp_millis()));
    path
  }

  fn create_schema(path: &Path) {
    let db = Connection::open(path).expect("create backup file");
    for (_,sql) in database::MIGRATIONS { db.execute_batch(sql).unwrap(); }
  }

  fn default_checksums() -> BTreeMap<i64, Vec<u8>> {
    (1..=CURRENT_SCHEMA_VERSION).map(|version| (version, vec![version as u8; 8])).collect()
  }

  fn add_migration_rows(path: &Path, checksums: &BTreeMap<i64, Vec<u8>>, rows: &[(i64, bool)]) {
    let db = Connection::open(path).unwrap();
    db.execute("CREATE TABLE _sqlx_migrations (version INTEGER, description TEXT, installed_on TEXT, success INTEGER, checksum BLOB, execution_time INTEGER)", []).unwrap();
    for (version, success) in rows {
      let checksum = checksums.get(version).cloned().unwrap_or_else(|| vec![0u8; 8]);
      db.execute(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES (?1, ?2, ?3, ?4, 0)",
        params![version, format!("migration-{version}"), if *success { 1 } else { 0 }, checksum],
      ).unwrap();
    }
  }

  fn valid_rows() -> Vec<(i64, bool)> { (1..=CURRENT_SCHEMA_VERSION).map(|version| (version, true)).collect() }

  fn write_valid_backup(path: &Path) {
    create_schema(path);
    add_migration_rows(path, &default_checksums(), &valid_rows());
  }

  #[test]
  fn restore_validation_accepts_supported_schema() {
    let path = temp_path("valid");
    write_valid_backup(&path);
    let reference = default_checksums();
    let result = validate_restore_candidate(&path, Some(&reference));
    let _ = std::fs::remove_file(&path);
    assert!(result.is_ok(), "expected valid backup, got {result:?}");
  }

  #[test]
  fn restore_validation_accepts_supported_schema_without_reference() {
    let path = temp_path("valid-no-ref");
    write_valid_backup(&path);
    let result = validate_restore_candidate(&path, None);
    let _ = std::fs::remove_file(&path);
    assert!(result.is_ok(), "expected valid backup, got {result:?}");
  }

  #[test]
  fn restore_validation_rejects_non_database_files() {
    let path = temp_path("garbage");
    std::fs::write(&path, b"this is not a sqlite database").unwrap();
    let result = validate_restore_candidate(&path, None);
    let _ = std::fs::remove_file(&path);
    assert_eq!(result.unwrap_err(), "RESTORE_INVALID_BACKUP");
  }

  #[test]
  fn restore_validation_accepts_a_previous_release_backup() {
    let path = temp_path("previous");
    create_schema(&path);
    Connection::open(&path).unwrap().execute_batch("DROP TABLE patient_private_notes; DROP TABLE private_notes_grants; DROP TABLE private_notes_recovery; DROP TABLE private_notes_keyring;").unwrap();
    add_migration_rows(&path, &default_checksums(), &valid_rows()[..4]);
    let result = validate_restore_candidate(&path, Some(&default_checksums()));
    let _ = std::fs::remove_file(&path);
    assert!(result.is_ok(), "{result:?}");
  }

  #[test]
  fn restore_validation_rejects_missing_schema() {
    let path = temp_path("empty");
    Connection::open(&path).unwrap().execute_batch("CREATE TABLE clinic_settings (id TEXT)").unwrap();
    let result = validate_restore_candidate(&path, None);
    let _ = std::fs::remove_file(&path);
    assert_eq!(result.unwrap_err(), "RESTORE_INCOMPATIBLE_SCHEMA");
  }

  #[test]
  fn restore_validation_rejects_missing_migration_records() {
    let path = temp_path("no-migrations");
    create_schema(&path);
    let result = validate_restore_candidate(&path, None);
    let _ = std::fs::remove_file(&path);
    assert_eq!(result.unwrap_err(), "RESTORE_INCOMPATIBLE_SCHEMA");
  }

  #[test]
  fn restore_validation_rejects_incomplete_migration_set() {
    let path = temp_path("incomplete");
    create_schema(&path);
    add_migration_rows(&path, &default_checksums(), &[(1, true), (2, true), (4, true)]);
    let result = validate_restore_candidate(&path, None);
    let _ = std::fs::remove_file(&path);
    assert_eq!(result.unwrap_err(), "RESTORE_INCOMPATIBLE_SCHEMA");
  }

  #[test]
  fn restore_validation_rejects_failed_migration_flag() {
    let path = temp_path("failed-migration");
    create_schema(&path);
    add_migration_rows(&path, &default_checksums(), &[(1, true), (2, true), (3, false), (4, true)]);
    let result = validate_restore_candidate(&path, None);
    let _ = std::fs::remove_file(&path);
    assert_eq!(result.unwrap_err(), "RESTORE_INCOMPATIBLE_SCHEMA");
  }

  #[test]
  fn restore_validation_rejects_newer_schema_version() {
    let path = temp_path("future");
    create_schema(&path);
    let mut rows = valid_rows();
    rows.push((CURRENT_SCHEMA_VERSION + 1, true));
    add_migration_rows(&path, &default_checksums(), &rows);
    let result = validate_restore_candidate(&path, None);
    let _ = std::fs::remove_file(&path);
    assert_eq!(result.unwrap_err(), "RESTORE_SCHEMA_TOO_NEW");
  }

  #[test]
  fn restore_validation_rejects_checksum_mismatch() {
    let path = temp_path("checksum");
    write_valid_backup(&path);
    let mut reference = default_checksums();
    reference.insert(2, vec![0xAA; 8]);
    let result = validate_restore_candidate(&path, Some(&reference));
    let _ = std::fs::remove_file(&path);
    assert_eq!(result.unwrap_err(), "RESTORE_CHECKSUM_MISMATCH");
  }

  #[test]
  fn move_files_with_rollback_moves_all_existing_files() {
    let dir = unique_dir("move-ok");
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("clinic-desk.db");
    let target = dir.join("backup.db");
    std::fs::write(&source, b"database").unwrap();
    move_files_with_rollback(&[(source.clone(), target.clone())]).unwrap();
    assert!(!source.exists());
    assert!(target.is_file());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn partial_move_failure_rolls_back_already_moved_files() {
    let dir = unique_dir("move-partial");
    std::fs::create_dir_all(&dir).unwrap();
    let first = dir.join("clinic-desk.db");
    let first_target = dir.join("safety.db");
    let second = dir.join("clinic-desk.db-wal");
    let second_target = dir.join("safety.db-wal");
    std::fs::write(&first, b"database").unwrap();
    std::fs::write(&second, b"wal").unwrap();
    std::fs::create_dir_all(&second_target).unwrap();
    let result = move_files_with_rollback(&[(first.clone(), first_target.clone()), (second.clone(), second_target.clone())]);
    assert_eq!(result.unwrap_err(), "RESTORE_UNAVAILABLE");
    assert!(first.is_file(), "first file must be restored");
    assert!(!first_target.exists(), "moved first file must be rolled back");
    assert!(second.is_file(), "failing file must be left untouched");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn recovery_error_distinguishes_incomplete_rollback() {
    assert_eq!(recovery_error("RESTORE_ROLLBACK_FAILED".to_string()), "DATABASE_RECOVERY_ROLLBACK_INCOMPLETE");
    assert_eq!(recovery_error("RESTORE_UNAVAILABLE".to_string()), "DATABASE_RECOVERY_UNAVAILABLE");
    assert_eq!(recovery_error("something-else".to_string()), "DATABASE_RECOVERY_UNAVAILABLE");
  }

  #[test]
  fn backup_list_details_come_from_the_managed_name() {
    let dir = std::env::temp_dir();
    for (name, kind, created) in [
      ("clinic-desk-auto-12.db", "auto", Some(12)), ("clinic-desk-before-upgrade-13-1.db", "upgrade", Some(13)),
      ("clinic-desk-backup-14.db", "manual", Some(14)), ("clinic-desk-safety-15.db", "safety", Some(15)),
      ("clinic-desk-before-restore-16.db", "safety", Some(16)), ("clinic-desk-before-factory-reset-17.db", "safety", Some(17)),
      ("clinic-desk-18.db", "other", Some(18)), ("clinic-desk-mine.db", "other", None),
    ] {
      let info = backup_info(&dir, name.into());
      assert_eq!((info.name.as_str(), info.kind, info.created_at), (name, kind, created));
    }
  }

  #[test]
  fn unique_backup_name_avoids_existing_names() {
    let dir = unique_dir("names");
    std::fs::create_dir_all(&dir).unwrap();
    let first = unique_backup_name(&dir);
    assert!(is_backup_name(&first));
    std::fs::write(dir.join(&first), b"x").unwrap();
    let second = unique_backup_name(&dir);
    assert_ne!(first, second);
    assert!(is_backup_name(&second));
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn stage_database_recovery_moves_all_files() {
    let dir = unique_dir("recovery-ok");
    std::fs::create_dir_all(&dir).unwrap();
    let database = dir.join("clinic-desk.db");
    let wal = dir.join("clinic-desk.db-wal");
    std::fs::write(&database, b"db").unwrap();
    std::fs::write(&wal, b"wal").unwrap();
    let backups = dir.join("backups");
    std::fs::create_dir_all(&backups).unwrap();
    let name = unique_backup_name(&backups);
    stage_database_recovery(&database, &backups, &name).unwrap();
    assert!(!database.exists());
    assert!(!wal.exists());
    assert!(backups.join(&name).is_file());
    assert!(backups.join(format!("{name}-wal")).is_file());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn stage_database_recovery_rolls_back_on_partial_failure() {
    let dir = unique_dir("recovery-partial");
    std::fs::create_dir_all(&dir).unwrap();
    let database = dir.join("clinic-desk.db");
    let wal = dir.join("clinic-desk.db-wal");
    std::fs::write(&database, b"db").unwrap();
    std::fs::write(&wal, b"wal").unwrap();
    let backups = dir.join("backups");
    std::fs::create_dir_all(&backups).unwrap();
    let name = unique_backup_name(&backups);
    std::fs::create_dir_all(backups.join(&name)).unwrap();
    let result = stage_database_recovery(&database, &backups, &name);
    assert_eq!(result.unwrap_err(), "RESTORE_UNAVAILABLE");
    assert!(database.is_file(), "main database must be restored");
    assert!(wal.is_file(), "wal must be rolled back");
    let _ = std::fs::remove_dir_all(&dir);
  }

  // Builds a schema-complete source database in WAL mode with one committed row that is
  // left in the `-wal` sidecar (autocheckpoint disabled). The returned connection must stay
  // alive for the duration of the test; dropping it would checkpoint the WAL into the main
  // file and defeat the purpose.
  fn wal_source_with_committed_row(path: &Path) -> Connection {
    let db = Connection::open(path).expect("open wal source");
    for (_,sql) in database::MIGRATIONS { db.execute_batch(sql).unwrap(); }
    add_migration_rows(path, &default_checksums(), &valid_rows());
    let mode: String = db.query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0)).unwrap();
    assert_eq!(mode, "wal");
    db.execute_batch("PRAGMA wal_autocheckpoint=0").unwrap();
    db.execute(
      "INSERT INTO audit_log (id, actor_staff_user_id, action, entity_type, entity_id, details_json, created_at) VALUES ('wal-committed-row', NULL, 'test.wal', 'test', 'test', NULL, '0')",
      [],
    ).unwrap();
    db
  }

  fn open_read_only(path: &Path) -> Connection {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
  }

  #[test]
  fn snapshot_folds_committed_wal_content_into_standalone_file() {
    let dir = unique_dir("snapshot-wal");
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("clinic-desk-safety-1.db");
    let wal = dir.join("clinic-desk-safety-1.db-wal");
    let writer = wal_source_with_committed_row(&source);
    assert!(wal.is_file(), "the committed row must be sitting in the wal sidecar");

    let pending = dir.join("restore-pending.db");
    snapshot_sqlite_database(&source, &pending).unwrap();

    let snapshot = open_read_only(&pending);
    let count: i64 = snapshot.query_row("SELECT count(*) FROM audit_log WHERE id='wal-committed-row'", [], |row| row.get(0)).unwrap();
    assert_eq!(count, 1, "committed wal content must survive into the standalone snapshot");
    assert!(validate_restore_candidate(&pending, None).is_ok(), "snapshot must be a valid restore candidate");
    assert!(!dir.join("restore-pending.db-wal").exists(), "snapshot must be a single standalone file");

    assert!(source.is_file(), "source main file must not be moved or deleted");
    assert!(wal.is_file(), "source wal sidecar must not be moved or deleted");
    drop(snapshot);
    drop(writer);
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn snapshot_of_main_file_alone_would_drop_committed_wal_content() {
    let dir = unique_dir("snapshot-wal-proof");
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("clinic-desk-safety-2.db");
    let writer = wal_source_with_committed_row(&source);

    let main_only = dir.join("main-only.db");
    std::fs::copy(&source, &main_only).unwrap();
    let db = open_read_only(&main_only);
    let count: i64 = db.query_row("SELECT count(*) FROM audit_log WHERE id='wal-committed-row'", [], |row| row.get(0)).unwrap();
    assert_eq!(count, 0, "the committed row is not in the main file (documenting the data-loss the snapshot prevents)");

    drop(db);
    drop(writer);
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn snapshot_rejects_missing_source() {
    let dir = unique_dir("snapshot-missing");
    std::fs::create_dir_all(&dir).unwrap();
    let destination = dir.join("restore-pending.db");
    let result = snapshot_sqlite_database(&dir.join("absent.db"), &destination);
    assert_eq!(result.unwrap_err(), "RESTORE_INVALID_BACKUP");
    assert!(!destination.exists());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn snapshot_failure_leaves_no_destination_and_keeps_source() {
    let dir = unique_dir("snapshot-garbage");
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("broken.db");
    std::fs::write(&source, b"not a sqlite database").unwrap();
    let destination = dir.join("restore-pending.db");
    let result = snapshot_sqlite_database(&source, &destination);
    assert_eq!(result.unwrap_err(), "RESTORE_UNAVAILABLE");
    assert!(!destination.exists(), "a failed snapshot must not leave a partial destination");
    assert!(source.is_file(), "source must be untouched on failure");
    assert_eq!(std::fs::read(&source).unwrap(), b"not a sqlite database".to_vec());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn snapshot_refuses_existing_destination_and_keeps_source() {
    let dir = unique_dir("snapshot-dest-dir");
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("clinic-desk-backup-1.db");
    write_valid_backup(&source);
    let destination = dir.join("restore-pending.db");
    std::fs::create_dir_all(&destination).unwrap();
    let result = snapshot_sqlite_database(&source, &destination);
    assert_eq!(result.unwrap_err(), "RESTORE_UNAVAILABLE");
    assert!(destination.is_dir(), "an existing destination must not be removed");
    assert!(source.is_file(), "source must be untouched on failure");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn same_file_detection_uses_canonical_paths_and_raw_fallback() {
    let dir = unique_dir("same-file");
    std::fs::create_dir_all(&dir).unwrap();
    let database = dir.join("clinic-desk.db");
    std::fs::write(&database, b"db").unwrap();
    assert!(paths_refer_to_same_file(&database, &database));
    assert!(!paths_refer_to_same_file(&database, &dir.join("other.db")));
    // A destination that does not exist yet cannot be canonicalized and falls back to comparison.
    let missing = dir.join("absent-export.db");
    assert!(paths_refer_to_same_file(&missing, &missing));
    assert!(!paths_refer_to_same_file(&missing, &database));
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn app_data_guard_rejects_managed_paths_and_allows_external_destinations() {
    let root = unique_dir("appdata-guard");
    std::fs::create_dir_all(root.join("backups")).unwrap();
    std::fs::create_dir_all(root.join("exports")).unwrap();
    std::fs::write(root.join("clinic-desk.db"), b"db").unwrap();
    std::fs::write(root.join("clinic-desk.db-wal"), b"wal").unwrap();
    std::fs::write(root.join("restore-pending.flag"), b"delete").unwrap();
    std::fs::write(root.join("backups").join("clinic-desk-1.db"), b"backup").unwrap();

    // Everything inside the app-data tree is protected: the live database and its sidecars, the
    // restore flags, the CSV exports folder, managed backups, and any nested subdirectory.
    for managed in [
      root.clone(),
      root.join("clinic-desk.db"),
      root.join("clinic-desk.db-wal"),
      root.join("restore-pending.flag"),
      root.join("exports").join("patients.csv"),
      root.join("backups").join("clinic-desk-1.db"),
      root.join("backups").join("nested").join("clinic-desk-2.db"),
    ] {
      assert!(path_is_within_root(&root, &managed), "{} must be rejected", managed.display());
    }

    // External destinations keep working, including one that does not exist yet.
    let external = unique_dir("appdata-external");
    std::fs::create_dir_all(&external).unwrap();
    std::fs::write(external.join("existing.db"), b"x").unwrap();
    assert!(!path_is_within_root(&root, &external.join("chosen.db")), "a not-yet-created external destination must be allowed");
    assert!(!path_is_within_root(&root, &external.join("existing.db")), "an existing external file must be allowed");
    assert!(!path_is_within_root(&root, &external.join("nested").join("chosen.db")), "a nested external destination must be allowed");

    // A symlinked parent that resolves back into app-data is still rejected, both for a path that does
    // not exist and for an existing file reached through the link.
    let link = unique_dir("appdata-link");
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(&root, &link).is_ok();
    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_dir(&root, &link).is_ok();
    #[cfg(not(any(unix, windows)))]
    let linked = false;
    if linked {
      assert!(path_is_within_root(&root, &link.join("chosen.db")), "a symlinked parent resolving into app-data must be rejected");
      assert!(path_is_within_root(&root, &link.join("clinic-desk.db")), "an existing file reached through a symlink must be rejected");
      let _ = std::fs::remove_file(&link);
    }

    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&external);
  }

  #[test]
  fn export_temp_is_unique_and_never_replaces_an_existing_entry() {
    let dir = unique_dir("export-temp-unique");
    std::fs::create_dir_all(&dir).unwrap();
    let first = create_unique_export_temp(&dir).unwrap();
    let second = create_unique_export_temp(&dir).unwrap();
    assert_ne!(first, second, "two exports must never be handed the same temporary path");
    assert!(first.is_dir() && second.is_dir(), "each reservation must be a fresh directory");
    assert!(first.is_dir(), "reserving a second path must not destroy the first");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn write_backup_snapshot_replaces_destination_only_on_success() {
    let dir = unique_dir("export-snapshot");
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("clinic-desk-backup-1.db");
    write_valid_backup(&source);
    let destination = dir.join("chosen-export.db");
    std::fs::write(&destination, b"preexisting").unwrap();
    write_backup_snapshot(&source, &destination).unwrap();
    assert!(validate_restore_candidate(&destination, None).is_ok(), "export must be a valid standalone snapshot");
    let leftovers = std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|entry| entry.file_name().to_string_lossy().starts_with(".clinic-desk-export")).count();
    assert_eq!(leftovers, 0, "no temporary export file may remain");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn write_backup_snapshot_failure_keeps_existing_destination() {
    let dir = unique_dir("export-snapshot-fail");
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("broken.db");
    std::fs::write(&source, b"not a sqlite database").unwrap();
    let destination = dir.join("chosen-export.db");
    std::fs::write(&destination, b"preexisting").unwrap();
    let result = write_backup_snapshot(&source, &destination);
    assert_eq!(result.unwrap_err(), "RESTORE_UNAVAILABLE");
    assert_eq!(std::fs::read(&destination).unwrap(), b"preexisting".to_vec(), "a failed export must not destroy an existing file");
    let _ = std::fs::remove_dir_all(&dir);
  }

  fn staging_leftovers(directory: &Path, prefix: &str) -> usize {
    std::fs::read_dir(directory).unwrap().filter_map(Result::ok)
      .filter(|entry| entry.file_name().to_string_lossy().starts_with(prefix))
      .count()
  }

  #[test]
  fn imported_backup_never_replaces_a_preexisting_entry_on_name_collision() {
    let dir = unique_dir("import-collision");
    std::fs::create_dir_all(&dir).unwrap();
    let source_a = dir.join("source-a.db");
    let source_b = dir.join("source-b.db");
    write_valid_backup(&source_a);
    write_valid_backup(&source_b);
    let staging_a = dir.join("staging-a.db");
    let staging_b = dir.join("staging-b.db");
    snapshot_sqlite_database(&source_a, &staging_a).unwrap();
    snapshot_sqlite_database(&source_b, &staging_b).unwrap();

    // Two imports that select the same millisecond base must not share a final name.
    let first = publish_staged_backup(&staging_a, &dir, 4242).unwrap();
    assert_eq!(first, "clinic-desk-4242.db");
    let first_bytes = std::fs::read(dir.join(&first)).unwrap();
    let second = publish_staged_backup(&staging_b, &dir, 4242).unwrap();
    assert_eq!(second, "clinic-desk-4242-1.db", "a colliding import must claim a fresh name");
    assert!(dir.join(&first).is_file(), "the first backup must still exist");
    assert_eq!(std::fs::read(dir.join(&first)).unwrap(), first_bytes, "a colliding import must not overwrite the first backup");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn publish_staged_backup_skips_candidate_with_orphan_wal_and_keeps_it_untouched() {
    let dir = unique_dir("import-orphan-wal");
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("source.db");
    write_valid_backup(&source);
    let staged = dir.join("staged.db");
    snapshot_sqlite_database(&source, &staged).unwrap();
    // An orphaned `-wal` with no `.db` of the same name: SQLite would attach it to a new `.db`.
    let orphan = dir.join("clinic-desk-4242.db-wal");
    std::fs::write(&orphan, b"orphan-wal").unwrap();

    let name = publish_staged_backup(&staged, &dir, 4242).unwrap();
    assert_eq!(name, "clinic-desk-4242-1.db", "a name with an orphan -wal must be skipped");
    assert!(!dir.join("clinic-desk-4242.db").exists(), "the orphaned name must not receive a new .db");
    assert_eq!(std::fs::read(&orphan).unwrap(), b"orphan-wal".to_vec(), "the orphan -wal must be untouched");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn publish_staged_backup_skips_candidate_with_orphan_shm_and_keeps_it_untouched() {
    let dir = unique_dir("import-orphan-shm");
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("source.db");
    write_valid_backup(&source);
    let staged = dir.join("staged.db");
    snapshot_sqlite_database(&source, &staged).unwrap();
    let orphan = dir.join("clinic-desk-4242.db-shm");
    std::fs::write(&orphan, b"orphan-shm").unwrap();

    let name = publish_staged_backup(&staged, &dir, 4242).unwrap();
    assert_eq!(name, "clinic-desk-4242-1.db", "a name with an orphan -shm must be skipped");
    assert!(!dir.join("clinic-desk-4242.db").exists(), "the orphaned name must not receive a new .db");
    assert_eq!(std::fs::read(&orphan).unwrap(), b"orphan-shm".to_vec(), "the orphan -shm must be untouched");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn imported_backup_validation_failure_leaves_existing_backups_and_no_staging() {
    let dir = unique_dir("import-fail");
    std::fs::create_dir_all(&dir).unwrap();
    let existing = dir.join("clinic-desk-existing.db");
    std::fs::write(&existing, b"owned-backup").unwrap();
    let broken = dir.join("broken.db");
    std::fs::write(&broken, b"not a sqlite database").unwrap();
    let result = publish_imported_backup(&broken, &dir, None);
    assert_eq!(result.unwrap_err(), "RESTORE_UNAVAILABLE");
    assert_eq!(std::fs::read(&existing).unwrap(), b"owned-backup".to_vec(), "a failed import must not touch an existing managed backup");
    assert_eq!(staging_leftovers(&dir, ".clinic-desk-import"), 0, "a failed import must leave no staging directory");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn imported_backup_publishes_a_valid_managed_backup_and_cleans_staging() {
    let dir = unique_dir("import-ok");
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("external.db");
    write_valid_backup(&source);
    let reference = default_checksums();
    let initial = std::fs::read(&source).unwrap();
    let name = publish_imported_backup(&source, &dir, Some(&reference)).unwrap();
    assert!(is_backup_name(&name));
    assert!(validate_restore_candidate(&dir.join(&name), Some(&reference)).is_ok(), "the published backup must be a valid restore candidate");
    assert_eq!(std::fs::read(&source).unwrap(), initial, "the external source must be left untouched");
    assert_eq!(staging_leftovers(&dir, ".clinic-desk-import"), 0, "a successful import must clean up its staging directory");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn finalize_recovery_marker_keeps_marker_only_on_incomplete_rollback() {
    let dir = unique_dir("marker-finalize");
    std::fs::create_dir_all(&dir).unwrap();
    let marker = dir.join(RECOVERY_MARKER);

    std::fs::write(&marker, b"1").unwrap();
    finalize_recovery_marker(&marker, &Ok(()));
    assert!(!marker.exists(), "a successful move clears the fail-closed marker");

    std::fs::write(&marker, b"1").unwrap();
    finalize_recovery_marker(&marker, &Err("RESTORE_UNAVAILABLE".to_string()));
    assert!(!marker.exists(), "a clean rollback leaves the workspace intact, so the marker is cleared");

    std::fs::write(&marker, b"1").unwrap();
    finalize_recovery_marker(&marker, &Err("RESTORE_ROLLBACK_FAILED".to_string()));
    assert!(marker.exists(), "an incomplete rollback must keep the marker so a partial database is never opened");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn guarded_recovery_sets_and_clears_marker_on_success() {
    let dir = unique_dir("guarded-ok");
    std::fs::create_dir_all(&dir).unwrap();
    let database = dir.join("clinic-desk.db");
    let wal = dir.join("clinic-desk.db-wal");
    std::fs::write(&database, b"db").unwrap();
    std::fs::write(&wal, b"wal").unwrap();
    let backups = dir.join("backups");
    std::fs::create_dir_all(&backups).unwrap();
    let name = unique_backup_name(&backups);
    let marker = dir.join(RECOVERY_MARKER);
    guarded_stage_database_recovery(&database, &backups, &name, &marker).unwrap();
    assert!(!database.exists() && !wal.exists());
    assert!(backups.join(&name).is_file());
    assert!(!marker.exists(), "marker must be cleared after a safe completion");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn guarded_recovery_clears_marker_on_full_rollback() {
    let dir = unique_dir("guarded-rollback");
    std::fs::create_dir_all(&dir).unwrap();
    let database = dir.join("clinic-desk.db");
    let wal = dir.join("clinic-desk.db-wal");
    std::fs::write(&database, b"db").unwrap();
    std::fs::write(&wal, b"wal").unwrap();
    let backups = dir.join("backups");
    std::fs::create_dir_all(&backups).unwrap();
    let name = unique_backup_name(&backups);
    std::fs::create_dir_all(backups.join(&name)).unwrap();
    let marker = dir.join(RECOVERY_MARKER);
    let result = guarded_stage_database_recovery(&database, &backups, &name, &marker);
    assert_eq!(result.unwrap_err(), "RESTORE_UNAVAILABLE");
    assert!(database.is_file() && wal.is_file(), "a clean rollback keeps the original files");
    assert!(!marker.exists(), "a clean rollback cleared the marker");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn guarded_recovery_refuses_retry_while_marker_present() {
    let dir = unique_dir("guarded-blocked");
    std::fs::create_dir_all(&dir).unwrap();
    let database = dir.join("clinic-desk.db");
    std::fs::write(&database, b"db").unwrap();
    let backups = dir.join("backups");
    std::fs::create_dir_all(&backups).unwrap();
    let name = unique_backup_name(&backups);
    let marker = dir.join(RECOVERY_MARKER);
    std::fs::write(&marker, b"1").unwrap();
    let result = guarded_stage_database_recovery(&database, &backups, &name, &marker);
    assert_eq!(result.unwrap_err(), "RESTORE_ROLLBACK_FAILED");
    assert!(database.is_file(), "a retry must not move files while the marker is present");
    assert!(marker.exists(), "the fail-closed marker must survive the refused retry");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn recovery_error_maps_marker_refusal_to_incomplete() {
    // A refused retry surfaces through the same reset mapping used by the UI.
    assert_eq!(recovery_error(guarded_retry_error()), "DATABASE_RECOVERY_ROLLBACK_INCOMPLETE");
  }

  fn guarded_retry_error() -> String {
    let dir = std::env::temp_dir().join(format!("clinic-desk-test-guarded-retry-{}-{}", std::process::id(), timestamp_millis()));
    let _ = std::fs::create_dir_all(&dir);
    let database = dir.join("clinic-desk.db");
    let _ = std::fs::write(&database, b"db");
    let backups = dir.join("backups");
    let _ = std::fs::create_dir_all(&backups);
    let marker = dir.join(RECOVERY_MARKER);
    let _ = std::fs::write(&marker, b"1");
    let code = guarded_stage_database_recovery(&database, &backups, "clinic-desk-x.db", &marker).unwrap_err();
    let _ = std::fs::remove_dir_all(&dir);
    code
  }
}
