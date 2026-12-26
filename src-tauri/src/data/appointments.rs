use super::*;
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Appointment {
    pub(super) id: String,
    patient_id: String,
    practitioner_id: String,
    starts_at: String,
    ends_at: String,
    status: String,
    reason: Option<String>,
    notes: Option<String>,
    created_at: String,
    updated_at: String,
    series_id: Option<String>,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppointmentInput {
    pub patient_id: String,
    pub practitioner_id: String,
    pub starts_at: String,
    pub ends_at: String,
    pub status: String,
    pub reason: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub time_off_acknowledgement: Option<super::time_off::BookingAcknowledgement>,
}
fn map(r: &Row<'_>) -> rusqlite::Result<Appointment> {
    Ok(Appointment {
        id: r.get(0)?,
        patient_id: r.get(1)?,
        practitioner_id: r.get(2)?,
        starts_at: r.get(3)?,
        ends_at: r.get(4)?,
        status: r.get(5)?,
        reason: r.get(6)?,
        notes: r.get(7)?,
        created_at: r.get(8)?,
        updated_at: r.get(9)?,
        series_id: r.get(10)?,
    })
}
const COLUMNS: &str = "a.id, a.patient_id, a.practitioner_id, a.starts_at, a.ends_at, a.status, a.reason, a.notes, a.created_at, a.updated_at,a.series_id";
pub fn find(db: &Connection, cache: &Cache, id: String) -> Result<Option<Appointment>> {
    signed_in(db, cache)?;
    text(&id, 200, true)?;
    db.query_row(
        &format!("SELECT {COLUMNS} FROM appointments a WHERE a.id=?1"),
        [id],
        map,
    )
    .optional()
    .map_err(unavailable)
}
pub fn search(db: &Connection, cache: &Cache, query: String) -> Result<Vec<Appointment>> {
    signed_in(db, cache)?;
    collect(
        db,
        &format!(
            "SELECT {COLUMNS} FROM appointments a LEFT JOIN patients p ON p.id=a.patient_id WHERE a.reason LIKE ?1 COLLATE NOCASE OR p.full_name LIKE ?1 COLLATE NOCASE OR p.phone LIKE ?1 COLLATE NOCASE ORDER BY a.starts_at DESC LIMIT 20"
        ),
        [format!("%{}%", text(&query, 500, false)?)],
        map,
    )
}
pub fn by_patient(db: &Connection, cache: &Cache, patient_id: String) -> Result<Vec<Appointment>> {
    signed_in(db, cache)?;
    collect(
        db,
        &format!(
            "SELECT {COLUMNS} FROM appointments a WHERE a.patient_id=?1 ORDER BY a.starts_at DESC"
        ),
        [patient_id],
        map,
    )
}
pub fn save(
    db: &mut Connection,
    cache: &Cache,
    appointment_id: Option<String>,
    input: AppointmentInput,
) -> Result<Appointment> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let result = save_in_transaction(&tx, cache, appointment_id, input, None)?;
    tx.commit().map_err(unavailable)?;
    Ok(result)
}
pub(super) fn save_in_transaction(
    tx: &Connection,
    cache: &Cache,
    appointment_id: Option<String>,
    mut input: AppointmentInput,
    series_id: Option<&str>,
) -> Result<Appointment> {
    let actor = signed_in(&tx, cache)?;
    text(&input.patient_id, 200, true)?;
    text(&input.practitioner_id, 200, true)?;
    if !valid_instant(&input.starts_at)
        || !valid_instant(&input.ends_at)
        || input.ends_at <= input.starts_at
        || !matches!(
            input.status.as_str(),
            "scheduled" | "confirmed" | "arrived" | "completed" | "no_show" | "cancelled"
        )
    {
        return Err("DATA_INVALID".into());
    }
    input.reason = optional(input.reason.as_deref(), 1000)?;
    input.notes = optional(input.notes.as_deref(), 10000)?;
    let patient: Option<Option<String>> = tx
        .query_row(
            "SELECT archived_at FROM patients WHERE id=?1",
            [&input.patient_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(unavailable)?;
    // Existing archived-patient histories remain editable, as in the current service.
    if patient.is_none() || (appointment_id.is_none() && patient.flatten().is_some()) {
        return Err("PATIENT_ARCHIVED".into());
    }
    let practitioner: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM practitioners WHERE id=?1 AND is_active=1)",
            [&input.practitioner_id],
            |r| r.get(0),
        )
        .map_err(unavailable)?;
    if !practitioner {
        return Err("DATA_NOT_FOUND".into());
    }
    if input.status=="cancelled"&&appointment_id.is_some()&&tx.query_row("SELECT EXISTS(SELECT 1 FROM appointments WHERE id=?1 AND series_id IS NOT NULL AND status IN ('completed','arrived','no_show'))",[&appointment_id],|r|r.get::<_,bool>(0)).map_err(unavailable)? {return Err("SERIES_PROTECTED_VISIT".into());}
    if input.status != "cancelled" {
        let needs_confirmation = if let Some(id) = &appointment_id {
            let old: Option<(String, String, String, String)> = tx
                .query_row(
                    "SELECT practitioner_id,starts_at,ends_at,status FROM appointments WHERE id=?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()
                .map_err(unavailable)?;
            let old = old.ok_or("DATA_NOT_FOUND")?;
            old.0 != input.practitioner_id
                || old.1 != input.starts_at
                || old.2 != input.ends_at
                || old.3 == "cancelled"
        } else {
            true
        };
        if needs_confirmation {
            super::time_off::require_booking_acknowledgement(
                &tx,
                &input.practitioner_id,
                &input.starts_at,
                &input.ends_at,
                input.time_off_acknowledgement.as_ref(),
            )?;
        }
        let overlap: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM appointments WHERE practitioner_id=?1 AND status<>'cancelled' AND starts_at<?2 AND ?3<ends_at AND (?4 IS NULL OR id<>?4))", params![input.practitioner_id,input.ends_at,input.starts_at,appointment_id], |r| r.get(0)).map_err(unavailable)?;
        if overlap {
            return Err("APPOINTMENT_CONFLICT".into());
        }
    }
    let stamp = stamp(&tx)?;
    let appointment_id = match appointment_id {
        Some(id) => {
            let count = tx.execute("UPDATE appointments SET patient_id=?1, practitioner_id=?2, starts_at=?3, ends_at=?4, status=?5, reason=?6, notes=?7, updated_at=?8 WHERE id=?9", params![input.patient_id,input.practitioner_id,input.starts_at,input.ends_at,input.status,input.reason,input.notes,stamp,id]).map_err(unavailable)?;
            if count != 1 {
                return Err("DATA_NOT_FOUND".into());
            }
            id
        }
        None => {
            let id = id(&tx)?;
            tx.execute("INSERT INTO appointments (id, patient_id, practitioner_id, starts_at, ends_at, status, reason, notes, created_at, updated_at,series_id) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?9,?10)", params![id,input.patient_id,input.practitioner_id,input.starts_at,input.ends_at,input.status,input.reason,input.notes,stamp,series_id]).map_err(unavailable)?;
            id
        }
    };
    if super::queue::sync(&tx, &appointment_id, &input.status)? {
        crate::audit_event(
            &tx,
            Some(&actor.id),
            "queue.sync",
            "appointment",
            &appointment_id,
            Some("{\"count\":1}"),
        )?;
    }
    let result = tx
        .query_row(
            &format!("SELECT {COLUMNS} FROM appointments a WHERE a.id=?1"),
            [appointment_id],
            map,
        )
        .map_err(unavailable)?;
    Ok(result)
}

#[tauri::command]
pub fn appointments_find(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    id: String,
) -> Result<Option<Appointment>> {
    let db = crate::open_db(&app)?;
    find(&db, &state.0, id)
}

#[tauri::command]
pub fn appointments_search(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    query: String,
) -> Result<Vec<Appointment>> {
    let db = crate::open_db(&app)?;
    search(&db, &state.0, query)
}

#[tauri::command]
pub fn appointments_by_patient(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    patient_id: String,
) -> Result<Vec<Appointment>> {
    let db = crate::open_db(&app)?;
    by_patient(&db, &state.0, patient_id)
}

#[tauri::command]
pub fn appointments_save(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    appointment_id: Option<String>,
    input: AppointmentInput,
) -> Result<Appointment> {
    let mut db = crate::open_db(&app)?;
    save(&mut db, &state.0, appointment_id, input)
}
