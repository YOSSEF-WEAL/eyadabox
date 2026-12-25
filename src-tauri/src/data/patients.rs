use super::*;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Patient {
    id: String,
    full_name: String,
    phone: Option<String>,
    date_of_birth: Option<String>,
    sex: Option<String>,
    address: Option<String>,
    notes: Option<String>,
    archived_at: Option<String>,
    created_at: String,
    updated_at: String,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PatientInput {
    pub full_name: String,
    pub phone: Option<String>,
    pub date_of_birth: Option<String>,
    pub sex: Option<String>,
    pub address: Option<String>,
    pub notes: Option<String>,
}
const COLUMNS: &str =
    "id, full_name, phone, date_of_birth, sex, address, notes, archived_at, created_at, updated_at";
fn map(r: &Row<'_>) -> rusqlite::Result<Patient> {
    Ok(Patient {
        id: r.get(0)?,
        full_name: r.get(1)?,
        phone: r.get(2)?,
        date_of_birth: r.get(3)?,
        sex: r.get(4)?,
        address: r.get(5)?,
        notes: r.get(6)?,
        archived_at: r.get(7)?,
        created_at: r.get(8)?,
        updated_at: r.get(9)?,
    })
}

pub fn normalize_phone(raw: &str) -> Option<String> {
    let mut digits = String::new();
    let mut significant = false;
    let mut plus = false;
    for c in raw.trim().chars() {
        let n = c as u32;
        let digit = match n {
            0x30..=0x39 => Some(n - 0x30),
            0x660..=0x669 => Some(n - 0x660),
            0x6f0..=0x6f9 => Some(n - 0x6f0),
            _ => None,
        };
        if let Some(d) = digit {
            digits.push(char::from_digit(d, 10)?);
            significant = true;
        } else if c == '+' && !significant {
            plus = true;
            significant = true;
        } else if !matches!(
            c,
            ' ' | '\u{a0}'
                | '\u{202f}'
                | '-'
                | '–'
                | '—'
                | '.'
                | ','
                | '/'
                | '\\'
                | '('
                | ')'
                | '['
                | ']'
        ) {
            return None;
        }
    }
    if digits.is_empty() {
        return None;
    }
    let digits = if plus {
        digits
    } else if let Some(rest) = digits.strip_prefix("00") {
        rest.into()
    } else {
        let national = digits.trim_start_matches('0');
        if national.is_empty() {
            return None;
        }
        format!("20{national}")
    };
    if !(7..=15).contains(&digits.len()) || digits.starts_with('0') {
        return None;
    }
    Some(format!("+{digits}"))
}
fn validate(db: &Connection, mut input: PatientInput) -> Result<PatientInput> {
    input.full_name = text(&input.full_name, 200, true)?;
    input.phone = optional(input.phone.as_deref(), 100)?
        .map(|v| normalize_phone(&v).ok_or("PATIENT_PHONE_INVALID".to_string()))
        .transpose()?;
    input.date_of_birth = optional(input.date_of_birth.as_deref(), 10)?;
    input.address = optional(input.address.as_deref(), 1000)?;
    input.notes = optional(input.notes.as_deref(), 10000)?;
    if input
        .sex
        .as_deref()
        .is_some_and(|s| !matches!(s, "female" | "male" | "unspecified"))
    {
        return Err("DATA_INVALID".into());
    }
    if let Some(birth) = &input.date_of_birth {
        if !valid_date(birth) || birth.as_str() > &stamp(db)?[..10] {
            return Err("DATA_INVALID".into());
        }
    }
    Ok(input)
}
pub fn find(db: &Connection, cache: &Cache, patient_id: String) -> Result<Option<Patient>> {
    signed_in(db, cache)?;
    db.query_row(
        &format!("SELECT {COLUMNS} FROM patients WHERE id=?1"),
        [patient_id],
        map,
    )
    .optional()
    .map_err(unavailable)
}
pub fn search(db: &Connection, cache: &Cache, query: String, mode: String) -> Result<Vec<Patient>> {
    signed_in(db, cache)?;
    let value = text(&query, 500, false)?;
    let pattern = format!("%{value}%");
    let column = match mode.as_str() {
        "name" => "full_name",
        "phone" => "phone",
        "id" => "id",
        _ => return Err("DATA_INVALID".into()),
    };
    let normalized = if mode == "phone" {
        normalize_phone(&value).map(|v| format!("%{v}%"))
    } else {
        None
    };
    collect(
        db,
        &format!(
            "SELECT {COLUMNS} FROM patients WHERE archived_at IS NULL AND ({column} LIKE ?1 COLLATE NOCASE OR (?2 IS NOT NULL AND phone LIKE ?2 COLLATE NOCASE)) ORDER BY full_name COLLATE NOCASE ASC LIMIT 100"
        ),
        params![pattern, normalized],
        map,
    )
}
pub fn duplicates(
    db: &Connection,
    cache: &Cache,
    normalized: String,
    exclude_id: Option<String>,
) -> Result<Vec<Patient>> {
    signed_in(db, cache)?;
    let normalized =
        normalize_phone(&text(&normalized, 100, false)?).ok_or("PATIENT_PHONE_INVALID")?;
    let rows = collect(
        db,
        &format!(
            "SELECT {COLUMNS} FROM patients WHERE archived_at IS NULL AND phone IS NOT NULL AND (?1 IS NULL OR id<>?1)"
        ),
        [exclude_id],
        map,
    )?;
    Ok(rows
        .into_iter()
        .filter(|p| p.phone.as_deref().and_then(normalize_phone).as_ref() == Some(&normalized))
        .collect())
}
pub fn recent(db: &Connection, cache: &Cache, limit: i64) -> Result<Vec<Patient>> {
    signed_in(db, cache)?;
    collect(
        db,
        &format!(
            "SELECT {COLUMNS} FROM patients WHERE archived_at IS NULL ORDER BY created_at DESC LIMIT ?1"
        ),
        [limit.clamp(1, 100)],
        map,
    )
}
pub fn save(
    db: &Connection,
    cache: &Cache,
    patient_id: Option<String>,
    input: PatientInput,
) -> Result<Patient> {
    signed_in(db, cache)?;
    let input = validate(db, input)?;
    let stamp = stamp(db)?;
    let patient_id = match patient_id {
        Some(patient_id) => {
            let count = db.execute("UPDATE patients SET full_name=?1, phone=?2, date_of_birth=?3, sex=?4, address=?5, notes=?6, updated_at=?7 WHERE id=?8 AND archived_at IS NULL", params![input.full_name,input.phone,input.date_of_birth,input.sex,input.address,input.notes,stamp,patient_id]).map_err(unavailable)?;
            if count != 1 {
                return Err("DATA_NOT_FOUND".into());
            }
            patient_id
        }
        None => {
            let patient_id = id(db)?;
            db.execute("INSERT INTO patients (id,full_name,phone,date_of_birth,sex,address,notes,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8)",params![patient_id,input.full_name,input.phone,input.date_of_birth,input.sex,input.address,input.notes,stamp]).map_err(unavailable)?;
            patient_id
        }
    };
    find(db, cache, patient_id)?.ok_or("DATA_NOT_FOUND".into())
}
pub fn archive(db: &Connection, cache: &Cache, patient_id: String) -> Result<()> {
    signed_in(db, cache)?;
    db.execute(
        "UPDATE patients SET archived_at=?1, updated_at=?1 WHERE id=?2 AND archived_at IS NULL",
        params![stamp(db)?, patient_id],
    )
    .map_err(unavailable)?;
    Ok(())
}

#[tauri::command]
pub fn patients_find(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    patient_id: String,
) -> Result<Option<Patient>> {
    let db = crate::open_db(&app)?;
    find(&db, &state.0, patient_id)
}

#[tauri::command]
pub fn patients_search(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    query: String,
    mode: String,
) -> Result<Vec<Patient>> {
    let db = crate::open_db(&app)?;
    search(&db, &state.0, query, mode)
}

#[tauri::command]
pub fn patients_duplicates(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    normalized: String,
    exclude_id: Option<String>,
) -> Result<Vec<Patient>> {
    let db = crate::open_db(&app)?;
    duplicates(&db, &state.0, normalized, exclude_id)
}

#[tauri::command]
pub fn patients_recent(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    limit: i64,
) -> Result<Vec<Patient>> {
    let db = crate::open_db(&app)?;
    recent(&db, &state.0, limit)
}

#[tauri::command]
pub fn patients_save(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    patient_id: Option<String>,
    input: PatientInput,
) -> Result<Patient> {
    let db = crate::open_db(&app)?;
    save(&db, &state.0, patient_id, input)
}

#[tauri::command]
pub fn patients_archive(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    patient_id: String,
) -> Result<()> {
    let db = crate::open_db(&app)?;
    archive(&db, &state.0, patient_id)
}
