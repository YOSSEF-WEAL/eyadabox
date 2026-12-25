use super::*;
use rusqlite::{TransactionBehavior, params};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkingDay {
    pub day: u8,
    pub starts_at: String,
    pub ends_at: String,
    pub is_working: bool,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Practitioner {
    id: String,
    display_name: String,
    specialty: String,
    phone: Option<String>,
    is_active: bool,
    working_hours: Vec<WorkingDay>,
    created_at: String,
    updated_at: String,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PractitionerInput {
    pub display_name: String,
    pub specialty: String,
    pub phone: Option<String>,
    pub working_hours: Vec<WorkingDay>,
}
fn map(r: &Row<'_>) -> rusqlite::Result<Practitioner> {
    Ok(Practitioner {
        id: r.get(0)?,
        display_name: r.get(1)?,
        specialty: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
        phone: r.get(3)?,
        is_active: r.get(4)?,
        working_hours: vec![],
        created_at: r.get(5)?,
        updated_at: r.get(6)?,
    })
}
fn hours(db: &Connection, mut practitioner: Practitioner) -> Result<Practitioner> {
    practitioner.working_hours = collect(
        db,
        "SELECT weekday, starts_at, ends_at, is_enabled FROM working_hours WHERE practitioner_id=?1 ORDER BY weekday ASC",
        [&practitioner.id],
        |r| {
            Ok(WorkingDay {
                day: r.get(0)?,
                starts_at: r.get(1)?,
                ends_at: r.get(2)?,
                is_working: r.get(3)?,
            })
        },
    )?;
    Ok(practitioner)
}
pub fn list(db: &Connection, cache: &Cache) -> Result<Vec<Practitioner>> {
    list_for_history(db, cache, false)
}
pub fn list_for_history(
    db: &Connection,
    cache: &Cache,
    include_inactive: bool,
) -> Result<Vec<Practitioner>> {
    signed_in(db, cache)?;
    collect(db,"SELECT id, display_name, specialty, phone, is_active, created_at, updated_at FROM practitioners WHERE (?1 OR is_active=1) ORDER BY display_name COLLATE NOCASE ASC", [include_inactive], map)?.into_iter().map(|p| hours(db,p)).collect()
}

pub fn find(
    db: &Connection,
    cache: &Cache,
    practitioner_id: String,
) -> Result<Option<Practitioner>> {
    signed_in(db, cache)?;
    collect(db,"SELECT id, display_name, specialty, phone, is_active, created_at, updated_at FROM practitioners WHERE id=?1 AND is_active=1", [practitioner_id], map)?.into_iter().next().map(|p| hours(db,p)).transpose()
}
pub fn save(
    db: &mut Connection,
    cache: &Cache,
    practitioner_id: Option<String>,
    mut input: PractitionerInput,
) -> Result<Practitioner> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    signed_in(&tx, cache)?;
    input.display_name = text(&input.display_name, 200, true)?;
    input.specialty = text(&input.specialty, 200, true)?;
    input.phone = optional(input.phone.as_deref(), 100)?;
    let mut weekdays = std::collections::HashSet::new();
    if input.working_hours.len() > 7 || !input.working_hours.iter().any(|d| d.is_working) {
        return Err("DATA_INVALID".into());
    }
    for day in &input.working_hours {
        if day.day > 6
            || !weekdays.insert(day.day)
            || !valid_time(&day.starts_at)
            || !valid_time(&day.ends_at)
            || day.ends_at <= day.starts_at
        {
            return Err("DATA_INVALID".into());
        }
    }
    let stamp = stamp(&tx)?;
    let practitioner_id = match practitioner_id {
        Some(id) => {
            let count = tx.execute("UPDATE practitioners SET display_name=?1, specialty=?2, phone=?3, updated_at=?4 WHERE id=?5 AND is_active=1", params![input.display_name,input.specialty,input.phone,stamp,id]).map_err(unavailable)?;
            if count != 1 {
                return Err("DATA_NOT_FOUND".into());
            }
            id
        }
        None => {
            let id = id(&tx)?;
            tx.execute("INSERT INTO practitioners (id,display_name,specialty,phone,is_active,created_at,updated_at) VALUES (?1,?2,?3,?4,1,?5,?5)", params![id,input.display_name,input.specialty,input.phone,stamp]).map_err(unavailable)?;
            id
        }
    };
    tx.execute(
        "DELETE FROM working_hours WHERE practitioner_id=?1",
        [&practitioner_id],
    )
    .map_err(unavailable)?;
    for day in input.working_hours {
        tx.execute("INSERT INTO working_hours (id,practitioner_id,weekday,starts_at,ends_at,is_enabled,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?7)", params![id(&tx)?,practitioner_id,day.day,day.starts_at,day.ends_at,day.is_working,stamp]).map_err(unavailable)?;
    }
    let result = find(&tx, cache, practitioner_id)?.ok_or("DATA_NOT_FOUND")?;
    tx.commit().map_err(unavailable)?;
    Ok(result)
}

#[tauri::command]
pub fn practitioners_list(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    include_inactive: Option<bool>,
) -> Result<Vec<Practitioner>> {
    let db = crate::open_db(&app)?;
    if include_inactive.unwrap_or(false) {
        list_for_history(&db, &state.0, true)
    } else {
        list(&db, &state.0)
    }
}

#[tauri::command]
pub fn practitioners_find(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    practitioner_id: String,
) -> Result<Option<Practitioner>> {
    let db = crate::open_db(&app)?;
    find(&db, &state.0, practitioner_id)
}

#[tauri::command]
pub fn practitioners_save(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    practitioner_id: Option<String>,
    input: PractitionerInput,
) -> Result<Practitioner> {
    let mut db = crate::open_db(&app)?;
    save(&mut db, &state.0, practitioner_id, input)
}
