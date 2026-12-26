use super::appointments::AppointmentInput;
use super::*;
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Visit {
    pub starts_at: String,
    pub ends_at: String,
    #[serde(default)]
    pub time_off_acknowledgement: Option<super::time_off::BookingAcknowledgement>,
    #[serde(default)]
    pub acknowledge_outside_working_hours: bool,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    index: usize,
    starts_at: String,
    ends_at: String,
    conflict: bool,
    outside_working_hours: bool,
    clock_change: bool,
    time_off: Vec<super::time_off::TimeOff>,
    error: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct Failure {
    index: usize,
    code: String,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    series_id: Option<String>,
    appointment_ids: Vec<String>,
    failures: Vec<Failure>,
}
fn hours(db: &Connection, practitioner_id: &str, start: &str, end: &str) -> Result<(bool, bool)> {
    let inside:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM working_hours WHERE practitioner_id=?1 AND is_enabled=1 AND weekday=CAST(strftime('%w',?2,'localtime') AS INTEGER) AND date(?2,'localtime')=date(?3,'localtime') AND strftime('%H:%M:%f',?2,'localtime')>=starts_at||':00.000' AND strftime('%H:%M:%f',?3,'localtime')<=ends_at||':00.000')",params![practitioner_id,start,end],|r|r.get(0)).map_err(unavailable)?;
    let clock:bool=db.query_row("SELECT abs((julianday(?2,'localtime')-julianday(?1,'localtime'))-(julianday(?2)-julianday(?1)))>0.0000001",[start,end],|r|r.get(0)).map_err(unavailable)?;
    Ok((!inside, clock))
}
fn reviews(db: &Connection, base: &AppointmentInput, visits: &[Visit]) -> Result<Vec<Review>> {
    if !(2..=52).contains(&visits.len()) {
        return Err("DATA_INVALID".into());
    }
    if !valid_instant(&base.starts_at)
        || !valid_instant(&base.ends_at)
        || base.starts_at >= base.ends_at
    {
        return Err("DATA_INVALID".into());
    }
    optional(base.reason.as_deref(), 1000)?;
    optional(base.notes.as_deref(), 10000)?;
    let duration: i64 = db
        .query_row(
            "SELECT CAST(round((julianday(?2)-julianday(?1))*86400000) AS INTEGER)",
            [&base.starts_at, &base.ends_at],
            |r| r.get(0),
        )
        .map_err(unavailable)?;
    text(&base.patient_id, 200, true)?;
    text(&base.practitioner_id, 200, true)?;
    if !matches!(
        base.status.as_str(),
        "scheduled" | "confirmed" | "arrived" | "completed" | "no_show" | "cancelled"
    ) {
        return Err("DATA_INVALID".into());
    }
    let eligible:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM patients WHERE id=?1 AND archived_at IS NULL) AND EXISTS(SELECT 1 FROM practitioners WHERE id=?2 AND is_active=1)",params![base.patient_id,base.practitioner_id],|r|r.get(0)).map_err(unavailable)?;
    let mut result = vec![];
    for (index, visit) in visits.iter().enumerate() {
        let valid = valid_instant(&visit.starts_at)
            && valid_instant(&visit.ends_at)
            && visit.starts_at < visit.ends_at;
        if !valid || !eligible {
            result.push(Review {
                index,
                starts_at: visit.starts_at.clone(),
                ends_at: visit.ends_at.clone(),
                conflict: false,
                outside_working_hours: false,
                clock_change: false,
                time_off: vec![],
                error: Some(
                    if !valid {
                        "DATA_INVALID"
                    } else {
                        "PATIENT_OR_PRACTITIONER_UNAVAILABLE"
                    }
                    .into(),
                ),
            });
            continue;
        }
        let visit_duration: i64 = db
            .query_row(
                "SELECT CAST(round((julianday(?2)-julianday(?1))*86400000) AS INTEGER)",
                [&visit.starts_at, &visit.ends_at],
                |r| r.get(0),
            )
            .map_err(unavailable)?;
        if visit_duration != duration {
            result.push(Review {
                index,
                starts_at: visit.starts_at.clone(),
                ends_at: visit.ends_at.clone(),
                conflict: false,
                outside_working_hours: false,
                clock_change: false,
                time_off: vec![],
                error: Some("SERIES_DURATION_MISMATCH".into()),
            });
            continue;
        }
        let cancelled = base.status == "cancelled";
        let existing: bool = if cancelled {
            false
        } else {
            db.query_row("SELECT EXISTS(SELECT 1 FROM appointments WHERE practitioner_id=?1 AND status<>'cancelled' AND starts_at<?3 AND ?2<ends_at)",params![base.practitioner_id,visit.starts_at,visit.ends_at],|r|r.get(0)).map_err(unavailable)?
        };
        let within_batch = !cancelled
            && visits.iter().enumerate().any(|(j, other)| {
                j != index
                    && valid_instant(&other.starts_at)
                    && valid_instant(&other.ends_at)
                    && other.starts_at < other.ends_at
                    && other.starts_at < visit.ends_at
                    && visit.starts_at < other.ends_at
            });
        let (outside, clock) = if cancelled {
            (false, false)
        } else {
            hours(db, &base.practitioner_id, &visit.starts_at, &visit.ends_at)?
        };
        let time_off = if cancelled {
            vec![]
        } else {
            super::time_off::matching(db, &base.practitioner_id, &visit.starts_at, &visit.ends_at)?
        };
        result.push(Review {
            index,
            starts_at: visit.starts_at.clone(),
            ends_at: visit.ends_at.clone(),
            conflict: existing || within_batch,
            outside_working_hours: outside,
            clock_change: clock,
            time_off,
            error: None,
        });
    }
    Ok(result)
}
pub fn preview(
    db: &mut Connection,
    cache: &Cache,
    base: AppointmentInput,
    visits: Vec<Visit>,
) -> Result<Vec<Review>> {
    signed_in(db, cache)?;
    let tx = db.transaction().map_err(unavailable)?;
    let result = reviews(&tx, &base, &visits)?;
    tx.commit().map_err(unavailable)?;
    Ok(result)
}
pub fn save(
    db: &mut Connection,
    cache: &Cache,
    base: AppointmentInput,
    visits: Vec<Visit>,
) -> Result<Saved> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let actor = signed_in(&tx, cache)?;
    let review = reviews(&tx, &base, &visits)?;
    let mut failures = vec![];
    for row in &review {
        let code = if let Some(error) = &row.error {
            Some(error.clone())
        } else if row.conflict {
            Some("APPOINTMENT_CONFLICT".into())
        } else if (row.outside_working_hours || row.clock_change)
            && !visits[row.index].acknowledge_outside_working_hours
        {
            Some("APPOINTMENT_OUTSIDE_WORKING_HOURS".into())
        } else if !row.time_off.is_empty() {
            super::time_off::require_booking_acknowledgement(
                &tx,
                &base.practitioner_id,
                &row.starts_at,
                &row.ends_at,
                visits[row.index].time_off_acknowledgement.as_ref(),
            )
            .err()
        } else {
            None
        };
        if let Some(code) = code {
            failures.push(Failure {
                index: row.index,
                code,
            });
        }
    }
    if !failures.is_empty() {
        return Ok(Saved {
            series_id: None,
            appointment_ids: vec![],
            failures,
        });
    }
    let series_id = id(&tx)?;
    let stamp = stamp(&tx)?;
    tx.execute("INSERT INTO appointment_series(id,patient_id,practitioner_id,created_by,created_at) VALUES (?1,?2,?3,?4,?5)",params![series_id,base.patient_id,base.practitioner_id,actor.id,stamp]).map_err(unavailable)?;
    let mut appointment_ids = vec![];
    for (index, visit) in visits.into_iter().enumerate() {
        let mut input = base.clone();
        input.starts_at = visit.starts_at;
        input.ends_at = visit.ends_at;
        input.time_off_acknowledgement = visit.time_off_acknowledgement;
        match super::appointments::save_in_transaction(&tx, cache, None, input, Some(&series_id)) {
            Ok(record) => appointment_ids.push(record.id),
            Err(code) => {
                return Ok(Saved {
                    series_id: None,
                    appointment_ids: vec![],
                    failures: vec![Failure { index, code }],
                })
            }
        }
    }
    crate::audit_event(&tx,Some(&actor.id),"series.create","appointment_series",&series_id,Some(&serde_json::json!({"patientId":base.patient_id,"appointmentCount":appointment_ids.len()}).to_string()))?;
    tx.commit().map_err(unavailable)?;
    Ok(Saved {
        series_id: Some(series_id),
        appointment_ids,
        failures: vec![],
    })
}
pub fn cancel(
    db: &mut Connection,
    cache: &Cache,
    appointment_id: String,
    expected_updated_at: String,
    expected_status: String,
    scope: String,
) -> Result<i64> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let actor = signed_in(&tx, cache)?;
    text(&appointment_id, 200, true)?;
    if !matches!(scope.as_str(), "this" | "later") {
        return Err("DATA_INVALID".into());
    }
    let record: Option<(Option<String>, String, String, String)> = tx
        .query_row(
            "SELECT series_id,starts_at,updated_at,status FROM appointments WHERE id=?1",
            [&appointment_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(unavailable)?;
    let (series_id, start, updated, status) = record.ok_or("DATA_NOT_FOUND")?;
    let series_id = series_id.ok_or("DATA_INVALID")?;
    if updated != expected_updated_at || status != expected_status {
        return Err("SERIES_STALE".into());
    }
    let ids:Vec<String>=collect(&tx,"SELECT id FROM appointments WHERE status IN ('scheduled','confirmed') AND ((?1='this' AND id=?2) OR (?1='later' AND series_id=?3 AND starts_at>=?4)) ORDER BY starts_at,id",params![scope,appointment_id,series_id,start],|r|r.get(0))?;
    let stamp = stamp(&tx)?;
    for id in &ids {
        tx.execute(
            "UPDATE appointments SET status='cancelled',updated_at=?2 WHERE id=?1",
            params![id, stamp],
        )
        .map_err(unavailable)?;
        super::queue::sync(&tx, id, "cancelled")?;
    }
    crate::audit_event(
        &tx,
        Some(&actor.id),
        "series.cancel",
        "appointment_series",
        &series_id,
        Some(&serde_json::json!({"appointmentCount":ids.len()}).to_string()),
    )?;
    tx.commit().map_err(unavailable)?;
    Ok(ids.len() as i64)
}
#[tauri::command]
pub fn series_preview(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    base: AppointmentInput,
    visits: Vec<Visit>,
) -> Result<Vec<Review>> {
    preview(&mut crate::open_db(&app)?, &state.0, base, visits)
}
#[tauri::command]
pub fn series_save(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    base: AppointmentInput,
    visits: Vec<Visit>,
) -> Result<Saved> {
    save(&mut crate::open_db(&app)?, &state.0, base, visits)
}
#[tauri::command]
pub fn series_cancel(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    appointment_id: String,
    expected_updated_at: String,
    expected_status: String,
    scope: String,
) -> Result<i64> {
    cancel(
        &mut crate::open_db(&app)?,
        &state.0,
        appointment_id,
        expected_updated_at,
        expected_status,
        scope,
    )
}
#[cfg(test)]
mod tests;
