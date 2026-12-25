use super::*;
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub clinic_name: String,
    pub phone: String,
    pub address: String,
    pub default_appointment_minutes: i64,
    pub session_expiry_days: i64,
}
pub fn get(db: &Connection, cache: &Cache) -> Result<Settings> {
    signed_in(db, cache)?;
    db.query_row("SELECT clinic_name, COALESCE(phone,''), COALESCE(address,''), default_appointment_minutes, session_expiry_days FROM clinic_settings WHERE id='default'", [], |r| Ok(Settings { clinic_name:r.get(0)?,phone:r.get(1)?,address:r.get(2)?,default_appointment_minutes:r.get(3)?,session_expiry_days:r.get(4)? })).map_err(unavailable)
}
pub fn save(db: &Connection, cache: &Cache, mut input: Settings) -> Result<Settings> {
    admin(db, cache)?;
    input.clinic_name = text(&input.clinic_name, 200, true)?;
    input.phone = text(&input.phone, 100, false)?;
    input.address = text(&input.address, 1000, false)?;
    if !(5..=480).contains(&input.default_appointment_minutes)
        || !(1..=365).contains(&input.session_expiry_days)
    {
        return Err("DATA_INVALID".into());
    }
    let count = db.execute("UPDATE clinic_settings SET clinic_name=?1, phone=NULLIF(?2,''), address=NULLIF(?3,''), default_appointment_minutes=?4, session_expiry_days=?5, updated_at=?6 WHERE id='default'", params![input.clinic_name,input.phone,input.address,input.default_appointment_minutes,input.session_expiry_days,stamp(db)?]).map_err(unavailable)?;
    if count != 1 {
        return Err("DATA_NOT_FOUND".into());
    }
    Ok(input)
}

#[tauri::command]
pub fn settings_get(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
) -> Result<Settings> {
    let db = crate::open_db(&app)?;
    get(&db, &state.0)
}

#[tauri::command]
pub fn settings_save(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    input: Settings,
) -> Result<Settings> {
    let db = crate::open_db(&app)?;
    save(&db, &state.0, input)
}
