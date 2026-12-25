//! Confidential clinical notes, readable by doctors and administrators only.
//!
//! One random notes key encrypts every note. It is stored only in wrapped form: once per
//! authorized user under a key derived from their password, once under the printed recovery
//! key, and briefly under a one-time access code. Roles are checked too, but possession of the
//! key is what protects a copied database file.
use super::*;
use argon2::{Algorithm, Argon2, Version};
use ring::{
    aead,
    rand::{SecureRandom, SystemRandom},
};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

type Key = Zeroizing<[u8; 32]>;
pub struct Unlocked {
    user_id: String,
    key: Key,
    used_at: u64,
}
pub struct NotesState(pub Mutex<Option<Unlocked>>);
type Vault = Mutex<Option<Unlocked>>;

pub const IDLE_SECONDS: u64 = 5 * 60;
const CODE_SECONDS: u64 = 24 * 60 * 60;
const MAX_NOTE: usize = 20_000;
// Stored per row so they can be raised later. Tests use a cheap setting.
const KDF_MEMORY_KIB: u32 = if cfg!(test) { 64 } else { 64 * 1024 };
const KDF_ITERATIONS: u32 = if cfg!(test) { 1 } else { 3 };

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    enabled: bool,
    has_access: bool,
    unlocked: bool,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    id: String,
    /// `None` when the stored note is damaged and cannot be authenticated.
    body: Option<String>,
    author_name: Option<String>,
    can_edit: bool,
    created_at: String,
    updated_at: String,
}

fn failed<E>(_: E) -> String {
    "NOTES_UNAVAILABLE".into()
}
fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    SystemRandom::new().fill(&mut bytes).map_err(failed)?;
    Ok(bytes)
}
/// Unambiguous associated data: ties a ciphertext to its purpose and its row.
fn context(parts: &[&str]) -> Vec<u8> {
    serde_json::json!(["clinic-notes-v1", parts])
        .to_string()
        .into_bytes()
}
fn cipher(key: &[u8; 32]) -> Result<aead::LessSafeKey> {
    aead::UnboundKey::new(&aead::AES_256_GCM, key)
        .map(aead::LessSafeKey::new)
        .map_err(failed)
}
fn seal(key: &[u8; 32], context: &[u8], plain: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
    let nonce: [u8; 12] = random()?;
    // Reserve the tag so the plaintext buffer is never reallocated and left behind.
    let mut data = Vec::with_capacity(plain.len() + aead::AES_256_GCM.tag_len());
    data.extend_from_slice(plain);
    cipher(key)?
        .seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(context),
            &mut data,
        )
        .map_err(failed)?;
    Ok((nonce.to_vec(), data))
}
fn open(key: &[u8; 32], context: &[u8], nonce: &[u8], data: Vec<u8>) -> Option<Zeroizing<Vec<u8>>> {
    let nonce = aead::Nonce::try_assume_unique_for_key(nonce).ok()?;
    let mut data = Zeroizing::new(data);
    let length = cipher(key)
        .ok()?
        .open_in_place(nonce, aead::Aad::from(context), &mut data)
        .ok()?
        .len();
    data.truncate(length);
    Some(data)
}
fn open_key(key: &[u8; 32], context: &[u8], nonce: &[u8], data: Vec<u8>) -> Option<Key> {
    let plain = open(key, context, nonce, data)?;
    let mut key = Key::default();
    if plain.len() != key.len() {
        return None;
    }
    key.copy_from_slice(&plain);
    Some(key)
}
fn password_key(password: &str, salt: &[u8], memory: u32, iterations: u32) -> Result<Key> {
    // Bound values read from the database before allocating memory for them.
    if memory > 256 * 1024 || iterations > 10 {
        return Err("NOTES_UNAVAILABLE".into());
    }
    let settings = argon2::Params::new(memory, iterations, 1, Some(32)).map_err(failed)?;
    let mut key = Key::default();
    Argon2::new(Algorithm::Argon2id, Version::V0x13, settings)
        .hash_password_into(password.as_bytes(), salt, &mut *key)
        .map_err(failed)?;
    Ok(key)
}
/// A 128-bit secret for a person to copy, and the key it stands for.
fn new_code() -> Result<(String, Key)> {
    let bytes: [u8; 16] = random()?;
    let digits: Vec<String> = bytes
        .chunks(2)
        .map(|pair| format!("{:02X}{:02X}", pair[0], pair[1]))
        .collect();
    let code = digits.join("-");
    let key = code_key(&code).ok_or("NOTES_UNAVAILABLE")?;
    Ok((code, key))
}
fn code_key(code: &str) -> Option<Key> {
    let digits: Zeroizing<String> = Zeroizing::new(
        code.chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .map(|c| c.to_ascii_uppercase())
            .collect(),
    );
    if digits.len() != 32 || !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut hash = Sha256::new();
    hash.update(b"clinic-notes-v1/code/");
    hash.update(digits.as_bytes());
    Some(Zeroizing::new(hash.finalize().into()))
}

fn clinician(db: &Connection, cache: &Cache) -> Result<SafeUser> {
    let user = signed_in(db, cache)?;
    if !matches!(user.role.as_str(), "admin" | "doctor") {
        return Err("NOTES_FORBIDDEN".into());
    }
    Ok(user)
}
fn notes_admin(db: &Connection, cache: &Cache) -> Result<SafeUser> {
    let user = clinician(db, cache)?;
    if user.role != "admin" {
        return Err("NOTES_FORBIDDEN".into());
    }
    Ok(user)
}
fn begin(db: &mut Connection) -> Result<Transaction<'_>> {
    db.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failed)
}
fn exists(db: &Connection, query: &str, args: impl Params) -> Result<bool> {
    db.query_row(query, args, |r| r.get(0)).map_err(failed)
}
fn enabled(db: &Connection) -> Result<bool> {
    exists(
        db,
        "SELECT EXISTS(SELECT 1 FROM private_notes_recovery)",
        [],
    )
}
fn has_access(db: &Connection, user_id: &str) -> Result<bool> {
    exists(
        db,
        "SELECT EXISTS(SELECT 1 FROM private_notes_keyring WHERE staff_user_id=?1)",
        [user_id],
    )
}
fn log(db: &Connection, user: &SafeUser, action: &str, kind: &str, entity: &str) -> Result<()> {
    crate::audit_event(db, Some(&user.id), action, kind, entity, None)
}

fn wrap_for_user(db: &Connection, user_id: &str, password: &str, key: &Key) -> Result<()> {
    let salt: [u8; 16] = random()?;
    let wrapping = password_key(password, &salt, KDF_MEMORY_KIB, KDF_ITERATIONS)?;
    let (nonce, wrapped) = seal(&wrapping, &context(&["user", user_id]), &key[..])?;
    db.execute("INSERT OR REPLACE INTO private_notes_keyring (staff_user_id,kdf_salt,kdf_memory_kib,kdf_iterations,wrap_nonce,wrapped_key,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7)", params![user_id,&salt[..],KDF_MEMORY_KIB,KDF_ITERATIONS,nonce,wrapped,stamp(db)?]).map_err(failed)?;
    Ok(())
}
fn unwrap_for_user(db: &Connection, user_id: &str, password: &str) -> Result<Key> {
    let row: Option<(Vec<u8>, u32, u32, Vec<u8>, Vec<u8>)> = db.query_row("SELECT kdf_salt,kdf_memory_kib,kdf_iterations,wrap_nonce,wrapped_key FROM private_notes_keyring WHERE staff_user_id=?1", [user_id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional().map_err(failed)?;
    let (salt, memory, iterations, nonce, wrapped) = row.ok_or("NOTES_ACCESS_REQUIRED")?;
    let wrapping = password_key(password, &salt, memory, iterations)?;
    open_key(&wrapping, &context(&["user", user_id]), &nonce, wrapped)
        .ok_or("NOTES_KEY_DAMAGED".into())
}
fn write_recovery(db: &Connection, key: &Key) -> Result<String> {
    let (code, wrapping) = new_code()?;
    let (nonce, wrapped) = seal(&wrapping, &context(&["recovery"]), &key[..])?;
    db.execute("INSERT OR REPLACE INTO private_notes_recovery (id,wrap_nonce,wrapped_key,created_at) VALUES ('default',?1,?2,?3)", params![nonce,wrapped,stamp(db)?]).map_err(failed)?;
    Ok(code)
}
/// Removes a user's stored access. Their in-memory key stops working with it.
pub fn drop_access(db: &Connection, user_id: &str) -> Result<()> {
    db.execute(
        "DELETE FROM private_notes_keyring WHERE staff_user_id=?1",
        [user_id],
    )
    .map_err(failed)?;
    db.execute(
        "DELETE FROM private_notes_grants WHERE staff_user_id=?1",
        [user_id],
    )
    .map_err(failed)?;
    Ok(())
}
/// Keeps access across a self-service password change, in the caller's transaction.
pub fn rewrap(db: &Connection, user_id: &str, current: &str, next: &str) -> Result<()> {
    if !has_access(db, user_id)? {
        return Ok(());
    }
    match unwrap_for_user(db, user_id, current) {
        Ok(key) => wrap_for_user(db, user_id, next, &key),
        // The password was already verified, so this copy was unusable. A new code replaces it.
        Err(code) if code == "NOTES_KEY_DAMAGED" => drop_access(db, user_id),
        Err(code) => Err(code),
    }
}

pub fn forget(vault: &Vault) -> Result<()> {
    *vault.lock().map_err(failed)? = None;
    Ok(())
}
fn remember(vault: &Vault, user: &SafeUser, key: Key) -> Result<()> {
    *vault.lock().map_err(failed)? = Some(Unlocked {
        user_id: user.id.clone(),
        key,
        used_at: crate::epoch(),
    });
    Ok(())
}
/// Returns the key while it belongs to this user, is in recent use and was not revoked.
fn current_key(db: &Connection, vault: &Vault, user: &SafeUser, touch: bool) -> Result<Key> {
    let allowed = has_access(db, &user.id)?;
    let mut held = vault.lock().map_err(failed)?;
    let now = crate::epoch();
    match held.as_mut() {
        Some(unlocked)
            if allowed
                && unlocked.user_id == user.id
                && (unlocked.used_at..unlocked.used_at + IDLE_SECONDS).contains(&now) =>
        {
            if touch {
                unlocked.used_at = now;
            }
            Ok(unlocked.key.clone())
        }
        _ => {
            *held = None;
            Err("NOTES_LOCKED".into())
        }
    }
}

pub fn status(db: &Connection, cache: &Cache, vault: &Vault) -> Result<Status> {
    let user = clinician(db, cache)?;
    Ok(Status {
        enabled: enabled(db)?,
        has_access: has_access(db, &user.id)?,
        unlocked: current_key(db, vault, &user, false).is_ok(),
    })
}
pub fn touch(db: &Connection, cache: &Cache, vault: &Vault) -> Result<()> {
    let user = clinician(db, cache)?;
    current_key(db, vault, &user, true).map(|_| ())
}
pub fn enable(db: &mut Connection, cache: &Cache, vault: &Vault, password: &str) -> Result<String> {
    let user = notes_admin(db, cache)?;
    crate::verify_password_with_lockout(db, &user.id, password)?;
    let tx = begin(db)?;
    let user = notes_admin(&tx, cache)?;
    if enabled(&tx)? {
        return Err("NOTES_ALREADY_ENABLED".into());
    }
    let key: Key = Zeroizing::new(random()?);
    wrap_for_user(&tx, &user.id, password, &key)?;
    let code = write_recovery(&tx, &key)?;
    log(&tx, &user, "notes.enable", "private_notes", "default")?;
    tx.commit().map_err(failed)?;
    remember(vault, &user, key)?;
    Ok(code)
}
pub fn replace_recovery_key(db: &mut Connection, cache: &Cache, password: &str) -> Result<String> {
    let user = notes_admin(db, cache)?;
    crate::verify_password_with_lockout(db, &user.id, password)?;
    let tx = begin(db)?;
    let user = notes_admin(&tx, cache)?;
    let key = unwrap_for_user(&tx, &user.id, password)?;
    let code = write_recovery(&tx, &key)?;
    log(
        &tx,
        &user,
        "notes.recovery_replace",
        "private_notes",
        "default",
    )?;
    tx.commit().map_err(failed)?;
    Ok(code)
}
pub fn unlock(db: &Connection, cache: &Cache, vault: &Vault, password: &str) -> Result<()> {
    let user = clinician(db, cache)?;
    crate::verify_password_with_lockout(db, &user.id, password)?;
    let key = unwrap_for_user(db, &user.id, password)?;
    log(db, &user, "notes.unlock", "staff_user", &user.id)?;
    remember(vault, &user, key)
}
pub fn issue_code(
    db: &mut Connection,
    cache: &Cache,
    vault: &Vault,
    staff_user_id: &str,
) -> Result<String> {
    let tx = begin(db)?;
    let user = notes_admin(&tx, cache)?;
    let key = current_key(&tx, vault, &user, true)?;
    if !exists(
        &tx,
        "SELECT EXISTS(SELECT 1 FROM staff_users WHERE id=?1 AND is_active=1 AND role IN ('admin','doctor') AND length(trim(password_hash))>0)",
        [staff_user_id],
    )? {
        return Err("NOTES_STAFF_INELIGIBLE".into());
    }
    let (code, wrapping) = new_code()?;
    let expires = crate::epoch() + CODE_SECONDS;
    let bound = context(&["grant", staff_user_id, &expires.to_string()]);
    let (nonce, wrapped) = seal(&wrapping, &bound, &key[..])?;
    tx.execute("INSERT OR REPLACE INTO private_notes_grants (staff_user_id,wrap_nonce,wrapped_key,expires_at) VALUES (?1,?2,?3,?4)", params![staff_user_id,nonce,wrapped,expires]).map_err(failed)?;
    log(&tx, &user, "notes.code_issue", "staff_user", staff_user_id)?;
    tx.commit().map_err(failed)?;
    Ok(code)
}
pub fn redeem_code(
    db: &mut Connection,
    cache: &Cache,
    vault: &Vault,
    password: &str,
    code: &str,
) -> Result<()> {
    let user = clinician(db, cache)?;
    crate::verify_password_with_lockout(db, &user.id, password)?;
    let tx = begin(db)?;
    let user = clinician(&tx, cache)?;
    let row: Option<(Vec<u8>, Vec<u8>, u64)> = tx.query_row("SELECT wrap_nonce,wrapped_key,expires_at FROM private_notes_grants WHERE staff_user_id=?1 AND expires_at>?2", params![user.id,crate::epoch()], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(failed)?;
    let (nonce, wrapped, expires) = row.ok_or("NOTES_CODE_INVALID")?;
    let bound = context(&["grant", &user.id, &expires.to_string()]);
    let key = code_key(code)
        .and_then(|wrapping| open_key(&wrapping, &bound, &nonce, wrapped))
        .ok_or("NOTES_CODE_INVALID")?;
    drop_access(&tx, &user.id)?;
    wrap_for_user(&tx, &user.id, password, &key)?;
    log(&tx, &user, "notes.code_redeem", "staff_user", &user.id)?;
    tx.commit().map_err(failed)?;
    remember(vault, &user, key)
}
/// Signed-out recovery. Opening the notes key proves possession of the printed recovery key,
/// which then sets a new password for an active administrator and restores their access.
pub fn recover_admin(
    db: &mut Connection,
    username: &str,
    recovery_key: &str,
    password: &str,
) -> Result<()> {
    if !crate::valid_password(password) {
        return Err("AUTH_PASSWORD_WEAK".into());
    }
    let tx = begin(db)?;
    // One answer for every mismatch, so usernames cannot be probed.
    let refused = "NOTES_RECOVERY_INVALID";
    let user_id: String = tx.query_row("SELECT id FROM staff_users WHERE username=?1 AND role='admin' AND is_active=1 AND length(trim(password_hash))>0", [crate::normalize_username(username)], |r| r.get(0)).optional().map_err(failed)?.ok_or(refused)?;
    let (nonce, wrapped): (Vec<u8>, Vec<u8>) = tx
        .query_row(
            "SELECT wrap_nonce,wrapped_key FROM private_notes_recovery WHERE id='default'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(failed)?
        .ok_or(refused)?;
    let key = code_key(recovery_key)
        .and_then(|wrapping| open_key(&wrapping, &context(&["recovery"]), &nonce, wrapped))
        .ok_or(refused)?;
    tx.execute("UPDATE staff_users SET password_hash=?1, password_updated_at=?2, failed_login_count=0, locked_until=NULL, updated_at=?2 WHERE id=?3", params![crate::hash_password(password)?,crate::now(),user_id]).map_err(failed)?;
    crate::invalidate_staff_sessions(&tx, &user_id)?;
    drop_access(&tx, &user_id)?;
    wrap_for_user(&tx, &user_id, password, &key)?;
    crate::audit(&tx, Some(&user_id), "auth.recovery_key_reset", &user_id)?;
    tx.commit().map_err(failed)
}

pub fn list(db: &Connection, cache: &Cache, vault: &Vault, patient_id: &str) -> Result<Vec<Note>> {
    let user = clinician(db, cache)?;
    let key = current_key(db, vault, &user, true)?;
    let mut statement = db.prepare("SELECT n.id,n.note_nonce,n.ciphertext,n.author_staff_user_id,s.display_name,n.created_at,n.updated_at FROM patient_private_notes n LEFT JOIN staff_users s ON s.id=n.author_staff_user_id WHERE n.patient_id=?1 ORDER BY n.created_at DESC, n.id").map_err(failed)?;
    let notes = statement
        .query_map([patient_id], |r| {
            let id: String = r.get(0)?;
            let author: Option<String> = r.get(3)?;
            let nonce: Vec<u8> = r.get(1)?;
            let body = open(
                &key,
                &context(&["note", patient_id, &id]),
                &nonce,
                r.get(2)?,
            )
            .and_then(|plain| String::from_utf8(plain.to_vec()).ok());
            Ok(Note {
                id,
                body,
                author_name: r.get(4)?,
                can_edit: user.role == "admin" || author.as_deref() == Some(&user.id),
                created_at: r.get(5)?,
                updated_at: r.get(6)?,
            })
        })
        .map_err(failed)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(failed)?;
    Ok(notes)
}
/// Only the author or an administrator may change a note.
fn editable(db: &Connection, user: &SafeUser, patient_id: &str, note_id: &str) -> Result<()> {
    let author: Option<String> = db
        .query_row(
            "SELECT author_staff_user_id FROM patient_private_notes WHERE id=?1 AND patient_id=?2",
            [note_id, patient_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(failed)?
        .ok_or("DATA_NOT_FOUND")?;
    if user.role != "admin" && author.as_deref() != Some(&user.id) {
        return Err("NOTES_EDIT_FORBIDDEN".into());
    }
    Ok(())
}
pub fn save(
    db: &mut Connection,
    cache: &Cache,
    vault: &Vault,
    patient_id: &str,
    note_id: Option<String>,
    body: &str,
) -> Result<()> {
    let tx = begin(db)?;
    let user = clinician(&tx, cache)?;
    let key = current_key(&tx, vault, &user, true)?;
    let body = Zeroizing::new(text(body, MAX_NOTE, true)?);
    let stamp = stamp(&tx)?;
    let editing = note_id.is_some();
    let note_id = match note_id {
        Some(note_id) => {
            editable(&tx, &user, patient_id, &note_id)?;
            note_id
        }
        None => {
            if !exists(
                &tx,
                "SELECT EXISTS(SELECT 1 FROM patients WHERE id=?1 AND archived_at IS NULL)",
                [patient_id],
            )? {
                return Err("PATIENT_ARCHIVED".into());
            }
            id(&tx)?
        }
    };
    let bound = context(&["note", patient_id, &note_id]);
    let (nonce, sealed) = seal(&key, &bound, body.as_bytes())?;
    if editing {
        tx.execute("UPDATE patient_private_notes SET note_nonce=?1,ciphertext=?2,updated_at=?3 WHERE id=?4", params![nonce,sealed,stamp,note_id]).map_err(failed)?;
    } else {
        tx.execute("INSERT INTO patient_private_notes (id,patient_id,author_staff_user_id,note_nonce,ciphertext,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?6)", params![note_id,patient_id,user.id,nonce,sealed,stamp]).map_err(failed)?;
    }
    let action = if editing {
        "notes.update"
    } else {
        "notes.create"
    };
    log(&tx, &user, action, "private_note", &note_id)?;
    tx.commit().map_err(failed)
}
pub fn delete(
    db: &mut Connection,
    cache: &Cache,
    vault: &Vault,
    patient_id: &str,
    note_id: &str,
) -> Result<()> {
    let tx = begin(db)?;
    let user = clinician(&tx, cache)?;
    current_key(&tx, vault, &user, true)?;
    editable(&tx, &user, patient_id, note_id)?;
    tx.execute("DELETE FROM patient_private_notes WHERE id=?1", [note_id])
        .map_err(failed)?;
    log(&tx, &user, "notes.delete", "private_note", note_id)?;
    tx.commit().map_err(failed)
}

type Auth<'a> = tauri::State<'a, crate::AuthState>;
type Notes<'a> = tauri::State<'a, NotesState>;

#[tauri::command]
pub fn private_notes_status(app: tauri::AppHandle, auth: Auth, notes: Notes) -> Result<Status> {
    status(&crate::open_db(&app)?, &auth.0, &notes.0)
}
#[tauri::command]
pub fn private_notes_touch(app: tauri::AppHandle, auth: Auth, notes: Notes) -> Result<()> {
    touch(&crate::open_db(&app)?, &auth.0, &notes.0)
}
#[tauri::command]
pub fn private_notes_lock(notes: Notes) -> Result<()> {
    forget(&notes.0)
}
#[tauri::command]
pub fn private_notes_enable(
    app: tauri::AppHandle,
    auth: Auth,
    notes: Notes,
    password: String,
) -> Result<String> {
    let password = Zeroizing::new(password);
    enable(&mut crate::open_db(&app)?, &auth.0, &notes.0, &password)
}
#[tauri::command]
pub fn private_notes_replace_recovery_key(
    app: tauri::AppHandle,
    auth: Auth,
    password: String,
) -> Result<String> {
    let password = Zeroizing::new(password);
    replace_recovery_key(&mut crate::open_db(&app)?, &auth.0, &password)
}
#[tauri::command]
pub fn private_notes_unlock(
    app: tauri::AppHandle,
    auth: Auth,
    notes: Notes,
    password: String,
) -> Result<()> {
    let password = Zeroizing::new(password);
    unlock(&crate::open_db(&app)?, &auth.0, &notes.0, &password)
}
#[tauri::command]
pub fn private_notes_issue_code(
    app: tauri::AppHandle,
    auth: Auth,
    notes: Notes,
    staff_user_id: String,
) -> Result<String> {
    issue_code(
        &mut crate::open_db(&app)?,
        &auth.0,
        &notes.0,
        &staff_user_id,
    )
}
#[tauri::command]
pub fn private_notes_redeem_code(
    app: tauri::AppHandle,
    auth: Auth,
    notes: Notes,
    password: String,
    code: String,
) -> Result<()> {
    let (password, code) = (Zeroizing::new(password), Zeroizing::new(code));
    redeem_code(
        &mut crate::open_db(&app)?,
        &auth.0,
        &notes.0,
        &password,
        &code,
    )
}
#[tauri::command]
pub fn recover_admin_access(
    app: tauri::AppHandle,
    notes: Notes,
    username: String,
    recovery_key: String,
    password: String,
) -> Result<()> {
    let (recovery_key, password) = (Zeroizing::new(recovery_key), Zeroizing::new(password));
    recover_admin(
        &mut crate::open_db(&app)?,
        &username,
        &recovery_key,
        &password,
    )?;
    forget(&notes.0)
}
#[tauri::command]
pub fn private_notes_list(
    app: tauri::AppHandle,
    auth: Auth,
    notes: Notes,
    patient_id: String,
) -> Result<Vec<Note>> {
    list(&crate::open_db(&app)?, &auth.0, &notes.0, &patient_id)
}
#[tauri::command]
pub fn private_notes_save(
    app: tauri::AppHandle,
    auth: Auth,
    notes: Notes,
    patient_id: String,
    note_id: Option<String>,
    body: String,
) -> Result<()> {
    let body = Zeroizing::new(body);
    let mut db = crate::open_db(&app)?;
    save(&mut db, &auth.0, &notes.0, &patient_id, note_id, &body)
}
#[tauri::command]
pub fn private_notes_delete(
    app: tauri::AppHandle,
    auth: Auth,
    notes: Notes,
    patient_id: String,
    note_id: String,
) -> Result<()> {
    let mut db = crate::open_db(&app)?;
    delete(&mut db, &auth.0, &notes.0, &patient_id, &note_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWORD: &str = "admin-password";
    const DOCTOR_PASSWORD: &str = "doctor-password";
    fn setup() -> (Connection, Cache, Vault) {
        let mut db = Connection::open_in_memory().unwrap();
        crate::database::initialize(&mut db).unwrap();
        for (id, role, password) in [
            ("admin", "admin", PASSWORD),
            ("doctor", "doctor", DOCTOR_PASSWORD),
            ("other", "doctor", DOCTOR_PASSWORD),
            ("desk", "receptionist", DOCTOR_PASSWORD),
        ] {
            db.execute("INSERT INTO staff_users (id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES (?1,?1,?2,?1,?3,1,'0','0')", params![id, crate::hash_password(password).unwrap(), role]).unwrap();
        }
        for id in ["p1", "p2"] {
            db.execute(
                "INSERT INTO patients (id,full_name,created_at,updated_at) VALUES (?1,?1,'0','0')",
                [id],
            )
            .unwrap();
        }
        login(&db, "admin");
        (db, Mutex::new(None), Mutex::new(None))
    }
    fn login(db: &Connection, user: &str) {
        db.execute("INSERT OR REPLACE INTO auth_sessions (id,staff_user_id,expires_at,created_at) VALUES ('local',?1,?2,'0')", params![user, crate::epoch() + 3600]).unwrap();
    }
    fn grant(db: &mut Connection, cache: &Cache, vault: &Vault, user: &str) {
        login(db, "admin");
        unlock(db, cache, vault, PASSWORD).unwrap();
        let code = issue_code(db, cache, vault, user).unwrap();
        login(db, user);
        redeem_code(db, cache, vault, DOCTOR_PASSWORD, &code.to_lowercase()).unwrap();
    }
    fn code<T>(value: Result<T>) -> String {
        value.err().expect("must be refused")
    }

    #[test]
    fn notes_are_encrypted_and_shared_between_clinicians() {
        let (mut db, cache, vault) = setup();
        enable(&mut db, &cache, &vault, PASSWORD).unwrap();
        assert_eq!(
            code(enable(&mut db, &cache, &vault, PASSWORD)),
            "NOTES_ALREADY_ENABLED"
        );
        save(&mut db, &cache, &vault, "p1", None, " secret diagnosis ").unwrap();
        let stored: Vec<u8> = db
            .query_row("SELECT ciphertext FROM patient_private_notes", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(!stored.windows(6).any(|w| w == b"secret"));
        grant(&mut db, &cache, &vault, "doctor");
        let notes = list(&db, &cache, &vault, "p1").unwrap();
        assert_eq!(notes[0].body.as_deref(), Some("secret diagnosis"));
        assert!(!notes[0].can_edit);
        assert!(list(&db, &cache, &vault, "p2").unwrap().is_empty());
        // Audit entries never carry note text.
        assert!(!exists(&db, "SELECT EXISTS(SELECT 1 FROM audit_log WHERE COALESCE(details_json,'') LIKE '%secret%')", []).unwrap());
    }

    #[test]
    fn receptionist_is_refused_even_with_an_unlocked_vault_or_changed_role() {
        let (mut db, cache, vault) = setup();
        enable(&mut db, &cache, &vault, PASSWORD).unwrap();
        save(&mut db, &cache, &vault, "p1", None, "secret").unwrap();
        login(&db, "desk");
        for result in [
            status(&db, &cache, &vault).map(|_| ()),
            touch(&db, &cache, &vault),
            unlock(&db, &cache, &vault, DOCTOR_PASSWORD),
            enable(&mut db, &cache, &vault, DOCTOR_PASSWORD).map(|_| ()),
            replace_recovery_key(&mut db, &cache, DOCTOR_PASSWORD).map(|_| ()),
            issue_code(&mut db, &cache, &vault, "desk").map(|_| ()),
            redeem_code(&mut db, &cache, &vault, DOCTOR_PASSWORD, "x"),
            list(&db, &cache, &vault, "p1").map(|_| ()),
            save(&mut db, &cache, &vault, "p1", None, "x"),
            delete(&mut db, &cache, &vault, "p1", "x"),
        ] {
            assert_eq!(code(result), "NOTES_FORBIDDEN");
        }
        // Editing the role in the database file still yields no key.
        db.execute("UPDATE staff_users SET role='admin' WHERE id='desk'", [])
            .unwrap();
        assert_eq!(code(list(&db, &cache, &vault, "p1")), "NOTES_LOCKED");
        assert_eq!(
            code(unlock(&db, &cache, &vault, DOCTOR_PASSWORD)),
            "NOTES_ACCESS_REQUIRED"
        );
        db.execute("DELETE FROM auth_sessions", []).unwrap();
        assert_eq!(
            code(list(&db, &cache, &vault, "p1")),
            "DATA_UNAUTHENTICATED"
        );
    }

    #[test]
    fn only_the_author_or_an_admin_can_change_a_note() {
        let (mut db, cache, vault) = setup();
        enable(&mut db, &cache, &vault, PASSWORD).unwrap();
        grant(&mut db, &cache, &vault, "other");
        grant(&mut db, &cache, &vault, "doctor");
        save(&mut db, &cache, &vault, "p1", None, "first").unwrap();
        let note = list(&db, &cache, &vault, "p1").unwrap().remove(0);
        assert!(note.can_edit);
        save(
            &mut db,
            &cache,
            &vault,
            "p1",
            Some(note.id.clone()),
            "second",
        )
        .unwrap();
        assert_eq!(
            code(save(
                &mut db,
                &cache,
                &vault,
                "p2",
                Some(note.id.clone()),
                "x"
            )),
            "DATA_NOT_FOUND"
        );
        login(&db, "other");
        unlock(&db, &cache, &vault, DOCTOR_PASSWORD).unwrap();
        assert_eq!(
            code(save(
                &mut db,
                &cache,
                &vault,
                "p1",
                Some(note.id.clone()),
                "x"
            )),
            "NOTES_EDIT_FORBIDDEN"
        );
        assert_eq!(
            code(delete(&mut db, &cache, &vault, "p1", &note.id)),
            "NOTES_EDIT_FORBIDDEN"
        );
        assert_eq!(
            list(&db, &cache, &vault, "p1").unwrap()[0].body.as_deref(),
            Some("second")
        );
        assert_eq!(
            code(issue_code(&mut db, &cache, &vault, "doctor")),
            "NOTES_FORBIDDEN"
        );
        login(&db, "admin");
        unlock(&db, &cache, &vault, PASSWORD).unwrap();
        save(
            &mut db,
            &cache,
            &vault,
            "p1",
            Some(note.id.clone()),
            "third",
        )
        .unwrap();
        delete(&mut db, &cache, &vault, "p1", &note.id).unwrap();
        assert!(list(&db, &cache, &vault, "p1").unwrap().is_empty());
        db.execute("UPDATE patients SET archived_at='0' WHERE id='p1'", [])
            .unwrap();
        assert_eq!(
            code(save(&mut db, &cache, &vault, "p1", None, "x")),
            "PATIENT_ARCHIVED"
        );
        assert_eq!(
            code(save(&mut db, &cache, &vault, "p2", None, "  ")),
            "DATA_INVALID"
        );
    }

    #[test]
    fn moved_or_altered_ciphertext_is_reported_as_damaged() {
        let (mut db, cache, vault) = setup();
        enable(&mut db, &cache, &vault, PASSWORD).unwrap();
        save(&mut db, &cache, &vault, "p1", None, "one").unwrap();
        db.execute("UPDATE patient_private_notes SET patient_id='p2'", [])
            .unwrap();
        assert!(list(&db, &cache, &vault, "p2").unwrap()[0].body.is_none());
        db.execute("UPDATE patient_private_notes SET patient_id='p1'", [])
            .unwrap();
        assert!(list(&db, &cache, &vault, "p1").unwrap()[0].body.is_some());
        db.execute(
            "UPDATE patient_private_notes SET ciphertext=zeroblob(40)",
            [],
        )
        .unwrap();
        assert!(list(&db, &cache, &vault, "p1").unwrap()[0].body.is_none());
    }

    #[test]
    fn vault_locks_when_idle_and_for_another_user() {
        let (mut db, cache, vault) = setup();
        enable(&mut db, &cache, &vault, PASSWORD).unwrap();
        vault.lock().unwrap().as_mut().unwrap().used_at -= IDLE_SECONDS - 5;
        touch(&db, &cache, &vault).unwrap();
        vault.lock().unwrap().as_mut().unwrap().used_at -= IDLE_SECONDS;
        assert_eq!(code(touch(&db, &cache, &vault)), "NOTES_LOCKED");
        assert!(vault.lock().unwrap().is_none());
        unlock(&db, &cache, &vault, PASSWORD).unwrap();
        login(&db, "doctor");
        assert_eq!(code(list(&db, &cache, &vault, "p1")), "NOTES_LOCKED");
        assert!(vault.lock().unwrap().is_none());
    }

    #[test]
    fn wrong_passwords_share_the_sign_in_lockout() {
        let (mut db, cache, vault) = setup();
        enable(&mut db, &cache, &vault, PASSWORD).unwrap();
        for _ in 1..crate::MAX_LOGIN_FAILURES {
            assert_eq!(
                code(unlock(&db, &cache, &vault, "wrong")),
                "AUTH_INVALID_CREDENTIALS"
            );
        }
        assert_eq!(
            code(unlock(&db, &cache, &vault, "wrong")),
            "AUTH_ACCOUNT_LOCKED"
        );
        assert_eq!(
            code(unlock(&db, &cache, &vault, PASSWORD)),
            "AUTH_ACCOUNT_LOCKED"
        );
    }

    #[test]
    fn access_codes_are_personal_single_use_and_expire() {
        let (mut db, cache, vault) = setup();
        enable(&mut db, &cache, &vault, PASSWORD).unwrap();
        assert_eq!(
            code(issue_code(&mut db, &cache, &vault, "desk")),
            "NOTES_STAFF_INELIGIBLE"
        );
        let access = issue_code(&mut db, &cache, &vault, "doctor").unwrap();
        login(&db, "other");
        assert_eq!(
            code(redeem_code(
                &mut db,
                &cache,
                &vault,
                DOCTOR_PASSWORD,
                &access
            )),
            "NOTES_CODE_INVALID"
        );
        login(&db, "doctor");
        assert_eq!(
            code(redeem_code(
                &mut db,
                &cache,
                &vault,
                DOCTOR_PASSWORD,
                "0000"
            )),
            "NOTES_CODE_INVALID"
        );
        // Extending the expiry in the database invalidates the code.
        db.execute(
            "UPDATE private_notes_grants SET expires_at=expires_at+1",
            [],
        )
        .unwrap();
        assert_eq!(
            code(redeem_code(
                &mut db,
                &cache,
                &vault,
                DOCTOR_PASSWORD,
                &access
            )),
            "NOTES_CODE_INVALID"
        );
        db.execute(
            "UPDATE private_notes_grants SET expires_at=expires_at-1",
            [],
        )
        .unwrap();
        redeem_code(&mut db, &cache, &vault, DOCTOR_PASSWORD, &access).unwrap();
        assert_eq!(
            code(redeem_code(
                &mut db,
                &cache,
                &vault,
                DOCTOR_PASSWORD,
                &access
            )),
            "NOTES_CODE_INVALID"
        );
        login(&db, "admin");
        unlock(&db, &cache, &vault, PASSWORD).unwrap();
        let access = issue_code(&mut db, &cache, &vault, "other").unwrap();
        db.execute("UPDATE private_notes_grants SET expires_at=1", [])
            .unwrap();
        login(&db, "other");
        assert_eq!(
            code(redeem_code(
                &mut db,
                &cache,
                &vault,
                DOCTOR_PASSWORD,
                &access
            )),
            "NOTES_CODE_INVALID"
        );
    }

    #[test]
    fn password_changes_keep_access_and_staff_changes_revoke_it() {
        let (mut db, cache, vault) = setup();
        enable(&mut db, &cache, &vault, PASSWORD).unwrap();
        crate::change_password_core(&mut db, &cache, PASSWORD, "changed-password").unwrap();
        unlock(&db, &cache, &vault, "changed-password").unwrap();
        assert!(unlock(&db, &cache, &vault, PASSWORD).is_err());
        for change in ["password", "role", "inactive", "access"] {
            login(&db, "admin");
            unlock(&db, &cache, &vault, "changed-password").unwrap();
            let access = issue_code(&mut db, &cache, &vault, "doctor").unwrap();
            login(&db, "doctor");
            redeem_code(&mut db, &cache, &vault, DOCTOR_PASSWORD, &access).unwrap();
            login(&db, "admin");
            let (user, name) = ("doctor".to_owned(), "doctor".to_owned());
            match change {
                "password" => staff::admin_reset_staff_password_core(
                    &mut db,
                    &cache,
                    user,
                    DOCTOR_PASSWORD.into(),
                )
                .unwrap(),
                "role" => {
                    staff::admin_update_staff_core(
                        &mut db,
                        &cache,
                        user,
                        name.clone(),
                        name,
                        "receptionist".into(),
                        true,
                    )
                    .unwrap();
                }
                "inactive" => {
                    staff::admin_update_staff_core(
                        &mut db,
                        &cache,
                        user,
                        name.clone(),
                        name,
                        "doctor".into(),
                        false,
                    )
                    .unwrap();
                }
                _ => staff::admin_set_staff_access_core(
                    &mut db,
                    &cache,
                    user,
                    "receptionist".into(),
                    true,
                )
                .unwrap(),
            }
            assert!(!has_access(&db, "doctor").unwrap(), "{change}");
            db.execute(
                "UPDATE staff_users SET role='doctor', is_active=1 WHERE id='doctor'",
                [],
            )
            .unwrap();
            login(&db, "doctor");
            // A key still in memory is useless once the stored access is gone.
            assert_eq!(code(list(&db, &cache, &vault, "p1")), "NOTES_LOCKED");
        }
        // An ordinary profile edit keeps access.
        login(&db, "admin");
        staff::admin_update_staff_core(
            &mut db,
            &cache,
            "admin".into(),
            "Renamed".into(),
            "admin".into(),
            "admin".into(),
            true,
        )
        .unwrap();
        assert!(has_access(&db, "admin").unwrap());
    }

    #[test]
    fn recovery_key_restores_an_admin_and_can_be_replaced() {
        let (mut db, cache, vault) = setup();
        assert_eq!(
            code(recover_admin(&mut db, "admin", "x", "brand-new-password")),
            "NOTES_RECOVERY_INVALID"
        );
        let old = enable(&mut db, &cache, &vault, PASSWORD).unwrap();
        save(&mut db, &cache, &vault, "p1", None, "kept").unwrap();
        let key = replace_recovery_key(&mut db, &cache, PASSWORD).unwrap();
        for (user, recovery) in [("admin", &old), ("doctor", &key), ("nobody", &key)] {
            assert_eq!(
                code(recover_admin(&mut db, user, recovery, "brand-new-password")),
                "NOTES_RECOVERY_INVALID"
            );
        }
        assert_eq!(
            code(recover_admin(&mut db, "admin", &key, "short")),
            "AUTH_PASSWORD_WEAK"
        );
        recover_admin(&mut db, "ADMIN", &key, "brand-new-password").unwrap();
        // The previous session is revoked, and the old password no longer works.
        assert_eq!(code(status(&db, &cache, &vault)), "DATA_UNAUTHENTICATED");
        login(&db, "admin");
        assert_eq!(
            code(unlock(&db, &cache, &vault, PASSWORD)),
            "AUTH_INVALID_CREDENTIALS"
        );
        unlock(&db, &cache, &vault, "brand-new-password").unwrap();
        assert_eq!(
            list(&db, &cache, &vault, "p1").unwrap()[0].body.as_deref(),
            Some("kept")
        );
    }

    #[test]
    fn deleting_a_patient_deletes_their_private_notes() {
        let (mut db, cache, vault) = setup();
        enable(&mut db, &cache, &vault, PASSWORD).unwrap();
        save(&mut db, &cache, &vault, "p1", None, "gone").unwrap();
        db.execute("DELETE FROM patients WHERE id='p1'", [])
            .unwrap();
        assert!(
            !exists(
                &db,
                "SELECT EXISTS(SELECT 1 FROM patient_private_notes)",
                []
            )
            .unwrap()
        );
    }
}
