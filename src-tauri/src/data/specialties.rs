//! Clinic selection. The embedded catalogue is also imported by TypeScript.
use super::*;
use rusqlite::{params, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, sync::OnceLock};

pub const CATALOGUE_JSON: &str = include_str!("../../../src/features/specialties/catalogue.json");

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Choice {
    pub value: String,
    pub label: String,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Field {
    pub key: String,
    pub label: String,
    pub r#type: String,
    pub required: bool,
    pub retired: bool,
    pub unit: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub exclusive_min: Option<bool>,
    pub max_length: Option<usize>,
    pub max_rows: Option<usize>,
    pub default: Option<f64>,
    pub choices: Option<Vec<Choice>>,
    pub fields: Option<Vec<Field>>,
    pub specialties: Option<Vec<String>>,
    pub when_closed: Option<bool>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CourseLink {
    pub forms: Vec<String>,
    pub required: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Form {
    pub id: String,
    pub label: String,
    pub version: i64,
    pub kind: String,
    pub fields: Vec<Field>,
    pub measurements: Vec<String>,
    pub course: Option<CourseLink>,
    pub rules: Vec<String>,
    pub suggestions:
        Option<std::collections::BTreeMap<String, std::collections::BTreeMap<String, Vec<String>>>>,
    pub specialty_labels: Option<std::collections::BTreeMap<String, String>>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Measurement {
    pub key: String,
    pub label: String,
    pub unit: String,
    pub min: f64,
    pub max: f64,
    pub exclusive_min: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Specialty {
    pub id: String,
    pub label: String,
    pub forms: Vec<String>,
    pub measurements: Vec<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalogue {
    pub version: i64,
    pub specialties: Vec<Specialty>,
    pub measurements: Vec<Measurement>,
    pub forms: Vec<Form>,
}
pub fn catalogue() -> Result<&'static Catalogue> {
    static VALUE: OnceLock<std::result::Result<Catalogue, String>> = OnceLock::new();
    VALUE
        .get_or_init(|| serde_json::from_str(CATALOGUE_JSON).map_err(|_| "DATA_UNAVAILABLE".into()))
        .as_ref()
        .map_err(Clone::clone)
}
pub fn known(id: &str) -> Result<bool> {
    Ok(catalogue()?.specialties.iter().any(|item| item.id == id))
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SelectionInput {
    pub primary: String,
    pub additional: Vec<String>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    pub primary: String,
    pub additional: Vec<String>,
    pub revision: i64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HiddenForm {
    pub form_id: String,
    pub record_count: i64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub revision: i64,
    pub added: Vec<String>,
    pub hidden: Vec<HiddenForm>,
    pub added_measurements: Vec<String>,
    pub hidden_measurements: Vec<String>,
}
fn validate(input: &SelectionInput) -> Result<()> {
    if input.additional.len() > 5 {
        return Err("SPECIALTY_INVALID".into());
    }
    let mut ids = BTreeSet::new();
    for id in std::iter::once(&input.primary).chain(&input.additional) {
        if !ids.insert(id) || !known(id)? {
            return Err("SPECIALTY_INVALID".into());
        }
    }
    Ok(())
}
fn selected(db: &Connection) -> Result<Selection> {
    let revision = db
        .query_row(
            "SELECT specialties_revision FROM clinic_settings WHERE id='default'",
            [],
            |r| r.get(0),
        )
        .map_err(unavailable)?;
    let rows: Vec<(String, bool, i64)> = collect(
        db,
        "SELECT specialty_id,is_primary,position FROM clinic_specialties ORDER BY position",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    // Fail closed for damaged/directly edited selections; never guess a fallback.
    if rows.is_empty()
        || rows.len() > 6
        || rows
            .iter()
            .enumerate()
            .any(|(i, r)| r.1 != (i == 0) || r.2 != i as i64)
    {
        return Err("SPECIALTY_INVALID".into());
    }
    let input = SelectionInput {
        primary: rows[0].0.clone(),
        additional: rows.iter().skip(1).map(|r| r.0.clone()).collect(),
    };
    validate(&input)?;
    Ok(Selection {
        primary: input.primary,
        additional: input.additional,
        revision,
    })
}
pub fn active_measurements(db: &Connection) -> Result<Vec<String>> {
    let s = selected(db)?;
    union(
        &SelectionInput {
            primary: s.primary,
            additional: s.additional,
        },
        true,
    )
}
pub fn current_selection(db: &Connection) -> Result<Selection> {
    selected(db)
}
pub fn active_forms(db: &Connection) -> Result<Vec<String>> {
    let s = selected(db)?;
    union(
        &SelectionInput {
            primary: s.primary,
            additional: s.additional,
        },
        false,
    )
}
pub fn get(db: &Connection, cache: &Cache) -> Result<Selection> {
    signed_in(db, cache)?;
    selected(db)
}
fn union(input: &SelectionInput, measurements: bool) -> Result<Vec<String>> {
    let catalogue = catalogue()?;
    let mut ids = BTreeSet::new();
    for s in &catalogue.specialties {
        if s.id == input.primary || input.additional.contains(&s.id) {
            ids.extend(if measurements {
                &s.measurements
            } else {
                &s.forms
            });
        }
    }
    // The canonical order comes from the catalogue, independent of selection order.
    Ok(if measurements {
        catalogue
            .measurements
            .iter()
            .filter(|m| ids.contains(&m.key))
            .map(|m| m.key.clone())
            .collect()
    } else {
        catalogue
            .forms
            .iter()
            .filter(|f| ids.contains(&f.id))
            .map(|f| f.id.clone())
            .collect()
    })
}
fn assert_revision(current: &Selection, expected: i64) -> Result<()> {
    if current.revision != expected {
        return Err("SPECIALTY_STALE".into());
    }
    Ok(())
}
pub fn preview(
    db: &mut Connection,
    cache: &Cache,
    input: SelectionInput,
    expected: i64,
) -> Result<Preview> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    admin(&tx, cache)?;
    validate(&input)?;
    let current = selected(&tx)?;
    assert_revision(&current, expected)?;
    let before = SelectionInput {
        primary: current.primary,
        additional: current.additional,
    };
    let old = union(&before, false)?;
    let next = union(&input, false)?;
    let mut hidden = vec![];
    for form in old.iter().filter(|id| !next.contains(id)) {
        let mut count = 0;
        // Before schema 13 there are no clinical records. Once present, count only
        // IDs of hidden forms; no clinical values ever cross this admin-only API.
        for table in ["clinical_courses", "clinical_entries"] {
            if crate::sqlite_table_exists(&tx, table)? {
                count += tx
                    .query_row(
                        &format!("SELECT count(*) FROM {table} WHERE template_id=?1"),
                        [form],
                        |r| r.get::<_, i64>(0),
                    )
                    .map_err(unavailable)?;
            }
        }
        hidden.push(HiddenForm {
            form_id: form.clone(),
            record_count: count,
        });
    }
    let old_m = union(&before, true)?;
    let next_m = union(&input, true)?;
    let result = Preview {
        revision: current.revision,
        added: next.into_iter().filter(|id| !old.contains(id)).collect(),
        hidden,
        added_measurements: next_m
            .iter()
            .filter(|id| !old_m.contains(id))
            .cloned()
            .collect(),
        hidden_measurements: old_m
            .into_iter()
            .filter(|id| !next_m.contains(id))
            .collect(),
    };
    tx.commit().map_err(unavailable)?;
    Ok(result)
}
fn replace(db: &Connection, input: &SelectionInput) -> Result<()> {
    db.execute("DELETE FROM clinic_specialties", [])
        .map_err(unavailable)?;
    for (position, id) in std::iter::once(&input.primary)
        .chain(&input.additional)
        .enumerate()
    {
        db.execute(
            "INSERT INTO clinic_specialties(specialty_id,is_primary,position) VALUES (?1,?2,?3)",
            params![id, position == 0, position as i64],
        )
        .map_err(unavailable)?;
    }
    Ok(())
}
// Called only inside bootstrap's IMMEDIATE transaction, alongside the first user.
pub fn bootstrap(db: &Connection, primary: &str) -> Result<()> {
    let input = SelectionInput {
        primary: primary.into(),
        additional: vec![],
    };
    validate(&input)?;
    replace(db, &input)
}
pub fn save(
    db: &mut Connection,
    cache: &Cache,
    input: SelectionInput,
    expected: i64,
) -> Result<Selection> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let actor = admin(&tx, cache)?;
    validate(&input)?;
    let current = selected(&tx)?;
    assert_revision(&current, expected)?;
    replace(&tx, &input)?;
    tx.execute("UPDATE clinic_settings SET specialties_revision=specialties_revision+1 WHERE id='default' AND specialties_revision=?1", [expected]).map_err(unavailable)?;
    let details = serde_json::to_string(&input).map_err(|_| "DATA_UNAVAILABLE")?;
    crate::audit_event(
        &tx,
        Some(&actor.id),
        "specialties.save",
        "clinic_settings",
        "default",
        Some(&details),
    )?;
    let result = selected(&tx)?;
    tx.commit().map_err(unavailable)?;
    Ok(result)
}

#[tauri::command]
pub fn specialties_get(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
) -> Result<Selection> {
    get(&crate::open_db(&app)?, &state.0)
}
#[tauri::command]
pub fn specialties_preview(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    input: SelectionInput,
    expected_revision: i64,
) -> Result<Preview> {
    preview(
        &mut crate::open_db(&app)?,
        &state.0,
        input,
        expected_revision,
    )
}
#[tauri::command]
pub fn specialties_save(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    input: SelectionInput,
    expected_revision: i64,
) -> Result<Selection> {
    save(
        &mut crate::open_db(&app)?,
        &state.0,
        input,
        expected_revision,
    )
}

#[cfg(test)]
mod tests;
