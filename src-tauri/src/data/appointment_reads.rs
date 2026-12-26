//! Joined, note-free projections for period screens and operational previews.
use super::*;
use rusqlite::params;
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppointmentRow {
    id: String,
    patient_id: String,
    practitioner_id: String,
    starts_at: String,
    ends_at: String,
    status: String,
    reason: Option<String>,
    created_at: String,
    updated_at: String,
    patient_name: String,
    patient_phone: Option<String>,
    patient_archived_at: Option<String>,
    practitioner_name: String,
    practitioner_is_active: bool,
    series_id: Option<String>,
}
const JOINED: &str = "SELECT a.id,a.patient_id,a.practitioner_id,a.starts_at,a.ends_at,a.status,a.reason,a.created_at,a.updated_at,p.full_name,p.phone,p.archived_at,r.display_name,r.is_active,a.series_id FROM appointments a JOIN patients p ON p.id=a.patient_id JOIN practitioners r ON r.id=a.practitioner_id";
fn map(r: &Row<'_>) -> rusqlite::Result<AppointmentRow> {
    Ok(AppointmentRow {
        id: r.get(0)?,
        patient_id: r.get(1)?,
        practitioner_id: r.get(2)?,
        starts_at: r.get(3)?,
        ends_at: r.get(4)?,
        status: r.get(5)?,
        reason: r.get(6)?,
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
        patient_name: r.get(9)?,
        patient_phone: r.get(10)?,
        patient_archived_at: r.get(11)?,
        practitioner_name: r.get(12)?,
        practitioner_is_active: r.get(13)?,
        series_id: r.get(14)?,
    })
}
// Leap year + up to twelve padding days + allowance for UTC offset changes.
pub const MAX_RANGE_DAYS: f64 = 380.0;
fn range_sql(filtered: bool) -> String {
    let filter = if filtered {
        " AND a.practitioner_id=?3"
    } else {
        ""
    };
    format!("{JOINED} WHERE a.starts_at>=?1 AND a.starts_at<?2{filter} ORDER BY a.starts_at,a.id")
}
fn read_range(
    db: &Connection,
    from: &str,
    to: &str,
    practitioner_id: Option<&str>,
) -> Result<Vec<AppointmentRow>> {
    match practitioner_id {
        Some(id) => collect(db, &range_sql(true), params![from, to, id], map),
        None => collect(db, &range_sql(false), params![from, to], map),
    }
}
fn validate_range(db: &Connection, from: &str, to: &str) -> Result<()> {
    if !valid_instant(from) || !valid_instant(to) || from >= to {
        return Err("DATA_INVALID".into());
    }
    let span: f64 = db
        .query_row("SELECT julianday(?2)-julianday(?1)", [from, to], |r| {
            r.get(0)
        })
        .map_err(unavailable)?;
    if span > MAX_RANGE_DAYS {
        return Err("DATA_INVALID".into());
    }
    Ok(())
}
pub fn range(
    db: &Connection,
    cache: &Cache,
    from: String,
    to: String,
    practitioner_id: Option<String>,
) -> Result<Vec<AppointmentRow>> {
    signed_in(db, cache)?;
    validate_range(db, &from, &to)?;
    if let Some(id) = &practitioner_id {
        text(id, 200, true)?;
    }
    read_range(db, &from, &to, practitioner_id.as_deref())
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    today: Vec<AppointmentRow>,
    next: Vec<AppointmentRow>,
    registered_patients: i64,
}
pub fn dashboard(
    db: &mut Connection,
    cache: &Cache,
    from: String,
    to: String,
) -> Result<Dashboard> {
    signed_in(db, cache)?;
    validate_range(db, &from, &to)?;
    let tx = db.transaction().map_err(unavailable)?;
    let today = read_range(&tx, &from, &to, None)?;
    // Preserve the existing start-of-today rule, with no future horizon.
    let next = collect(
        &tx,
        &format!(
            "{JOINED} WHERE a.starts_at>=?1 AND a.status NOT IN ('cancelled','completed') ORDER BY a.starts_at,a.id LIMIT 5"
        ),
        [&from],
        map,
    )?;
    let registered_patients = tx
        .query_row(
            "SELECT count(*) FROM patients WHERE created_at>=?1 AND created_at<?2",
            params![from, to],
            |r| r.get(0),
        )
        .map_err(unavailable)?;
    tx.commit().map_err(unavailable)?;
    Ok(Dashboard {
        today,
        next,
        registered_patients,
    })
}
pub fn notifications(
    db: &Connection,
    cache: &Cache,
    through: String,
) -> Result<Vec<AppointmentRow>> {
    signed_in(db, cache)?;
    if !valid_instant(&through) {
        return Err("DATA_INVALID".into());
    }
    // No lower bound and no cap: even very old overdue appointments remain visible.
    collect(
        db,
        &format!(
            "{JOINED} WHERE a.status IN ('scheduled','confirmed') AND a.starts_at<=?1 ORDER BY a.starts_at,a.id"
        ),
        [through],
        map,
    )
}
#[tauri::command]
pub fn appointments_range(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    from: String,
    to: String,
    practitioner_id: Option<String>,
) -> Result<Vec<AppointmentRow>> {
    range(&crate::open_db(&app)?, &state.0, from, to, practitioner_id)
}
#[tauri::command]
pub fn appointments_dashboard(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    from: String,
    to: String,
) -> Result<Dashboard> {
    dashboard(&mut crate::open_db(&app)?, &state.0, from, to)
}
#[tauri::command]
pub fn appointments_notifications(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    through: String,
) -> Result<Vec<AppointmentRow>> {
    notifications(&crate::open_db(&app)?, &state.0, through)
}

#[cfg(test)]
mod tests;
