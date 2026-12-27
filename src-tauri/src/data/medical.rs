//! Unencrypted medical profile, deliberately separate from all-role patient DTOs.
use super::*;
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
fn clinician(db: &Connection, cache: &Cache) -> Result<SafeUser> {
    let user = signed_in(db, cache)?;
    if !matches!(user.role.as_str(), "admin" | "doctor") {
        return Err("DATA_FORBIDDEN".into());
    }
    Ok(user)
}
fn patient_exists(db: &Connection, id: &str) -> Result<()> {
    text(id, 200, true)?;
    if !db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM patients WHERE id=?1)",
            [id],
            |r| r.get::<_, bool>(0),
        )
        .map_err(unavailable)?
    {
        return Err("DATA_NOT_FOUND".into());
    }
    Ok(())
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileInput {
    pub allergy_state: String,
    pub allergies: Vec<String>,
    pub chronic_conditions: String,
    pub current_medications: String,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    #[serde(flatten)]
    input: ProfileInput,
    revision: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MeasurementInput {
    #[serde(default)]
    pub extra: std::collections::BTreeMap<String, f64>,
    pub measured_at: String,
    pub systolic: Option<f64>,
    pub diastolic: Option<f64>,
    pub weight_kg: Option<f64>,
    pub height_cm: Option<f64>,
    pub temperature_c: Option<f64>,
    pub pulse: Option<f64>,
    pub glucose_mg_dl: Option<f64>,
}
const BASE_FIELDS: [&str; 7] = [
    "systolic",
    "diastolic",
    "weightKg",
    "heightCm",
    "temperatureC",
    "pulse",
    "glucoseMgDl",
];
pub fn measurement_values(input: &MeasurementInput) -> std::collections::BTreeMap<String, f64> {
    let mut values = input.extra.clone();
    for (key, value) in BASE_FIELDS.into_iter().zip([
        input.systolic,
        input.diastolic,
        input.weight_kg,
        input.height_cm,
        input.temperature_c,
        input.pulse,
        input.glucose_mg_dl,
    ]) {
        if let Some(value) = value {
            values.insert(key.into(), value);
        }
    }
    values
}
fn validate_measurement(input: &MeasurementInput) -> Result<()> {
    if !valid_instant(&input.measured_at) || input.systolic.is_some() != input.diastolic.is_some() {
        return Err("MEDICAL_INVALID".into());
    }
    let values = measurement_values(input);
    if values.is_empty() {
        return Err("MEDICAL_INVALID".into());
    }
    for key in input.extra.keys() {
        if BASE_FIELDS.contains(&key.as_str()) {
            return Err("MEDICAL_INVALID".into());
        }
    }
    for (key, value) in values {
        let field = super::specialties::catalogue()?
            .measurements
            .iter()
            .find(|m| m.key == key)
            .ok_or("MEDICAL_INVALID")?;
        if !value.is_finite()
            || value < field.min
            || value > field.max
            || (field.exclusive_min && value == field.min)
        {
            return Err("MEDICAL_INVALID".into());
        }
    }
    if input
        .systolic
        .zip(input.diastolic)
        .is_some_and(|(s, d)| s < d)
    {
        return Err("MEDICAL_INVALID".into());
    }
    Ok(())
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Measurement {
    id: String,
    author_staff_user_id: Option<String>,
    author_name: Option<String>,
    #[serde(flatten)]
    input: MeasurementInput,
    revision: i64,
}
fn map(r: &Row<'_>) -> rusqlite::Result<Measurement> {
    Ok(Measurement {
        id: r.get(0)?,
        author_staff_user_id: r.get(1)?,
        author_name: r.get(2)?,
        input: MeasurementInput {
            extra: serde_json::from_str(&r.get::<_, String>(12)?)
                .map_err(|_| rusqlite::Error::InvalidQuery)?,
            measured_at: r.get(3)?,
            systolic: r.get(4)?,
            diastolic: r.get(5)?,
            weight_kg: r.get(6)?,
            height_cm: r.get(7)?,
            temperature_c: r.get(8)?,
            pulse: r.get(9)?,
            glucose_mg_dl: r.get(10)?,
        },
        revision: r.get(11)?,
    })
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Medical {
    offered_fields: Vec<String>,
    profile: Profile,
    measurements: Vec<Measurement>,
}
pub fn load(db: &Connection, cache: &Cache, patient_id: String) -> Result<Medical> {
    clinician(db, cache)?;
    patient_exists(db, &patient_id)?;
    let profile=db.query_row("SELECT allergy_state,allergies_json,chronic_conditions,current_medications,revision FROM patient_medical_profiles WHERE patient_id=?1",[&patient_id],|r|{
        let json:String=r.get(1)?;let allergies:Vec<String>=serde_json::from_str(&json).map_err(|_|rusqlite::Error::InvalidQuery)?;
        Ok(Profile{input:ProfileInput{allergy_state:r.get(0)?,allergies,chronic_conditions:r.get(2)?,current_medications:r.get(3)?},revision:r.get(4)?})
    }).optional().map_err(unavailable)?.unwrap_or(Profile{input:ProfileInput{allergy_state:"not_recorded".into(),allergies:vec![],chronic_conditions:String::new(),current_medications:String::new()},revision:0});
    let measurements = collect(
        db,
        "SELECT m.id,m.author_staff_user_id,u.display_name,m.measured_at,m.systolic,m.diastolic,m.weight_kg,m.height_cm,m.temperature_c,m.pulse,m.glucose_mg_dl,m.revision,m.extra_json FROM patient_measurements m LEFT JOIN staff_users u ON u.id=m.author_staff_user_id WHERE m.patient_id=?1 ORDER BY m.measured_at DESC,m.created_at DESC,m.id DESC",
        [patient_id],
        map,
    )?;
    Ok(Medical {
        offered_fields: super::specialties::active_measurements(db)?,
        profile,
        measurements,
    })
}
pub fn save_profile(
    db: &mut Connection,
    cache: &Cache,
    patient_id: String,
    expected_revision: i64,
    mut input: ProfileInput,
) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let actor = clinician(&tx, cache)?;
    patient_exists(&tx, &patient_id)?;
    if !matches!(
        input.allergy_state.as_str(),
        "not_recorded" | "none_known" | "recorded"
    ) || input.allergies.len() > 100
        || ((input.allergy_state == "recorded") != !input.allergies.is_empty())
    {
        return Err("MEDICAL_INVALID".into());
    }
    input.allergies = input
        .allergies
        .iter()
        .map(|a| text(a, 1000, true))
        .collect::<Result<_>>()?;
    input.chronic_conditions = text(&input.chronic_conditions, 20000, false)?;
    input.current_medications = text(&input.current_medications, 20000, false)?;
    let revision = tx
        .query_row(
            "SELECT revision FROM patient_medical_profiles WHERE patient_id=?1",
            [&patient_id],
            |r| r.get::<_, i64>(0),
        )
        .optional()
        .map_err(unavailable)?
        .unwrap_or(0);
    if revision != expected_revision {
        return Err("MEDICAL_STALE".into());
    }
    let stamp = stamp(&tx)?;
    let allergies = serde_json::to_string(&input.allergies).map_err(|_| "DATA_INVALID")?;
    tx.execute("INSERT INTO patient_medical_profiles(patient_id,allergy_state,allergies_json,chronic_conditions,current_medications,revision,updated_by,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8) ON CONFLICT(patient_id) DO UPDATE SET allergy_state=excluded.allergy_state,allergies_json=excluded.allergies_json,chronic_conditions=excluded.chronic_conditions,current_medications=excluded.current_medications,revision=excluded.revision,updated_by=excluded.updated_by,updated_at=excluded.updated_at",params![patient_id,input.allergy_state,allergies,input.chronic_conditions,input.current_medications,revision+1,actor.id,stamp]).map_err(unavailable)?;
    crate::audit_event(
        &tx,
        Some(&actor.id),
        "medical.profile.update",
        "patient",
        &patient_id,
        Some("{\"count\":1}"),
    )?;
    tx.commit().map_err(unavailable)
}
pub fn save_measurement(
    db: &mut Connection,
    cache: &Cache,
    patient_id: String,
    id_value: Option<String>,
    expected_revision: Option<i64>,
    input: MeasurementInput,
) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let actor = clinician(&tx, cache)?;
    save_measurement_in_transaction(&tx, &actor, &patient_id, id_value, expected_revision, input)?;
    tx.commit().map_err(unavailable)
}
// Used by the record engine so an entry and its measurement share one transaction.
pub fn save_measurement_in_transaction(
    db: &Connection,
    actor: &SafeUser,
    patient_id: &str,
    id_value: Option<String>,
    expected_revision: Option<i64>,
    mut input: MeasurementInput,
) -> Result<String> {
    patient_exists(db, patient_id)?;
    let offered = super::specialties::active_measurements(db)?;
    for key in input.extra.keys() {
        if BASE_FIELDS.contains(&key.as_str())
            || !super::specialties::catalogue()?
                .measurements
                .iter()
                .any(|f| f.key == *key)
        {
            return Err("MEDICAL_INVALID".into());
        }
    }
    let existing = if let Some(id) = &id_value {
        text(id, 200, true)?;
        let row=db.query_row("SELECT m.id,m.author_staff_user_id,u.display_name,m.measured_at,m.systolic,m.diastolic,m.weight_kg,m.height_cm,m.temperature_c,m.pulse,m.glucose_mg_dl,m.revision,m.extra_json FROM patient_measurements m LEFT JOIN staff_users u ON u.id=m.author_staff_user_id WHERE m.id=?1 AND m.patient_id=?2",params![id,patient_id],map).optional().map_err(unavailable)?.ok_or("DATA_NOT_FOUND")?;
        if actor.role != "admin" && row.author_staff_user_id.as_deref() != Some(&actor.id) {
            return Err("DATA_FORBIDDEN".into());
        }
        if Some(row.revision) != expected_revision {
            return Err("MEDICAL_STALE".into());
        }
        Some(row)
    } else {
        if expected_revision.is_some() {
            return Err("DATA_INVALID".into());
        }
        None
    };
    let old = existing
        .as_ref()
        .map(|m| measurement_values(&m.input))
        .unwrap_or_default();
    for key in measurement_values(&input).keys() {
        if !offered.contains(key) && !old.contains_key(key) {
            return Err("CLINICAL_FORM_INACTIVE".into());
        }
    }
    // Missing out-of-specialty values are preserved, including old callers that do
    // not know extra_json. A correction may change them, but cannot silently clear them.
    if let Some(row) = &existing {
        macro_rules! preserve {
            ($field:ident,$key:literal) => {
                if !offered.iter().any(|k| k == $key) && input.$field.is_none() {
                    input.$field = row.input.$field;
                }
            };
        }
        preserve!(systolic, "systolic");
        preserve!(diastolic, "diastolic");
        preserve!(weight_kg, "weightKg");
        preserve!(height_cm, "heightCm");
        preserve!(temperature_c, "temperatureC");
        preserve!(pulse, "pulse");
        preserve!(glucose_mg_dl, "glucoseMgDl");
        for (key, value) in &row.input.extra {
            if !offered.contains(key) {
                input.extra.entry(key.clone()).or_insert(*value);
            }
        }
    }
    validate_measurement(&input)?;
    let future: bool = db
        .query_row(
            "SELECT ?1>strftime('%Y-%m-%dT%H:%M:%fZ','now','+5 minutes')",
            [&input.measured_at],
            |r| r.get(0),
        )
        .map_err(unavailable)?;
    if future {
        return Err("MEDICAL_INVALID".into());
    }
    let record_id = if let Some(id) = id_value { id } else { id(db)? };
    let stamp = stamp(db)?;
    let extra = serde_json::to_string(&input.extra).map_err(|_| "MEDICAL_INVALID")?;
    if existing.is_some() {
        db.execute("UPDATE patient_measurements SET measured_at=?2,systolic=?3,diastolic=?4,weight_kg=?5,height_cm=?6,temperature_c=?7,pulse=?8,glucose_mg_dl=?9,extra_json=?10,revision=revision+1,updated_at=?11 WHERE id=?1",params![record_id,input.measured_at,input.systolic,input.diastolic,input.weight_kg,input.height_cm,input.temperature_c,input.pulse,input.glucose_mg_dl,extra,stamp]).map_err(unavailable)?;
    } else {
        db.execute("INSERT INTO patient_measurements(id,patient_id,author_staff_user_id,measured_at,systolic,diastolic,weight_kg,height_cm,temperature_c,pulse,glucose_mg_dl,extra_json,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?13)",params![record_id,patient_id,actor.id,input.measured_at,input.systolic,input.diastolic,input.weight_kg,input.height_cm,input.temperature_c,input.pulse,input.glucose_mg_dl,extra,stamp]).map_err(unavailable)?;
    }
    crate::audit_event(
        db,
        Some(&actor.id),
        if existing.is_some() {
            "medical.measurement.correct"
        } else {
            "medical.measurement.create"
        },
        "patient_measurement",
        &record_id,
        Some(&serde_json::json!({"patientId":patient_id}).to_string()),
    )?;
    Ok(record_id)
}
pub fn delete_measurement(
    db: &mut Connection,
    cache: &Cache,
    id: String,
    expected_revision: i64,
) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let actor = clinician(&tx, cache)?;
    super::specialties::active_measurements(&tx)?;
    text(&id, 200, true)?;
    if expected_revision < 1 {
        return Err("DATA_INVALID".into());
    }
    let current: Option<(Option<String>, i64)> = tx
        .query_row(
            "SELECT author_staff_user_id,revision FROM patient_measurements WHERE id=?1",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(unavailable)?;
    let (author, revision) = current.ok_or("DATA_NOT_FOUND")?;
    if actor.role != "admin" && author.as_deref() != Some(&actor.id) {
        return Err("DATA_FORBIDDEN".into());
    }
    if revision != expected_revision {
        return Err("MEDICAL_STALE".into());
    }
    tx.execute("DELETE FROM patient_measurements WHERE id=?1", [&id])
        .map_err(unavailable)?;
    crate::audit_event(
        &tx,
        Some(&actor.id),
        "medical.measurement.delete",
        "patient_measurement",
        &id,
        Some("{\"count\":1}"),
    )?;
    tx.commit().map_err(unavailable)
}
#[tauri::command]
pub fn medical_load(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    patient_id: String,
) -> Result<Medical> {
    load(&crate::open_db(&app)?, &state.0, patient_id)
}
#[tauri::command]
pub fn medical_save_profile(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    patient_id: String,
    expected_revision: i64,
    input: ProfileInput,
) -> Result<()> {
    save_profile(
        &mut crate::open_db(&app)?,
        &state.0,
        patient_id,
        expected_revision,
        input,
    )
}
#[tauri::command]
pub fn medical_save_measurement(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    patient_id: String,
    id: Option<String>,
    expected_revision: Option<i64>,
    input: MeasurementInput,
) -> Result<()> {
    save_measurement(
        &mut crate::open_db(&app)?,
        &state.0,
        patient_id,
        id,
        expected_revision,
        input,
    )
}
#[tauri::command]
pub fn medical_delete_measurement(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    id: String,
    expected_revision: i64,
) -> Result<()> {
    delete_measurement(&mut crate::open_db(&app)?, &state.0, id, expected_revision)
}
#[cfg(test)]
mod extended_tests;
#[cfg(test)]
mod tests;
