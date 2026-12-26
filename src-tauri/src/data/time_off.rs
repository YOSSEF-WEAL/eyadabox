use super::*;
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeOff {
    pub id: String,
    pub practitioner_id: String,
    practitioner_name: String,
    pub first_date: String,
    pub last_date: String,
    reason: Option<String>,
    pub revision: i64,
}
const COLUMNS: &str =
    "t.id,t.practitioner_id,p.display_name,t.first_date,t.last_date,t.reason,t.revision";
fn map(r: &Row<'_>) -> rusqlite::Result<TimeOff> {
    Ok(TimeOff {
        id: r.get(0)?,
        practitioner_id: r.get(1)?,
        practitioner_name: r.get(2)?,
        first_date: r.get(3)?,
        last_date: r.get(4)?,
        reason: r.get(5)?,
        revision: r.get(6)?,
    })
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeriodInput {
    pub practitioner_id: String,
    pub first_date: String,
    pub last_date: String,
    pub reason: Option<String>,
}
fn validate(input: &PeriodInput) -> Result<()> {
    text(&input.practitioner_id, 200, true)?;
    if !valid_date(&input.first_date)
        || !valid_date(&input.last_date)
        || input.first_date > input.last_date
        || input.last_date == "9999-12-31"
    {
        return Err("DATA_INVALID".into());
    }
    optional(input.reason.as_deref(), 1000)?;
    Ok(())
}
pub fn list(
    db: &Connection,
    cache: &Cache,
    practitioner_id: Option<String>,
    from: Option<String>,
    through: Option<String>,
) -> Result<Vec<TimeOff>> {
    signed_in(db, cache)?;
    if let Some(id) = &practitioner_id {
        text(id, 200, true)?;
    }
    if let (Some(from), Some(to)) = (&from, &through) {
        if !valid_date(from) || !valid_date(to) || from > to {
            return Err("DATA_INVALID".into());
        }
    } else if from.is_some() || through.is_some() {
        return Err("DATA_INVALID".into());
    }
    collect(
        db,
        &format!(
            "SELECT {COLUMNS} FROM practitioner_time_off t JOIN practitioners p ON p.id=t.practitioner_id WHERE (?1 IS NULL OR t.practitioner_id=?1) AND (?2 IS NULL OR (t.last_date>=?2 AND t.first_date<=?3)) ORDER BY t.first_date,t.id"
        ),
        params![practitioner_id, from, through],
        map,
    )
}
pub type ReviewedAppointment = AffectedAppointment;
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AffectedAppointment {
    id: String,
    patient_name: String,
    starts_at: String,
    ends_at: String,
    status: String,
    updated_at: String,
}
fn affected(db: &Connection, input: &PeriodInput) -> Result<Vec<AffectedAppointment>> {
    // The clinic uses this computer's timezone. End is exclusive, including midnight.
    collect(
        db,
        "SELECT a.id,p.full_name,a.starts_at,a.ends_at,a.status,a.updated_at FROM appointments a JOIN patients p ON p.id=a.patient_id WHERE a.practitioner_id=?1 AND a.status IN ('scheduled','confirmed','arrived') AND date(a.starts_at,'localtime')<=?3 AND date(a.ends_at,'-0.001 seconds','localtime')>=?2 ORDER BY a.id",
        params![input.practitioner_id, input.first_date, input.last_date],
        |r| {
            Ok(AffectedAppointment {
                id: r.get(0)?,
                patient_name: r.get(1)?,
                starts_at: r.get(2)?,
                ends_at: r.get(3)?,
                status: r.get(4)?,
                updated_at: r.get(5)?,
            })
        },
    )
}
pub fn preview(
    db: &Connection,
    cache: &Cache,
    input: PeriodInput,
) -> Result<Vec<AffectedAppointment>> {
    admin(db, cache)?;
    validate(&input)?;
    affected(db, &input)
}
pub fn save(
    db: &mut Connection,
    cache: &Cache,
    id_value: Option<String>,
    expected_revision: Option<i64>,
    mut input: PeriodInput,
    reviewed: Vec<ReviewedAppointment>,
) -> Result<TimeOff> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let actor = admin(&tx, cache)?;
    validate(&input)?;
    input.reason = optional(input.reason.as_deref(), 1000)?;
    if !tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM practitioners WHERE id=?1)",
            [&input.practitioner_id],
            |r| r.get::<_, bool>(0),
        )
        .map_err(unavailable)?
    {
        return Err("DATA_NOT_FOUND".into());
    }
    if let Some(id) = &id_value {
        text(id, 200, true)?;
        let current: Option<i64> = tx
            .query_row(
                "SELECT revision FROM practitioner_time_off WHERE id=?1",
                [id],
                |r| r.get(0),
            )
            .optional()
            .map_err(unavailable)?;
        if current.is_none() {
            return Err("DATA_NOT_FOUND".into());
        }
        if current != expected_revision {
            return Err("TIME_OFF_STALE".into());
        }
    } else if expected_revision.is_some() {
        return Err("DATA_INVALID".into());
    }
    let overlap=tx.query_row("SELECT EXISTS(SELECT 1 FROM practitioner_time_off WHERE practitioner_id=?1 AND first_date<=?3 AND last_date>=?2 AND (?4 IS NULL OR id<>?4))",params![input.practitioner_id,input.first_date,input.last_date,id_value],|r|r.get::<_,bool>(0)).map_err(unavailable)?;
    if overlap {
        return Err("TIME_OFF_OVERLAP".into());
    }
    let appointments = affected(&tx, &input)?;
    if appointments != reviewed {
        return Err("TIME_OFF_PREVIEW_STALE".into());
    }
    let stamp = stamp(&tx)?;
    let record_id = id_value.clone().unwrap_or(id(&tx)?);
    if id_value.is_some() {
        tx.execute("UPDATE practitioner_time_off SET practitioner_id=?1,first_date=?2,last_date=?3,reason=?4,revision=revision+1,updated_at=?5 WHERE id=?6",params![input.practitioner_id,input.first_date,input.last_date,input.reason,stamp,record_id]).map_err(unavailable)?;
    } else {
        tx.execute("INSERT INTO practitioner_time_off (id,practitioner_id,first_date,last_date,reason,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?6)",params![record_id,input.practitioner_id,input.first_date,input.last_date,input.reason,stamp]).map_err(unavailable)?;
    }
    crate::audit_event(&tx,Some(&actor.id),if id_value.is_some(){"time_off.update"}else{"time_off.create"},"practitioner_time_off",&record_id,Some(&serde_json::json!({"practitionerId":input.practitioner_id,"reviewedAppointmentCount":appointments.len()}).to_string()))?;
    let result=tx.query_row(&format!("SELECT {COLUMNS} FROM practitioner_time_off t JOIN practitioners p ON p.id=t.practitioner_id WHERE t.id=?1"),[record_id],map).map_err(unavailable)?;
    tx.commit().map_err(unavailable)?;
    Ok(result)
}
pub fn delete(db: &mut Connection, cache: &Cache, id: String, revision: i64) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let actor = admin(&tx, cache)?;
    text(&id, 200, true)?;
    if tx
        .execute(
            "DELETE FROM practitioner_time_off WHERE id=?1 AND revision=?2",
            params![id, revision],
        )
        .map_err(unavailable)?
        != 1
    {
        return Err("TIME_OFF_STALE".into());
    }
    crate::audit_event(
        &tx,
        Some(&actor.id),
        "time_off.delete",
        "practitioner_time_off",
        &id,
        Some("{\"count\":1}"),
    )?;
    tx.commit().map_err(unavailable)
}
pub fn matching(
    db: &Connection,
    practitioner_id: &str,
    starts_at: &str,
    ends_at: &str,
) -> Result<Vec<TimeOff>> {
    text(practitioner_id, 200, true)?;
    if !valid_instant(starts_at) || !valid_instant(ends_at) || starts_at >= ends_at {
        return Err("DATA_INVALID".into());
    }
    collect(
        db,
        &format!(
            "SELECT {COLUMNS} FROM practitioner_time_off t JOIN practitioners p ON p.id=t.practitioner_id WHERE t.practitioner_id=?1 AND t.first_date<=date(?3,'-0.001 seconds','localtime') AND t.last_date>=date(?2,'localtime') ORDER BY t.id"
        ),
        params![practitioner_id, starts_at, ends_at],
        map,
    )
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookingAcknowledgement {
    pub practitioner_id: String,
    pub starts_at: String,
    pub ends_at: String,
    pub periods: Vec<PeriodRevision>,
}
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PeriodRevision {
    pub id: String,
    pub revision: i64,
}
pub fn require_booking_acknowledgement(
    db: &Connection,
    practitioner_id: &str,
    starts_at: &str,
    ends_at: &str,
    ack: Option<&BookingAcknowledgement>,
) -> Result<()> {
    let periods: Vec<_> = matching(db, practitioner_id, starts_at, ends_at)?
        .into_iter()
        .map(|p| PeriodRevision {
            id: p.id,
            revision: p.revision,
        })
        .collect();
    if periods.is_empty() {
        return Ok(());
    }
    if !ack.is_some_and(|a| {
        a.practitioner_id == practitioner_id
            && a.starts_at == starts_at
            && a.ends_at == ends_at
            && a.periods == periods
    }) {
        return Err("APPOINTMENT_TIME_OFF".into());
    }
    Ok(())
}
pub fn check_appointment(
    db: &Connection,
    cache: &Cache,
    practitioner_id: String,
    starts_at: String,
    ends_at: String,
) -> Result<Vec<TimeOff>> {
    signed_in(db, cache)?;
    matching(db, &practitioner_id, &starts_at, &ends_at)
}
#[tauri::command]
pub fn time_off_list(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    practitioner_id: Option<String>,
    from: Option<String>,
    through: Option<String>,
) -> Result<Vec<TimeOff>> {
    list(
        &crate::open_db(&app)?,
        &state.0,
        practitioner_id,
        from,
        through,
    )
}
#[tauri::command]
pub fn time_off_preview(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    input: PeriodInput,
) -> Result<Vec<AffectedAppointment>> {
    preview(&crate::open_db(&app)?, &state.0, input)
}
#[tauri::command]
pub fn time_off_save(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    id: Option<String>,
    expected_revision: Option<i64>,
    input: PeriodInput,
    reviewed: Vec<ReviewedAppointment>,
) -> Result<TimeOff> {
    save(
        &mut crate::open_db(&app)?,
        &state.0,
        id,
        expected_revision,
        input,
        reviewed,
    )
}
#[tauri::command]
pub fn time_off_delete(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    id: String,
    revision: i64,
) -> Result<()> {
    delete(&mut crate::open_db(&app)?, &state.0, id, revision)
}
#[tauri::command]
pub fn time_off_check_appointment(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    practitioner_id: String,
    starts_at: String,
    ends_at: String,
) -> Result<Vec<TimeOff>> {
    check_appointment(
        &crate::open_db(&app)?,
        &state.0,
        practitioner_id,
        starts_at,
        ends_at,
    )
}

#[cfg(test)]
mod tests;
