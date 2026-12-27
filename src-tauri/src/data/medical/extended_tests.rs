use super::tests::{measurement, setup};
use super::*;
use sha2::{Digest, Sha384};
fn select(db: &mut Connection, cache: &Cache, id: &str) {
    let revision = super::super::specialties::get(db, cache).unwrap().revision;
    super::super::specialties::save(
        db,
        cache,
        super::super::specialties::SelectionInput {
            primary: id.into(),
            additional: vec![],
        },
        revision,
    )
    .unwrap();
}
fn empty() -> MeasurementInput {
    MeasurementInput {
        extra: Default::default(),
        measured_at: "2026-01-01T00:00:00.123Z".into(),
        systolic: None,
        diastolic: None,
        weight_kg: None,
        height_cm: None,
        temperature_c: None,
        pulse: None,
        glucose_mg_dl: None,
    }
}
#[test]
fn extended_only_rows_validate_each_catalogue_boundary_and_reject_unknown_or_base_extra_keys() {
    for field in &super::super::specialties::catalogue().unwrap().measurements {
        if BASE_FIELDS.contains(&field.key.as_str()) {
            continue;
        }
        let mut input = empty();
        input.extra.insert(field.key.clone(), field.max);
        validate_measurement(&input).unwrap();
        input.extra.insert(field.key.clone(), field.max + 1.0);
        assert!(validate_measurement(&input).is_err());
        input.extra.insert(field.key.clone(), f64::NAN);
        assert!(validate_measurement(&input).is_err());
        input.extra.insert(field.key.clone(), field.min);
        assert_eq!(validate_measurement(&input).is_ok(), !field.exclusive_min);
    }
    for key in ["unknown", "weightKg", "bmi", "waistHipRatio"] {
        let mut input = empty();
        input.extra.insert(key.into(), 50.0);
        assert!(validate_measurement(&input).is_err());
    }
    let (mut db, cache) = setup();
    select(&mut db, &cache, "pediatrics");
    let mut input = empty();
    input.extra.insert("headCircumferenceCm".into(), 40.0);
    save_measurement(&mut db, &cache, "patient".into(), None, None, input).unwrap();
    let m = load(&db, &cache, "patient".into())
        .unwrap()
        .measurements
        .remove(0);
    assert_eq!(m.input.extra["headCircumferenceCm"], 40.0);
    assert!(m.input.weight_kg.is_none());
    assert!(db
        .execute("UPDATE patient_measurements SET extra_json='[]'", [])
        .is_err());
}
#[test]
fn correcting_omitted_hidden_base_and_extra_values_preserves_them_and_authorship() {
    let (mut db, cache) = setup();
    select(&mut db, &cache, "nutrition");
    let mut input = measurement();
    input.extra.insert("waistCm".into(), 90.125);
    input.extra.insert("hipCm".into(), 100.0);
    save_measurement(&mut db, &cache, "patient".into(), None, None, input).unwrap();
    let old = load(&db, &cache, "patient".into())
        .unwrap()
        .measurements
        .remove(0);
    select(&mut db, &cache, "dental");
    let mut correction = empty();
    correction.measured_at = old.input.measured_at.clone();
    correction.pulse = Some(61.0);
    save_measurement(
        &mut db,
        &cache,
        "patient".into(),
        Some(old.id.clone()),
        Some(old.revision),
        correction,
    )
    .unwrap();
    let m = load(&db, &cache, "patient".into())
        .unwrap()
        .measurements
        .remove(0);
    assert_eq!(m.input.weight_kg, old.input.weight_kg);
    assert_eq!(m.input.height_cm, old.input.height_cm);
    assert_eq!(m.input.extra, old.input.extra);
    assert_eq!(m.author_staff_user_id, old.author_staff_user_id);
    assert_eq!(m.input.measured_at, old.input.measured_at);
    assert_eq!(m.revision, old.revision + 1);
}
#[test]
fn new_measurements_recheck_current_selection_after_dialog_and_union_offers_follow_catalogue() {
    let (mut db, cache) = setup();
    select(&mut db, &cache, "nutrition");
    let typed = measurement();
    select(&mut db, &cache, "dental");
    assert_eq!(
        save_measurement(&mut db, &cache, "patient".into(), None, None, typed).unwrap_err(),
        "CLINICAL_FORM_INACTIVE"
    );
    assert!(load(&db, &cache, "patient".into())
        .unwrap()
        .measurements
        .is_empty());
    let mut shared = empty();
    shared.systolic = Some(120.0);
    shared.diastolic = Some(80.0);
    save_measurement(&mut db, &cache, "patient".into(), None, None, shared).unwrap();
    let revision = super::super::specialties::get(&db, &cache)
        .unwrap()
        .revision;
    super::super::specialties::save(
        &mut db,
        &cache,
        super::super::specialties::SelectionInput {
            primary: "dental".into(),
            additional: vec!["nutrition".into()],
        },
        revision,
    )
    .unwrap();
    let fields = load(&db, &cache, "patient".into()).unwrap().offered_fields;
    let wanted: Vec<_> = super::super::specialties::catalogue()
        .unwrap()
        .measurements
        .iter()
        .filter(|f| fields.contains(&f.key))
        .map(|f| f.key.clone())
        .collect();
    assert_eq!(wanted, fields);
    assert!(fields.contains(&"waistCm".into()));
    assert!(!fields.contains(&"temperatureC".into()));
}
#[test]
fn extended_row_and_audit_roll_back_together_and_reception_never_reads_values_or_offerings() {
    let (mut db, cache) = setup();
    select(&mut db, &cache, "internal");
    let mut input = empty();
    input.extra.insert("waistCm".into(), 90.0);
    db.execute_batch("CREATE TRIGGER fail_extended BEFORE INSERT ON audit_log WHEN NEW.action='medical.measurement.create' BEGIN SELECT RAISE(ABORT,'forced'); END").unwrap();
    assert!(
        save_measurement(&mut db, &cache, "patient".into(), None, None, input.clone()).is_err()
    );
    assert!(load(&db, &cache, "patient".into())
        .unwrap()
        .measurements
        .is_empty());
    db.execute_batch(
        "DROP TRIGGER fail_extended;UPDATE staff_users SET role='receptionist' WHERE id='admin'",
    )
    .unwrap();
    assert_eq!(
        load(&db, &cache, "patient".into()).unwrap_err(),
        "DATA_FORBIDDEN"
    );
    assert_eq!(
        save_measurement(&mut db, &cache, "patient".into(), None, None, input).unwrap_err(),
        "DATA_FORBIDDEN"
    );
}
#[test]
fn migration_twelve_copies_every_original_value_and_rebuild_is_atomic_then_retryable() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::configure(&db).unwrap();
    db.execute_batch(crate::database::HISTORY).unwrap();
    for (i, (description, sql)) in crate::database::MIGRATIONS.iter().take(11).enumerate() {
        db.execute_batch(sql).unwrap();
        db.execute("INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES (?1,?2,1,?3,0)",params![i+1,description,Sha384::digest(sql.replace("\r\n","\n").as_bytes()).to_vec()]).unwrap();
    }
    db.execute_batch("INSERT INTO clinic_settings(id,clinic_name,created_at,updated_at) VALUES ('default','Preserved','old','old');INSERT INTO staff_users(id,username,display_name,role,created_at,updated_at) VALUES ('a','a','A','doctor','old','old');INSERT INTO patients(id,full_name,created_at,updated_at) VALUES ('p','P','old','old');INSERT INTO patient_measurements VALUES ('m','p','a','2024-11-03T06:30:15.123Z',120.25,80.125,72.125,180.5,36.75,0.0,4321.125,17,'original','unchanged');").unwrap();
    fn snapshot(db: &Connection) -> Vec<rusqlite::types::Value> {
        db.query_row("SELECT id,patient_id,author_staff_user_id,measured_at,systolic,diastolic,weight_kg,height_cm,temperature_c,pulse,glucose_mg_dl,revision,created_at,updated_at FROM patient_measurements",[],|r|(0..14).map(|i|r.get(i)).collect()).unwrap()
    }
    let before = snapshot(&db);
    db.execute_batch("CREATE TRIGGER interrupt_twelve BEFORE INSERT ON _sqlx_migrations WHEN NEW.version=12 BEGIN SELECT RAISE(ABORT,'forced'); END").unwrap();
    assert!(crate::database::initialize(&mut db).is_err());
    assert_eq!(snapshot(&db), before);
    assert!(!crate::sqlite_column_exists(&db, "patient_measurements", "extra_json").unwrap());
    db.execute_batch("DROP TRIGGER interrupt_twelve").unwrap();
    crate::database::initialize(&mut db).unwrap();
    assert_eq!(snapshot(&db), before);
    assert_eq!(
        db.query_row("SELECT extra_json FROM patient_measurements", [], |r| {
            r.get::<_, String>(0)
        })
        .unwrap(),
        "{}"
    );
    assert!(db
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE name='idx_measurements_patient_date'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .is_ok());
}
