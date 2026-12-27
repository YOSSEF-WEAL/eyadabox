//! Unencrypted visit records and prescriptions. See docs/tasks/17-visits-and-prescriptions.md.
use super::*;
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};

const PAGE: i64 = 10;
fn clinician(db: &Connection, cache: &Cache) -> Result<SafeUser> {
    let user = signed_in(db, cache)?;
    if !matches!(user.role.as_str(), "admin" | "doctor") {
        return Err("DATA_FORBIDDEN".into());
    }
    Ok(user)
}
fn found(db: &Connection, sql: &str, values: impl rusqlite::Params) -> Result<bool> {
    db.query_row(sql, values, |r| r.get(0)).map_err(unavailable)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Medicine {
    pub medicine: String,
    pub dose: String,
    pub frequency: String,
    pub duration: String,
    pub instructions: String,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisitInput {
    pub patient_id: String,
    pub appointment_id: Option<String>,
    pub practitioner_id: Option<String>,
    pub complaint: String,
    pub diagnosis: String,
    pub advice: String,
    pub notes: String,
    pub follow_up_on: Option<String>,
    pub medicines: Vec<Medicine>,
}
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Visit {
    pub id: String,
    pub patient_id: String,
    pub appointment_id: Option<String>,
    pub practitioner_id: Option<String>,
    pub practitioner_name: String,
    pub practitioner_specialty: Option<String>,
    pub complaint: String,
    pub diagnosis: String,
    pub advice: String,
    pub notes: String,
    pub follow_up_on: Option<String>,
    pub author_name: Option<String>,
    pub visited_at: String,
    pub updated_at: String,
    pub revision: i64,
    pub editable: bool,
    pub medicines: Vec<Medicine>,
}
fn load(db: &Connection, actor: &SafeUser, visit_id: &str) -> Result<Visit> {
    let mut visit = db.query_row("SELECT v.id,v.patient_id,v.appointment_id,v.practitioner_id,v.practitioner_name,d.specialty,v.complaint,v.diagnosis,v.advice,v.notes,v.follow_up_on,u.display_name,v.visited_at,v.updated_at,v.revision,v.author_staff_user_id FROM visits v LEFT JOIN practitioners d ON d.id=v.practitioner_id LEFT JOIN staff_users u ON u.id=v.author_staff_user_id WHERE v.id=?1",[visit_id],|r|Ok(Visit{
        id:r.get(0)?,patient_id:r.get(1)?,appointment_id:r.get(2)?,practitioner_id:r.get(3)?,practitioner_name:r.get(4)?,practitioner_specialty:r.get(5)?,complaint:r.get(6)?,diagnosis:r.get(7)?,advice:r.get(8)?,notes:r.get(9)?,follow_up_on:r.get(10)?,author_name:r.get(11)?,visited_at:r.get(12)?,updated_at:r.get(13)?,revision:r.get(14)?,
        editable:actor.role=="admin"||r.get::<_,Option<String>>(15)?.as_deref()==Some(&actor.id),medicines:vec![],
    })).optional().map_err(unavailable)?.ok_or("DATA_NOT_FOUND")?;
    visit.medicines = collect(db,"SELECT medicine,dose,frequency,duration,instructions FROM prescription_items WHERE visit_id=?1 ORDER BY position",[visit_id],|r|Ok(Medicine{medicine:r.get(0)?,dose:r.get(1)?,frequency:r.get(2)?,duration:r.get(3)?,instructions:r.get(4)?}))?;
    Ok(visit)
}
/// Only the author or an administrator may change a visit, and only its current revision.
fn changeable(db: &Connection, actor: &SafeUser, visit_id: &str, expected: i64) -> Result<Visit> {
    let visit = load(db, actor, visit_id)?;
    if !visit.editable {
        return Err("DATA_FORBIDDEN".into());
    }
    if visit.revision != expected {
        return Err("VISIT_STALE".into());
    }
    Ok(visit)
}
fn audit(db: &Connection, actor: &SafeUser, action: &str, visit: &Visit) -> Result<()> {
    crate::audit_event(
        db,
        Some(&actor.id),
        action,
        "visit",
        &visit.id,
        Some(
            &serde_json::json!({"patientId":visit.patient_id,"medicineCount":visit.medicines.len()})
                .to_string(),
        ),
    )
}
pub fn save(
    db: &mut Connection,
    cache: &Cache,
    visit_id: Option<String>,
    expected: Option<i64>,
    input: VisitInput,
) -> Result<Visit> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let actor = clinician(&tx, cache)?;
    let old = match (&visit_id, expected) {
        (Some(visit), Some(revision)) => Some(changeable(&tx, &actor, visit, revision)?),
        (None, None) => None,
        _ => return Err("DATA_INVALID".into()),
    };
    if old
        .as_ref()
        .is_some_and(|v| v.patient_id != input.patient_id)
    {
        return Err("DATA_INVALID".into());
    }
    if !found(
        &tx,
        "SELECT EXISTS(SELECT 1 FROM patients WHERE id=?1)",
        [&input.patient_id],
    )? {
        return Err("DATA_NOT_FOUND".into());
    }
    let complaint = text(&input.complaint, 4000, false)?;
    let diagnosis = text(&input.diagnosis, 4000, false)?;
    let advice = text(&input.advice, 4000, false)?;
    let notes = text(&input.notes, 4000, false)?;
    if input.medicines.len() > 30 {
        return Err("DATA_INVALID".into());
    }
    let medicines = input
        .medicines
        .iter()
        .map(|m| {
            Ok(Medicine {
                medicine: text(&m.medicine, 200, true)?,
                dose: text(&m.dose, 100, false)?,
                frequency: text(&m.frequency, 100, false)?,
                duration: text(&m.duration, 100, false)?,
                instructions: text(&m.instructions, 300, false)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    if medicines.is_empty()
        && [&complaint, &diagnosis, &advice, &notes]
            .iter()
            .all(|v| v.is_empty())
    {
        return Err("VISIT_EMPTY".into());
    }
    if let Some(appointment) = &input.appointment_id {
        if !found(
            &tx,
            "SELECT EXISTS(SELECT 1 FROM appointments WHERE id=?1 AND patient_id=?2)",
            [appointment, &input.patient_id],
        )? {
            return Err("DATA_NOT_FOUND".into());
        }
        if found(
            &tx,
            "SELECT EXISTS(SELECT 1 FROM visits WHERE appointment_id=?1 AND id IS NOT ?2)",
            params![appointment, visit_id],
        )? {
            return Err("VISIT_EXISTS".into());
        }
    }
    let practitioner_name: String = match (&input.practitioner_id, &old) {
        // An unchanged doctor keeps the name written at the time, even after the doctor is deleted.
        (chosen, Some(v)) if *chosen == v.practitioner_id => v.practitioner_name.clone(),
        (Some(doctor), _) => tx
            .query_row(
                "SELECT display_name FROM practitioners WHERE id=?1",
                [doctor],
                |r| r.get(0),
            )
            .optional()
            .map_err(unavailable)?
            .ok_or("DATA_NOT_FOUND")?,
        _ => return Err("VISIT_DOCTOR_REQUIRED".into()),
    };
    let now = stamp(&tx)?;
    let visited_at = old
        .as_ref()
        .map_or_else(|| now.clone(), |v| v.visited_at.clone());
    if let Some(day) = &input.follow_up_on {
        // The UTC day can be one ahead of the clinic's calendar day.
        if !valid_date(day) || !found(&tx, "SELECT ?1>=date(?2,'-1 day')", [day, &visited_at])? {
            return Err("VISIT_FOLLOW_UP".into());
        }
    }
    let target = match visit_id {
        Some(target) => {
            tx.execute("UPDATE visits SET appointment_id=?2,practitioner_id=?3,practitioner_name=?4,complaint=?5,diagnosis=?6,advice=?7,notes=?8,follow_up_on=?9,updated_at=?10,revision=revision+1 WHERE id=?1",params![target,input.appointment_id,input.practitioner_id,practitioner_name,complaint,diagnosis,advice,notes,input.follow_up_on,now]).map_err(unavailable)?;
            tx.execute(
                "DELETE FROM prescription_items WHERE visit_id=?1",
                [&target],
            )
            .map_err(unavailable)?;
            target
        }
        None => {
            let target = id(&tx)?;
            tx.execute("INSERT INTO visits(id,patient_id,appointment_id,practitioner_id,practitioner_name,complaint,diagnosis,advice,notes,follow_up_on,author_staff_user_id,visited_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?12)",params![target,input.patient_id,input.appointment_id,input.practitioner_id,practitioner_name,complaint,diagnosis,advice,notes,input.follow_up_on,actor.id,now]).map_err(unavailable)?;
            target
        }
    };
    for (position, m) in medicines.iter().enumerate() {
        tx.execute("INSERT INTO prescription_items(visit_id,position,medicine,dose,frequency,duration,instructions) VALUES (?1,?2,?3,?4,?5,?6,?7)",params![target,position as i64,m.medicine,m.dose,m.frequency,m.duration,m.instructions]).map_err(unavailable)?;
    }
    let visit = load(&tx, &actor, &target)?;
    audit(&tx, &actor, "visit.save", &visit)?;
    tx.commit().map_err(unavailable)?;
    Ok(visit)
}
pub fn delete(
    db: &mut Connection,
    cache: &Cache,
    visit_id: String,
    expected: i64,
    confirmation: String,
) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let actor = clinician(&tx, cache)?;
    let visit = changeable(&tx, &actor, &visit_id, expected)?;
    if confirmation != "DELETE" {
        return Err("DATA_INVALID".into());
    }
    tx.execute("DELETE FROM visits WHERE id=?1", [&visit_id])
        .map_err(unavailable)?;
    audit(&tx, &actor, "visit.delete", &visit)?;
    tx.commit().map_err(unavailable)
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub visits: Vec<Visit>,
    pub next_offset: Option<i64>,
}
pub fn list(db: &mut Connection, cache: &Cache, patient_id: String, offset: i64) -> Result<Page> {
    let actor = clinician(db, cache)?;
    if offset < 0 {
        return Err("DATA_INVALID".into());
    }
    let tx = db.transaction().map_err(unavailable)?;
    let mut ids: Vec<String> = collect(
        &tx,
        "SELECT id FROM visits WHERE patient_id=?1 ORDER BY visited_at DESC,id LIMIT ?2 OFFSET ?3",
        params![patient_id, PAGE + 1, offset],
        |r| r.get(0),
    )?;
    let more = ids.len() as i64 > PAGE;
    ids.truncate(PAGE as usize);
    Ok(Page {
        visits: ids
            .iter()
            .map(|visit| load(&tx, &actor, visit))
            .collect::<Result<_>>()?,
        next_offset: more.then_some(offset + PAGE),
    })
}
#[derive(Debug, Serialize)]
pub struct Suggestions {
    pub medicines: Vec<String>,
    pub frequencies: Vec<String>,
    pub durations: Vec<String>,
}
/// Texts already used in the clinic, most used first. Doses are deliberately left out.
pub fn suggestions(db: &Connection, cache: &Cache) -> Result<Suggestions> {
    clinician(db, cache)?;
    let used = |column: &str| {
        collect(
            db,
            &format!("SELECT {column} FROM prescription_items WHERE {column}<>'' GROUP BY {column} COLLATE NOCASE ORDER BY count(*) DESC,{column} LIMIT 300"),
            [],
            |r| r.get(0),
        )
    };
    Ok(Suggestions {
        medicines: used("medicine")?,
        frequencies: used("frequency")?,
        durations: used("duration")?,
    })
}

type App = tauri::AppHandle;
type Auth<'a> = tauri::State<'a, crate::AuthState>;
#[tauri::command]
pub fn visits_list(app: App, state: Auth, patient_id: String, offset: i64) -> Result<Page> {
    list(&mut crate::open_db(&app)?, &state.0, patient_id, offset)
}
#[tauri::command]
pub fn visit_suggestions(app: App, state: Auth) -> Result<Suggestions> {
    suggestions(&crate::open_db(&app)?, &state.0)
}
#[tauri::command]
pub fn visit_save(
    app: App,
    state: Auth,
    visit_id: Option<String>,
    expected_revision: Option<i64>,
    input: VisitInput,
) -> Result<Visit> {
    save(
        &mut crate::open_db(&app)?,
        &state.0,
        visit_id,
        expected_revision,
        input,
    )
}
#[tauri::command]
pub fn visit_delete(
    app: App,
    state: Auth,
    visit_id: String,
    expected_revision: i64,
    confirmation: String,
) -> Result<()> {
    delete(
        &mut crate::open_db(&app)?,
        &state.0,
        visit_id,
        expected_revision,
        confirmation,
    )
}

#[cfg(test)]
mod tests;
