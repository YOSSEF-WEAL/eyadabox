use super::*;
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

// This helper always runs inside the caller's appointment transaction.
pub fn sync(db: &Connection, appointment_id: &str, status: &str) -> Result<bool> {
    let stamp = stamp(db)?;
    if status == "arrived" {
        let existing: Option<(i64, Option<String>)> = db
            .query_row(
                "SELECT revision,closed_at FROM appointment_queue WHERE appointment_id=?1",
                [appointment_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(unavailable)?;
        if existing.is_some_and(|(_, closed)| closed.is_none()) {
            db.execute(
                "UPDATE appointment_queue SET revision=revision+1 WHERE appointment_id=?1",
                [appointment_id],
            )
            .map_err(unavailable)?;
        } else {
            let position: i64 = db
                .query_row(
                    "SELECT coalesce(max(position),0)+1024 FROM appointment_queue",
                    [],
                    |r| r.get(0),
                )
                .map_err(unavailable)?;
            db.execute("INSERT INTO appointment_queue(appointment_id,arrived_at,position) VALUES (?1,?2,?3) ON CONFLICT(appointment_id) DO UPDATE SET arrived_at=excluded.arrived_at,position=excluded.position,called_at=NULL,closed_at=NULL,revision=appointment_queue.revision+1",params![appointment_id,stamp,position]).map_err(unavailable)?;
        }
        Ok(true)
    } else {
        Ok(db.execute("UPDATE appointment_queue SET closed_at=?2,called_at=NULL,revision=revision+1 WHERE appointment_id=?1 AND closed_at IS NULL",params![appointment_id,stamp]).map_err(unavailable)?>0)
    }
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueRow {
    appointment_id: String,
    patient_id: String,
    patient_name: String,
    practitioner_id: String,
    practitioner_name: String,
    starts_at: String,
    status: String,
    updated_at: String,
    arrived_at: Option<String>,
    called_at: Option<String>,
    position: Option<i64>,
    revision: Option<i64>,
}
pub fn load(
    db: &Connection,
    cache: &Cache,
    from: String,
    to: String,
    practitioner_id: Option<String>,
) -> Result<Vec<QueueRow>> {
    signed_in(db, cache)?;
    if !valid_instant(&from) || !valid_instant(&to) || from >= to {
        return Err("DATA_INVALID".into());
    }
    let days: f64 = db
        .query_row(
            "SELECT julianday(?2)-julianday(?1)",
            params![from, to],
            |r| r.get(0),
        )
        .map_err(unavailable)?;
    if days > 2.0 {
        return Err("DATA_INVALID".into());
    }
    if let Some(id) = &practitioner_id {
        text(id, 200, true)?;
    }
    collect(
        db,
        "SELECT a.id,p.full_name,a.practitioner_id,r.display_name,a.starts_at,a.status,a.updated_at,q.arrived_at,q.called_at,q.position,q.revision,a.patient_id FROM appointments a JOIN patients p ON p.id=a.patient_id JOIN practitioners r ON r.id=a.practitioner_id LEFT JOIN appointment_queue q ON q.appointment_id=a.id WHERE (?3 IS NULL OR a.practitioner_id=?3) AND ((a.status='arrived' AND q.closed_at IS NULL) OR (a.starts_at>=?1 AND a.starts_at<?2 AND a.status IN ('scheduled','confirmed'))) ORDER BY CASE WHEN a.status='arrived' THEN 0 ELSE 1 END,CASE WHEN a.status='arrived' THEN q.position END,a.starts_at,a.id",
        params![from, to, practitioner_id],
        |r| {
            Ok(QueueRow {
                appointment_id: r.get(0)?,
                patient_name: r.get(1)?,
                practitioner_id: r.get(2)?,
                practitioner_name: r.get(3)?,
                starts_at: r.get(4)?,
                status: r.get(5)?,
                updated_at: r.get(6)?,
                arrived_at: r.get(7)?,
                called_at: r.get(8)?,
                position: r.get(9)?,
                revision: r.get(10)?,
                patient_id: r.get(11)?,
            })
        },
    )
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Neighbor {
    pub appointment_id: String,
    pub revision: i64,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Action {
    pub appointment_id: String,
    pub expected_status: String,
    pub expected_updated_at: String,
    pub expected_revision: Option<i64>,
    pub action: String,
    pub practitioner_id: Option<String>,
    pub neighbor: Option<Neighbor>,
}
pub fn act(db: &mut Connection, cache: &Cache, input: Action) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let actor = signed_in(&tx, cache)?;
    text(&input.appointment_id, 200, true)?;
    if !matches!(
        input.action.as_str(),
        "arrive" | "call" | "return" | "complete" | "no_show" | "up" | "down"
    ) {
        return Err("DATA_INVALID".into());
    }
    let current: Option<(String, String, String)> = tx
        .query_row(
            "SELECT status,updated_at,practitioner_id FROM appointments WHERE id=?1",
            [&input.appointment_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(unavailable)?;
    let (status, updated_at, practitioner_id) = current.ok_or("QUEUE_STALE")?;
    let q:Option<(i64,i64,Option<String>,Option<String>)>=tx.query_row("SELECT revision,position,called_at,closed_at FROM appointment_queue WHERE appointment_id=?1",[&input.appointment_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(unavailable)?;
    if status != input.expected_status
        || updated_at != input.expected_updated_at
        || q.as_ref().map(|q| q.0) != input.expected_revision
    {
        return Err("QUEUE_STALE".into());
    }
    if input
        .practitioner_id
        .as_ref()
        .is_some_and(|id| *id != practitioner_id)
    {
        return Err("QUEUE_STALE".into());
    }
    let stamp = stamp(&tx)?;
    match input.action.as_str() {
        "arrive" | "complete" | "no_show" => {
            let target = match input.action.as_str() {
                "arrive" if status == "scheduled" || status == "confirmed" => "arrived",
                "complete" if status == "arrived" => "completed",
                "no_show" if matches!(status.as_str(), "scheduled" | "confirmed" | "arrived") => {
                    "no_show"
                }
                _ => return Err("QUEUE_STALE".into()),
            };
            tx.execute(
                "UPDATE appointments SET status=?2,updated_at=?3 WHERE id=?1",
                params![input.appointment_id, target, stamp],
            )
            .map_err(unavailable)?;
            sync(&tx, &input.appointment_id, target)?;
        }
        "call" | "return" => {
            let q = q.ok_or("QUEUE_STALE")?;
            if status != "arrived"
                || q.3.is_some()
                || (input.action == "call" && q.2.is_some())
                || (input.action == "return" && q.2.is_none())
            {
                return Err("QUEUE_STALE".into());
            }
            tx.execute("UPDATE appointment_queue SET called_at=?2,revision=revision+1 WHERE appointment_id=?1",params![input.appointment_id,if input.action=="call"{Some(stamp)}else{None}]).map_err(unavailable)?;
        }
        "up" | "down" => {
            let q = q.ok_or("QUEUE_STALE")?;
            if status != "arrived" || q.2.is_some() || q.3.is_some() {
                return Err("QUEUE_STALE".into());
            }
            let (comparison, order) = if input.action == "up" {
                ("<", "DESC")
            } else {
                (">", "ASC")
            };
            let neighbor:Option<(String,i64,i64)>=tx.query_row(&format!("SELECT q.appointment_id,q.position,q.revision FROM appointment_queue q JOIN appointments a ON a.id=q.appointment_id WHERE a.status='arrived' AND q.closed_at IS NULL AND q.called_at IS NULL AND (?1 IS NULL OR a.practitioner_id=?1) AND (q.position {comparison} ?2 OR (q.position=?2 AND q.appointment_id {comparison} ?3)) ORDER BY q.position {order},q.appointment_id {order} LIMIT 1"),params![input.practitioner_id,q.1,input.appointment_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(unavailable)?;
            let neighbor = neighbor.ok_or("QUEUE_STALE")?;
            if !input
                .neighbor
                .as_ref()
                .is_some_and(|n| n.appointment_id == neighbor.0 && n.revision == neighbor.2)
            {
                return Err("QUEUE_STALE".into());
            }
            tx.execute("UPDATE appointment_queue SET position=?2,revision=revision+1 WHERE appointment_id=?1",params![input.appointment_id,neighbor.1]).map_err(unavailable)?;
            tx.execute("UPDATE appointment_queue SET position=?2,revision=revision+1 WHERE appointment_id=?1",params![neighbor.0,q.1]).map_err(unavailable)?;
        }
        _ => unreachable!(),
    }
    crate::audit_event(
        &tx,
        Some(&actor.id),
        &format!("queue.{}", input.action),
        "appointment",
        &input.appointment_id,
        Some(&serde_json::json!({"appointmentCount":if matches!(input.action.as_str(),"up"|"down"){2}else{1}}).to_string()),
    )?;
    tx.commit().map_err(unavailable)
}
#[tauri::command]
pub fn queue_load(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    from: String,
    to: String,
    practitioner_id: Option<String>,
) -> Result<Vec<QueueRow>> {
    load(&crate::open_db(&app)?, &state.0, from, to, practitioner_id)
}
#[tauri::command]
pub fn queue_act(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    input: Action,
) -> Result<()> {
    act(&mut crate::open_db(&app)?, &state.0, input)
}
#[cfg(test)]
mod tests;
