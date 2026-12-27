//! Unencrypted structured records; confidential conversation stays in private_notes.
use super::specialties::{self, Field, Form};
use super::*;
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
fn clinician(db: &Connection, cache: &Cache) -> Result<SafeUser> {
    let user = signed_in(db, cache)?;
    if !matches!(user.role.as_str(), "admin" | "doctor") {
        return Err("DATA_FORBIDDEN".into());
    }
    Ok(user)
}
fn patient(db: &Connection, id: &str) -> Result<()> {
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
fn form(id: &str) -> Result<&'static Form> {
    specialties::catalogue()?
        .forms
        .iter()
        .find(|f| f.id == id)
        .ok_or("CLINICAL_INVALID".into())
}
fn active(db: &Connection, id: &str) -> Result<()> {
    if !specialties::active_forms(db)?.iter().any(|f| f == id) {
        return Err("CLINICAL_FORM_INACTIVE".into());
    }
    Ok(())
}
fn meaningful(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::String(s) => !s.trim().is_empty(),
        Value::Array(a) => a.iter().any(meaningful),
        Value::Object(o) => o.values().any(meaningful),
        _ => true,
    }
}
fn has_content(values: &Map<String, Value>) -> bool {
    values
        .iter()
        .any(|(key, v)| key != "notes" && meaningful(v))
}
fn parse(json: &str) -> Result<Map<String, Value>> {
    if json.len() > 65536 {
        return Err("CLINICAL_INVALID".into());
    }
    serde_json::from_str::<Value>(json)
        .ok()
        .and_then(|v| v.as_object().cloned())
        .ok_or("CLINICAL_INVALID".into())
}
fn offered(field: &Field, selected: &specialties::Selection) -> bool {
    !field.retired
        && field.specialties.as_ref().is_none_or(|ids| {
            ids.iter()
                .any(|id| *id == selected.primary || selected.additional.contains(id))
        })
}
fn validate_field(field: &Field, value: &Value) -> Result<()> {
    if value.is_null() {
        if field.required {
            return Err("CLINICAL_INVALID".into());
        }
        return Ok(());
    }
    let invalid = || "CLINICAL_INVALID".to_string();
    match field.r#type.as_str() {
        "text" | "long" => {
            let s = value.as_str().ok_or_else(invalid)?;
            if s.contains('\0')
                || s.chars().count() > field.max_length.unwrap_or(0)
                || (field.required && s.trim().is_empty())
            {
                return Err(invalid());
            }
        }
        "date" => {
            let s = value.as_str().ok_or_else(invalid)?;
            if !valid_date(s) {
                return Err(invalid());
            }
        }
        "number" | "int" => {
            let n = value.as_f64().ok_or_else(invalid)?;
            if !n.is_finite()
                || n < field.min.unwrap_or(f64::MIN)
                || n > field.max.unwrap_or(f64::MAX)
                || (field.exclusive_min.unwrap_or(false) && Some(n) == field.min)
                || (field.r#type == "int" && n.fract() != 0.0)
            {
                return Err(invalid());
            }
        }
        "choice" => {
            let s = value.as_str().ok_or_else(invalid)?;
            if !field
                .choices
                .as_ref()
                .is_some_and(|a| a.iter().any(|c| c.value == s))
            {
                return Err(invalid());
            }
        }
        "multi" => {
            let a = value.as_array().ok_or_else(invalid)?;
            let mut seen = BTreeSet::new();
            for item in a {
                let s = item.as_str().ok_or_else(invalid)?;
                if !seen.insert(s)
                    || !field
                        .choices
                        .as_ref()
                        .is_some_and(|a| a.iter().any(|c| c.value == s))
                {
                    return Err(invalid());
                }
            }
        }
        "rows" => {
            let a = value.as_array().ok_or_else(invalid)?;
            if a.len() > field.max_rows.unwrap_or(40) || (field.required && a.is_empty()) {
                return Err(invalid());
            }
            let fields = field.fields.as_ref().ok_or_else(invalid)?;
            for row in a {
                let o = row.as_object().ok_or_else(invalid)?;
                validate_object(fields, o)?;
            }
        }
        _ => return Err(invalid()),
    }
    Ok(())
}
fn validate_object(fields: &[Field], values: &Map<String, Value>) -> Result<()> {
    for (key, value) in values {
        let f = fields
            .iter()
            .find(|f| f.key == *key && !f.retired)
            .ok_or("CLINICAL_INVALID")?;
        validate_field(f, value)?;
    }
    for f in fields.iter().filter(|f| f.required && !f.retired) {
        if !values.get(&f.key).is_some_and(meaningful) {
            return Err("CLINICAL_INVALID".into());
        }
    }
    Ok(())
}
pub fn validate_values(
    template: &Form,
    json: &str,
    old: Option<&str>,
    selection: &specialties::Selection,
    status: Option<&str>,
    allow_empty: bool,
) -> Result<String> {
    let mut values = parse(json)?;
    let old = old.map(parse).transpose()?.unwrap_or_default();
    // Restricted/retired stored fields stay readable and immutable until offered
    // again. Omitted fields are merged; changed or newly supplied ones are refused.
    for f in &template.fields {
        if !offered(f, selection) || (f.when_closed.unwrap_or(false) && status != Some("closed")) {
            if let Some(previous) = old.get(&f.key) {
                if values.get(&f.key).is_some_and(|next| next != previous) {
                    return Err("CLINICAL_INVALID".into());
                }
                values.insert(f.key.clone(), previous.clone());
            } else if values.contains_key(&f.key) {
                return Err("CLINICAL_INVALID".into());
            }
        }
    }
    for (key, value) in &values {
        let f = template
            .fields
            .iter()
            .find(|f| f.key == *key)
            .ok_or("CLINICAL_INVALID")?;
        if f.retired {
            if old.get(key) != Some(value) {
                return Err("CLINICAL_INVALID".into());
            }
            continue;
        }
        validate_field(f, value)?;
    }
    for f in template
        .fields
        .iter()
        .filter(|f| f.required && offered(f, selection))
    {
        if !values.get(&f.key).is_some_and(meaningful) {
            return Err("CLINICAL_INVALID".into());
        }
    }
    if !allow_empty && !has_content(&values) {
        return Err("CLINICAL_INVALID".into());
    }
    for rule in &template.rules {
        match rule.as_str() {
            "lmp_or_edd" => {
                if !["lmpDate", "eddOverride"]
                    .iter()
                    .any(|k| values.get(*k).is_some_and(meaningful))
                {
                    return Err("CLINICAL_INVALID".into());
                }
            }
            "cylinder_axis_right" | "cylinder_axis_left" => {
                let side = if rule.ends_with("right") {
                    "Right"
                } else {
                    "Left"
                };
                let cylinder = values
                    .get(&format!("cylinder{side}"))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                let axis = values.get(&format!("axis{side}")).is_some_and(meaningful);
                if (cylinder != 0.0) != axis {
                    return Err("CLINICAL_INVALID".into());
                }
            }
            _ => return Err("CLINICAL_INVALID".into()),
        }
    }
    let json = serde_json::to_string(&values).map_err(|_| "CLINICAL_INVALID")?;
    if json.len() > 65536 {
        return Err("CLINICAL_INVALID".into());
    }
    Ok(json)
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CourseInput {
    pub patient_id: String,
    pub template_id: String,
    pub values_json: String,
    pub status: String,
    pub started_on: String,
    pub ended_on: Option<String>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EntryInput {
    pub patient_id: String,
    pub template_id: String,
    pub values_json: String,
    pub recorded_at: String,
    pub course_id: Option<String>,
    pub appointment_id: Option<String>,
    pub measurement: Option<super::medical::MeasurementInput>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub id: String,
    pub patient_id: String,
    pub template_id: String,
    pub template_version: i64,
    pub values: Value,
    pub author_staff_user_id: Option<String>,
    pub author_name: Option<String>,
    pub revision: i64,
    pub created_at: String,
    pub updated_at: String,
    pub kind: String,
    pub status: Option<String>,
    pub started_on: Option<String>,
    pub ended_on: Option<String>,
    pub recorded_at: Option<String>,
    pub course_id: Option<String>,
    pub appointment_id: Option<String>,
    pub editable: bool,
    pub entry_counts: BTreeMap<String, i64>,
}
const COURSE_COLUMNS:&str="c.id,c.patient_id,c.template_id,c.template_version,c.values_json,c.author_staff_user_id,u.display_name,c.revision,c.created_at,c.updated_at,'course',c.status,c.started_on,c.ended_on,NULL,NULL,NULL";
const ENTRY_COLUMNS:&str="c.id,c.patient_id,c.template_id,c.template_version,c.values_json,c.author_staff_user_id,u.display_name,c.revision,c.created_at,c.updated_at,'entry',NULL,NULL,NULL,c.recorded_at,c.course_id,c.appointment_id";
fn map(r: &Row<'_>) -> rusqlite::Result<Record> {
    let json: String = r.get(4)?;
    let values: Value = serde_json::from_str(&json).map_err(|_| rusqlite::Error::InvalidQuery)?;
    if !values.is_object() {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(Record {
        id: r.get(0)?,
        patient_id: r.get(1)?,
        template_id: r.get(2)?,
        template_version: r.get(3)?,
        values,
        author_staff_user_id: r.get(5)?,
        author_name: r.get(6)?,
        revision: r.get(7)?,
        created_at: r.get(8)?,
        updated_at: r.get(9)?,
        kind: r.get(10)?,
        status: r.get(11)?,
        started_on: r.get(12)?,
        ended_on: r.get(13)?,
        recorded_at: r.get(14)?,
        course_id: r.get(15)?,
        appointment_id: r.get(16)?,
        editable: false,
        entry_counts: BTreeMap::new(),
    })
}
fn record(db: &Connection, kind: &str, id: &str) -> Result<Record> {
    let (table, columns) = if kind == "course" {
        ("clinical_courses", COURSE_COLUMNS)
    } else {
        ("clinical_entries", ENTRY_COLUMNS)
    };
    db.query_row(&format!("SELECT {columns} FROM {table} c LEFT JOIN staff_users u ON u.id=c.author_staff_user_id WHERE c.id=?1"),[id],map).optional().map_err(unavailable)?.ok_or("DATA_NOT_FOUND".into())
}
fn existing(
    db: &Connection,
    actor: &SafeUser,
    kind: &str,
    id: Option<&str>,
    revision: Option<i64>,
    patient: &str,
    template: &str,
) -> Result<Option<Record>> {
    if let Some(id) = id {
        text(id, 200, true)?;
        let row = record(db, kind, id)?;
        if row.patient_id != patient || row.template_id != template {
            return Err("CLINICAL_INVALID".into());
        }
        if actor.role != "admin" && row.author_staff_user_id.as_deref() != Some(&actor.id) {
            return Err("DATA_FORBIDDEN".into());
        }
        if Some(row.revision) != revision {
            return Err("CLINICAL_STALE".into());
        }
        Ok(Some(row))
    } else {
        if revision.is_some() {
            return Err("CLINICAL_INVALID".into());
        }
        Ok(None)
    }
}
fn course_link(
    db: &Connection,
    patient: &str,
    template: &Form,
    course_id: Option<&str>,
) -> Result<()> {
    if let Some(id) = course_id {
        text(id, 200, true)?;
        let row = record(db, "course", id)?;
        if row.patient_id != patient
            || !template
                .course
                .as_ref()
                .is_some_and(|c| c.forms.contains(&row.template_id))
        {
            return Err("CLINICAL_INVALID".into());
        }
        if row.status.as_deref() != Some("open") {
            return Err("CLINICAL_COURSE_CLOSED".into());
        }
    } else if template.course.as_ref().is_some_and(|c| c.required) {
        return Err("CLINICAL_INVALID".into());
    }
    Ok(())
}
fn audit_record(
    db: &Connection,
    actor: &SafeUser,
    action: &str,
    id: &str,
    patient: &str,
    form: &str,
) -> Result<()> {
    crate::audit_event(
        db,
        Some(&actor.id),
        action,
        "clinical_record",
        id,
        Some(&serde_json::json!({"patientId":patient,"formId":form}).to_string()),
    )
}
pub fn save_course(
    db: &mut Connection,
    cache: &Cache,
    id_value: Option<String>,
    expected: Option<i64>,
    input: CourseInput,
) -> Result<String> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let actor = clinician(&tx, cache)?;
    active(&tx, &input.template_id)?;
    patient(&tx, &input.patient_id)?;
    let template = form(&input.template_id)?;
    if template.kind != "course"
        || !matches!(input.status.as_str(), "open" | "closed")
        || !valid_date(&input.started_on)
        || input
            .ended_on
            .as_ref()
            .is_some_and(|d| !valid_date(d) || d < &input.started_on)
    {
        return Err("CLINICAL_INVALID".into());
    }
    let old = existing(
        &tx,
        &actor,
        "course",
        id_value.as_deref(),
        expected,
        &input.patient_id,
        &input.template_id,
    )?;
    let old_json = old.as_ref().map(|r| r.values.to_string());
    let json = validate_values(
        template,
        &input.values_json,
        old_json.as_deref(),
        &specialties::current_selection(&tx)?,
        Some(&input.status),
        false,
    )?;
    let id_value = id_value.unwrap_or(id(&tx)?);
    let stamp = stamp(&tx)?;
    if old.is_some() {
        tx.execute("UPDATE clinical_courses SET values_json=?2,status=?3,started_on=?4,ended_on=?5,revision=revision+1,updated_at=?6 WHERE id=?1",params![id_value,json,input.status,input.started_on,input.ended_on,stamp]).map_err(unavailable)?;
    } else {
        tx.execute("INSERT INTO clinical_courses(id,patient_id,template_id,template_version,values_json,author_staff_user_id,created_at,updated_at,status,started_on,ended_on) VALUES (?1,?2,?3,?4,?5,?6,?7,?7,?8,?9,?10)",params![id_value,input.patient_id,input.template_id,template.version,json,actor.id,stamp,input.status,input.started_on,input.ended_on]).map_err(unavailable)?;
    }
    audit_record(
        &tx,
        &actor,
        if old.is_some() {
            "clinical.course.update"
        } else {
            "clinical.course.create"
        },
        &id_value,
        &input.patient_id,
        &input.template_id,
    )?;
    tx.commit().map_err(unavailable)?;
    Ok(id_value)
}
pub fn save_entry(
    db: &mut Connection,
    cache: &Cache,
    id_value: Option<String>,
    expected: Option<i64>,
    input: EntryInput,
) -> Result<String> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let actor = clinician(&tx, cache)?;
    active(&tx, &input.template_id)?;
    patient(&tx, &input.patient_id)?;
    let template = form(&input.template_id)?;
    if template.kind != "entry" || !valid_instant(&input.recorded_at) {
        return Err("CLINICAL_INVALID".into());
    }
    // As with measurements: a mistyped future date would stay the latest state.
    // An unchanged stored time is not refused if the computer clock moved back.
    let future: bool = tx
        .query_row(
            "SELECT ?1>strftime('%Y-%m-%dT%H:%M:%fZ','now','+5 minutes')",
            [&input.recorded_at],
            |r| r.get(0),
        )
        .map_err(unavailable)?;
    let old = existing(
        &tx,
        &actor,
        "entry",
        id_value.as_deref(),
        expected,
        &input.patient_id,
        &input.template_id,
    )?;
    if future
        && old.as_ref().and_then(|r| r.recorded_at.as_deref()) != Some(input.recorded_at.as_str())
    {
        return Err("CLINICAL_INVALID".into());
    }
    if let Some(previous) = &old {
        course_link(
            &tx,
            &input.patient_id,
            template,
            previous.course_id.as_deref(),
        )?;
    }
    course_link(&tx, &input.patient_id, template, input.course_id.as_deref())?;
    if let Some(id) = &input.appointment_id {
        text(id, 200, true)?;
        if !tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM appointments WHERE id=?1 AND patient_id=?2)",
                params![id, input.patient_id],
                |r| r.get::<_, bool>(0),
            )
            .map_err(unavailable)?
        {
            return Err("CLINICAL_INVALID".into());
        }
    }
    if old.is_some() && input.measurement.is_some() {
        return Err("CLINICAL_INVALID".into());
    }
    // Measurements are optional. A visit may record only its measurements, and such
    // a visit stays correctable because its values live in the measurement row.
    let allow_empty = match &old {
        Some(row) => !row.values.as_object().is_some_and(has_content),
        None => input.measurement.is_some(),
    };
    let old_json = old.as_ref().map(|r| r.values.to_string());
    let json = validate_values(
        template,
        &input.values_json,
        old_json.as_deref(),
        &specialties::current_selection(&tx)?,
        None,
        allow_empty,
    )?;
    let id_value = id_value.unwrap_or(id(&tx)?);
    let stamp = stamp(&tx)?;
    if old.is_some() {
        tx.execute("UPDATE clinical_entries SET values_json=?2,recorded_at=?3,course_id=?4,appointment_id=?5,revision=revision+1,updated_at=?6 WHERE id=?1",params![id_value,json,input.recorded_at,input.course_id,input.appointment_id,stamp]).map_err(unavailable)?;
    } else {
        tx.execute("INSERT INTO clinical_entries(id,patient_id,template_id,template_version,values_json,author_staff_user_id,created_at,updated_at,recorded_at,course_id,appointment_id) VALUES (?1,?2,?3,?4,?5,?6,?7,?7,?8,?9,?10)",params![id_value,input.patient_id,input.template_id,template.version,json,actor.id,stamp,input.recorded_at,input.course_id,input.appointment_id]).map_err(unavailable)?;
    }
    if let Some(measurement) = input.measurement {
        if template.measurements.is_empty()
            || measurement.measured_at != input.recorded_at
            || super::medical::measurement_values(&measurement)
                .keys()
                .any(|key| !template.measurements.contains(key))
        {
            return Err("CLINICAL_INVALID".into());
        }
        super::medical::save_measurement_in_transaction(
            &tx,
            &actor,
            &input.patient_id,
            None,
            None,
            measurement,
        )?;
    }
    audit_record(
        &tx,
        &actor,
        if old.is_some() {
            "clinical.entry.update"
        } else {
            "clinical.entry.create"
        },
        &id_value,
        &input.patient_id,
        &input.template_id,
    )?;
    tx.commit().map_err(unavailable)?;
    Ok(id_value)
}
pub fn delete(
    db: &mut Connection,
    cache: &Cache,
    kind: &str,
    id_value: &str,
    expected: i64,
    confirmation: &str,
) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let actor = clinician(&tx, cache)?;
    text(id_value, 200, true)?;
    let row = record(&tx, kind, id_value)?;
    active(&tx, &row.template_id)?;
    patient(&tx, &row.patient_id)?;
    if actor.role != "admin" && row.author_staff_user_id.as_deref() != Some(&actor.id) {
        return Err("DATA_FORBIDDEN".into());
    }
    if row.revision != expected {
        return Err("CLINICAL_STALE".into());
    }
    if confirmation != "DELETE" {
        return Err("CLINICAL_CONFIRMATION".into());
    }
    if kind == "course" {
        if tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM clinical_entries WHERE course_id=?1)",
                [id_value],
                |r| r.get::<_, bool>(0),
            )
            .map_err(unavailable)?
        {
            return Err("CLINICAL_COURSE_HAS_ENTRIES".into());
        }
    } else {
        course_link(
            &tx,
            &row.patient_id,
            form(&row.template_id)?,
            row.course_id.as_deref(),
        )?;
    }
    tx.execute(
        if kind == "course" {
            "DELETE FROM clinical_courses WHERE id=?1"
        } else {
            "DELETE FROM clinical_entries WHERE id=?1"
        },
        [id_value],
    )
    .map_err(unavailable)?;
    audit_record(
        &tx,
        &actor,
        "clinical.delete",
        id_value,
        &row.patient_id,
        &row.template_id,
    )?;
    tx.commit().map_err(unavailable)
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub records: Vec<Record>,
    pub open_courses: Vec<Record>,
    pub next_offset: Option<i64>,
    pub active_forms: Vec<String>,
    pub selection: specialties::Selection,
    pub related_courses: Vec<Record>,
    pub eye_trend: Vec<EyePoint>,
    pub tooth_latest: Vec<Record>,
}
#[derive(Serialize, Debug)]
pub struct EyePoint {
    pub at: String,
    pub right: Option<f64>,
    pub left: Option<f64>,
}
pub fn list(
    db: &mut Connection,
    cache: &Cache,
    patient_id: &str,
    scope: &str,
    offset: i64,
    limit: i64,
) -> Result<Page> {
    list_filtered(db, cache, patient_id, scope, offset, limit, None, None)
}
pub fn list_filtered(
    db: &mut Connection,
    cache: &Cache,
    patient_id: &str,
    scope: &str,
    offset: i64,
    limit: i64,
    form_id: Option<&str>,
    tooth: Option<&str>,
) -> Result<Page> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let actor = clinician(&tx, cache)?;
    patient(&tx, patient_id)?;
    if !matches!(scope, "active" | "earlier" | "all") || offset < 0 || !(1..=100).contains(&limit) {
        return Err("CLINICAL_INVALID".into());
    }
    if let Some(id) = form_id {
        form(id)?;
    }
    if let Some(tooth) = tooth {
        if form_id != Some("tooth_record")
            || !form("tooth_record")?
                .fields
                .iter()
                .find(|f| f.key == "tooth")
                .and_then(|f| f.choices.as_ref())
                .is_some_and(|choices| choices.iter().any(|c| c.value == tooth))
        {
            return Err("CLINICAL_INVALID".into());
        }
    }
    let active = specialties::active_forms(&tx)?;
    let active_json = serde_json::to_string(&active).map_err(|_| "CLINICAL_INVALID")?;
    let filter = if scope == "all" {
        "1"
    } else if scope == "active" {
        "c.template_id IN (SELECT value FROM json_each(?2))"
    } else {
        "c.template_id NOT IN (SELECT value FROM json_each(?2))"
    };
    let query=format!("SELECT * FROM (SELECT {COURSE_COLUMNS},c.started_on AS sort_date FROM clinical_courses c LEFT JOIN staff_users u ON u.id=c.author_staff_user_id WHERE c.patient_id=?1 AND {filter} UNION ALL SELECT {ENTRY_COLUMNS},c.recorded_at AS sort_date FROM clinical_entries c LEFT JOIN staff_users u ON u.id=c.author_staff_user_id WHERE c.patient_id=?1 AND {filter}) ORDER BY sort_date DESC,created_at DESC,id DESC LIMIT ?3 OFFSET ?4");
    // ?2 is bound even for 'all'; keep it referenced to preserve a stable parameter contract.
    let query = if scope == "all" {
        query.replace(
            "WHERE c.patient_id=?1 AND 1",
            "WHERE c.patient_id=?1 AND (?2 IS NOT NULL)",
        )
    } else {
        query
    };
    let query=query.replace("WHERE c.patient_id=?1 AND", "WHERE c.patient_id=?1 AND (?5 IS NULL OR c.template_id=?5) AND (?6 IS NULL OR json_extract(c.values_json,'$.tooth')=?6) AND");
    let mut records = collect(
        &tx,
        &query,
        params![patient_id, active_json, limit + 1, offset, form_id, tooth],
        map,
    )?;
    let next_offset = if records.len() > limit as usize {
        records.pop();
        Some(offset + limit)
    } else {
        None
    };
    let mut open_courses=collect(&tx,&format!("SELECT {COURSE_COLUMNS} FROM clinical_courses c LEFT JOIN staff_users u ON u.id=c.author_staff_user_id WHERE c.patient_id=?1 AND c.status='open' AND c.template_id IN (SELECT value FROM json_each(?2)) ORDER BY c.started_on DESC,c.id"),params![patient_id,active_json],map)?;
    for r in records.iter_mut().chain(open_courses.iter_mut()) {
        r.editable = active.contains(&r.template_id)
            && (actor.role == "admin" || r.author_staff_user_id.as_deref() == Some(&actor.id));
        if let Some(course) = &r.course_id {
            r.editable &= record(&tx, "course", course)?.status.as_deref() == Some("open");
        }
        if r.kind == "course" {
            let counts:Vec<(String,i64)>=collect(&tx,"SELECT template_id,count(*) FROM clinical_entries WHERE course_id=?1 GROUP BY template_id",[&r.id],|r|Ok((r.get(0)?,r.get(1)?)))?;
            r.entry_counts = counts.into_iter().collect();
        }
    }
    let selection = specialties::current_selection(&tx)?;
    let course_ids: BTreeSet<_> = records
        .iter()
        .filter_map(|r| r.course_id.as_deref())
        .collect();
    let related_courses = course_ids
        .into_iter()
        .map(|id| record(&tx, "course", id))
        .collect::<Result<Vec<_>>>()?;
    let eye_trend=collect(&tx,"SELECT recorded_at,json_extract(values_json,'$.iopMmHgRight'),json_extract(values_json,'$.iopMmHgLeft') FROM clinical_entries WHERE patient_id=?1 AND template_id='eye_examination' ORDER BY recorded_at,id",[patient_id],|r|Ok(EyePoint{at:r.get(0)?,right:r.get(1)?,left:r.get(2)?}))?;
    let tooth_latest=collect(&tx,&format!("SELECT * FROM (SELECT {ENTRY_COLUMNS},row_number() OVER (PARTITION BY json_extract(c.values_json,'$.tooth') ORDER BY c.recorded_at DESC,c.created_at DESC,c.id DESC) AS tooth_rank FROM clinical_entries c LEFT JOIN staff_users u ON u.id=c.author_staff_user_id WHERE c.patient_id=?1 AND c.template_id='tooth_record') WHERE tooth_rank=1"),[patient_id],map)?;
    tx.commit().map_err(unavailable)?;
    Ok(Page {
        records,
        open_courses,
        next_offset,
        active_forms: active,
        selection,
        related_courses,
        eye_trend,
        tooth_latest,
    })
}
#[tauri::command]
pub fn clinical_records_list(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    patient_id: String,
    scope: String,
    offset: i64,
    limit: i64,
    form_id: Option<String>,
    tooth: Option<String>,
) -> Result<Page> {
    list_filtered(
        &mut crate::open_db(&app)?,
        &state.0,
        &patient_id,
        &scope,
        offset,
        limit,
        form_id.as_deref(),
        tooth.as_deref(),
    )
}
#[tauri::command]
pub fn clinical_course_save(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    id: Option<String>,
    expected_revision: Option<i64>,
    input: CourseInput,
) -> Result<String> {
    save_course(
        &mut crate::open_db(&app)?,
        &state.0,
        id,
        expected_revision,
        input,
    )
}
#[tauri::command]
pub fn clinical_entry_save(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    id: Option<String>,
    expected_revision: Option<i64>,
    input: EntryInput,
) -> Result<String> {
    save_entry(
        &mut crate::open_db(&app)?,
        &state.0,
        id,
        expected_revision,
        input,
    )
}
#[tauri::command]
pub fn clinical_course_delete(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    id: String,
    expected_revision: i64,
    confirmation: String,
) -> Result<()> {
    delete(
        &mut crate::open_db(&app)?,
        &state.0,
        "course",
        &id,
        expected_revision,
        &confirmation,
    )
}
#[tauri::command]
pub fn clinical_entry_delete(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    id: String,
    expected_revision: i64,
    confirmation: String,
) -> Result<()> {
    delete(
        &mut crate::open_db(&app)?,
        &state.0,
        "entry",
        &id,
        expected_revision,
        &confirmation,
    )
}
#[cfg(test)]
mod compatibility_tests;
#[cfg(test)]
mod tests;
