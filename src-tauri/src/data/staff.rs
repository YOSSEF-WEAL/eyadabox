use super::*;
use crate::*;

pub fn admin_create_staff_credentials_core(
    db: &mut Connection,
    cache: &Cache,
    staff_user_id: String,
    password: String,
) -> Result<()> {
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|_| "STAFF_UNAVAILABLE")?;
    let actor = crate::require_admin_session(&tx, cache)?;
    if !valid_password(&password) {
        return Err("STAFF_PASSWORD_WEAK".into());
    }
    if !staff_is_active(&tx, &staff_user_id)? {
        return Err("STAFF_NOT_FOUND".into());
    }
    if staff_has_credentials(&tx, &staff_user_id)? {
        return Err("STAFF_CREDENTIALS_ALREADY_SET".into());
    }
    let hash = hash_password(&password)?;
    tx.execute("UPDATE staff_users SET password_hash=?1, password_updated_at=?2, failed_login_count=0, locked_until=NULL, updated_at=?2 WHERE id=?3 AND is_active=1", params![hash, now(), staff_user_id]).map_err(|_| "STAFF_UNAVAILABLE")?;
    if active_credentialed_admin_count(&tx)? == 0 {
        return Err("STAFF_LAST_ADMIN_REQUIRED".into());
    }
    audit_event(
        &tx,
        Some(&actor.id),
        "staff.credentials_create",
        "staff_user",
        &staff_user_id,
        None,
    )?;
    tx.commit().map_err(|_| "STAFF_UNAVAILABLE")?;
    Ok(())
}

#[tauri::command]
pub fn admin_create_staff_credentials(
    app: AppHandle,
    state: State<AuthState>,
    staff_user_id: String,
    password: String,
) -> Result<()> {
    let mut db = crate::open_db(&app)?;
    admin_create_staff_credentials_core(&mut db, &state.0, staff_user_id, password)
}

pub fn admin_reset_staff_password_core(
    db: &mut Connection,
    cache: &Cache,
    staff_user_id: String,
    password: String,
) -> Result<()> {
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|_| "STAFF_UNAVAILABLE")?;
    let actor = crate::require_admin_session(&tx, cache)?;
    if !valid_password(&password) {
        return Err("STAFF_PASSWORD_WEAK".into());
    }
    if !staff_is_active(&tx, &staff_user_id)? {
        return Err("STAFF_NOT_FOUND".into());
    }
    if !staff_has_credentials(&tx, &staff_user_id)? {
        return Err("STAFF_CREDENTIALS_MISSING".into());
    }
    let hash = hash_password(&password)?;
    tx.execute("UPDATE staff_users SET password_hash=?1, password_updated_at=?2, failed_login_count=0, locked_until=NULL, updated_at=?2 WHERE id=?3 AND is_active=1", params![hash, now(), staff_user_id]).map_err(|_| "STAFF_UNAVAILABLE")?;
    if active_credentialed_admin_count(&tx)? == 0 {
        return Err("STAFF_LAST_ADMIN_REQUIRED".into());
    }
    invalidate_staff_sessions(&tx, &staff_user_id)?;
    // The old password wrapped their notes key; an administrator issues a new access code.
    private_notes::drop_access(&tx, &staff_user_id)?;
    audit_event(
        &tx,
        Some(&actor.id),
        "staff.password_reset",
        "staff_user",
        &staff_user_id,
        None,
    )?;
    tx.commit().map_err(|_| "STAFF_UNAVAILABLE")?;
    if staff_user_id == actor.id {
        *cache.lock().map_err(|_| "STAFF_UNAVAILABLE")? = None;
    }
    Ok(())
}

#[tauri::command]
pub fn admin_reset_staff_password(
    app: AppHandle,
    state: State<AuthState>,
    staff_user_id: String,
    password: String,
) -> Result<()> {
    let mut db = crate::open_db(&app)?;
    admin_reset_staff_password_core(&mut db, &state.0, staff_user_id, password)
}

pub fn admin_set_staff_access_core(
    db: &mut Connection,
    cache: &Cache,
    staff_user_id: String,
    role: String,
    is_active: bool,
) -> Result<()> {
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|_| "STAFF_UNAVAILABLE")?;
    let actor = crate::require_admin_session(&tx, cache)?;
    if !matches!(role.as_str(), "admin" | "doctor" | "receptionist") {
        return Err("STAFF_ROLE_INVALID".into());
    }
    let current: Option<(String, i64)> = tx
        .query_row(
            "SELECT role, is_active FROM staff_users WHERE id=?1",
            [&staff_user_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|_| "STAFF_UNAVAILABLE")?;
    let Some((current_role, current_active)) = current else {
        return Err("STAFF_NOT_FOUND".into());
    };
    let removes_credentialed_admin = current_role == "admin"
        && current_active == 1
        && staff_has_credentials(&tx, &staff_user_id)?
        && !(role == "admin" && is_active);
    if removes_credentialed_admin && remaining_credentialed_admins(&tx, &staff_user_id)? == 0 {
        return Err("STAFF_LAST_ADMIN_REQUIRED".into());
    }
    tx.execute(
        "UPDATE staff_users SET role=?1, is_active=?2, updated_at=?3 WHERE id=?4",
        params![role, if is_active { 1 } else { 0 }, now(), staff_user_id],
    )
    .map_err(|_| "STAFF_UNAVAILABLE")?;
    if !is_active {
        invalidate_staff_sessions(&tx, &staff_user_id)?;
    }
    if !is_active || role == "receptionist" {
        private_notes::drop_access(&tx, &staff_user_id)?;
    }
    let details = serde_json::json!({ "role": role, "isActive": is_active }).to_string();
    audit_event(
        &tx,
        Some(&actor.id),
        "staff.access_update",
        "staff_user",
        &staff_user_id,
        Some(&details),
    )?;
    tx.commit().map_err(|_| "STAFF_UNAVAILABLE")?;
    if staff_user_id == actor.id && !is_active {
        *cache.lock().map_err(|_| "STAFF_UNAVAILABLE")? = None;
    }
    Ok(())
}

#[tauri::command]
pub fn admin_set_staff_access(
    app: AppHandle,
    state: State<AuthState>,
    staff_user_id: String,
    role: String,
    is_active: bool,
) -> Result<()> {
    let mut db = crate::open_db(&app)?;
    admin_set_staff_access_core(&mut db, &state.0, staff_user_id, role, is_active)
}

pub fn admin_create_staff_core(
    db: &mut Connection,
    cache: &Cache,
    display_name: String,
    username: String,
    role: String,
    is_active: bool,
    password: Option<String>,
) -> Result<SafeStaff> {
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|_| "STAFF_UNAVAILABLE")?;
    let actor = crate::require_admin_session(&tx, cache)?;
    let name = display_name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 200 {
        return Err("STAFF_NAME_REQUIRED".into());
    }
    let username = normalize_username(&username);
    if !valid_username(&username) {
        return Err("STAFF_USERNAME_INVALID".into());
    }
    let role = normalize_staff_role(&role).ok_or("STAFF_ROLE_INVALID")?;
    if password
        .as_ref()
        .is_some_and(|value| !valid_password(value))
    {
        return Err("STAFF_PASSWORD_WEAK".into());
    }
    if staff_username_taken(&tx, &username, None)? {
        return Err("STAFF_USERNAME_TAKEN".into());
    }
    let id = format!("staff-{}", super::id(&tx)?);
    let stamp = now();
    let (password_hash, password_updated_at) = match password {
        Some(value) => (hash_password(&value)?, Some(stamp.clone())),
        None => (String::new(), None),
    };
    let has_credentials = !password_hash.is_empty();
    tx.execute(
    "INSERT INTO staff_users (id, username, password_hash, display_name, role, is_active, created_at, updated_at, password_updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8)",
    params![id, username, password_hash, name, role, if is_active { 1 } else { 0 }, stamp, password_updated_at],
  ).map_err(|_| "STAFF_USERNAME_TAKEN")?;
    if active_credentialed_admin_count(&tx)? == 0 {
        return Err("STAFF_LAST_ADMIN_REQUIRED".into());
    }
    let details = serde_json::json!({ "role": role, "isActive": is_active, "hasCredentials": has_credentials }).to_string();
    audit_event(
        &tx,
        Some(&actor.id),
        "staff.create",
        "staff_user",
        &id,
        Some(&details),
    )?;
    let created = lookup_staff(&tx, &id)?.ok_or("STAFF_UNAVAILABLE")?;
    tx.commit().map_err(|_| "STAFF_UNAVAILABLE")?;
    Ok(created)
}

#[tauri::command]
pub fn admin_create_staff(
    app: AppHandle,
    state: State<AuthState>,
    display_name: String,
    username: String,
    role: String,
    is_active: bool,
    password: Option<String>,
) -> Result<SafeStaff> {
    let mut db = crate::open_db(&app)?;
    admin_create_staff_core(
        &mut db,
        &state.0,
        display_name,
        username,
        role,
        is_active,
        password,
    )
}

pub fn admin_update_staff_core(
    db: &mut Connection,
    cache: &Cache,
    staff_user_id: String,
    display_name: String,
    username: String,
    role: String,
    is_active: bool,
) -> Result<SafeStaff> {
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|_| "STAFF_UNAVAILABLE")?;
    let actor = crate::require_admin_session(&tx, cache)?;
    let name = display_name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 200 {
        return Err("STAFF_NAME_REQUIRED".into());
    }
    let username = normalize_username(&username);
    if !valid_username(&username) {
        return Err("STAFF_USERNAME_INVALID".into());
    }
    let role = normalize_staff_role(&role).ok_or("STAFF_ROLE_INVALID")?;
    if !staff_exists(&tx, &staff_user_id)? {
        return Err("STAFF_NOT_FOUND".into());
    }
    if staff_username_taken(&tx, &username, Some(&staff_user_id))? {
        return Err("STAFF_USERNAME_TAKEN".into());
    }
    assert_credentialed_admin_retained(&tx, &staff_user_id, &role, is_active)?;
    tx.execute(
    "UPDATE staff_users SET username=?1, display_name=?2, role=?3, is_active=?4, updated_at=?5 WHERE id=?6",
    params![username, name, role, if is_active { 1 } else { 0 }, now(), staff_user_id],
  ).map_err(|_| "STAFF_USERNAME_TAKEN")?;
    if !is_active {
        invalidate_staff_sessions(&tx, &staff_user_id)?;
    }
    if !is_active || role == "receptionist" {
        private_notes::drop_access(&tx, &staff_user_id)?;
    }
    if active_credentialed_admin_count(&tx)? == 0 {
        return Err("STAFF_LAST_ADMIN_REQUIRED".into());
    }
    let details = serde_json::json!({ "role": role, "isActive": is_active }).to_string();
    audit_event(
        &tx,
        Some(&actor.id),
        "staff.update",
        "staff_user",
        &staff_user_id,
        Some(&details),
    )?;
    let updated = lookup_staff(&tx, &staff_user_id)?.ok_or("STAFF_UNAVAILABLE")?;
    tx.commit().map_err(|_| "STAFF_UNAVAILABLE")?;
    if staff_user_id == actor.id && !is_active {
        *cache.lock().map_err(|_| "STAFF_UNAVAILABLE")? = None;
    }
    Ok(updated)
}

#[tauri::command]
pub fn admin_update_staff(
    app: AppHandle,
    state: State<AuthState>,
    staff_user_id: String,
    display_name: String,
    username: String,
    role: String,
    is_active: bool,
) -> Result<SafeStaff> {
    let mut db = crate::open_db(&app)?;
    admin_update_staff_core(
        &mut db,
        &state.0,
        staff_user_id,
        display_name,
        username,
        role,
        is_active,
    )
}

pub fn list(db: &Connection, cache: &Cache) -> Result<Vec<SafeStaff>> {
    crate::require_admin_session(db, cache)?;
    collect(
        db,
        "SELECT id, display_name, username, role, is_active, (length(trim(COALESCE(password_hash,'')))>0), created_at, updated_at FROM staff_users ORDER BY display_name COLLATE NOCASE ASC",
        [],
        |r| {
            Ok(SafeStaff {
                id: r.get(0)?,
                display_name: r.get(1)?,
                username: r.get(2)?,
                role: r.get(3)?,
                is_active: r.get(4)?,
                has_credentials: r.get(5)?,
                created_at: r.get(6)?,
                updated_at: r.get(7)?,
            })
        },
    )
}
pub fn find(db: &Connection, cache: &Cache, staff_user_id: String) -> Result<Option<SafeStaff>> {
    crate::require_admin_session(db, cache)?;
    crate::lookup_staff(db, &staff_user_id)
}

#[tauri::command]
pub fn staff_list(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
) -> Result<Vec<SafeStaff>> {
    let db = crate::open_db(&app)?;
    list(&db, &state.0)
}

#[tauri::command]
pub fn staff_find(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    staff_user_id: String,
) -> Result<Option<SafeStaff>> {
    let db = crate::open_db(&app)?;
    find(&db, &state.0, staff_user_id)
}
