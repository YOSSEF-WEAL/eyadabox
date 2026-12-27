use super::*;
use sha2::{Digest, Sha384};
fn seed(db: &Connection) {
    db.execute_batch("INSERT INTO staff_users(id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES ('admin','admin','hash','Admin','admin',1,'0','0'),('a','doctor-a','hash','Doctor A','doctor',1,'0','0'),('b','doctor-b','hash','Doctor B','doctor',1,'0','0');INSERT INTO auth_sessions VALUES ('local','admin',9999999999,'0');INSERT INTO patients(id,full_name,notes,created_at,updated_at) VALUES ('patient','Patient','GENERAL_ONLY','0','0');INSERT INTO practitioners(id,display_name,created_at,updated_at) VALUES ('p','Practitioner','0','0');INSERT INTO practitioner_time_off(id,practitioner_id,first_date,last_date,created_at,updated_at) VALUES ('off','p','2026-08-01','2026-08-01','0','0');").unwrap();
}
pub(super) fn setup() -> (Connection, Cache) {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::initialize(&mut db).unwrap();
    seed(&db);
    (db, Mutex::new(None))
}
fn profile() -> ProfileInput {
    ProfileInput {
        allergy_state: "recorded".into(),
        allergies: vec!["MEDICAL_ALLERGY_SECRET".into()],
        chronic_conditions: "MEDICAL_CONDITION_SECRET".into(),
        current_medications: "MEDICAL_MEDICATION_SECRET".into(),
    }
}
pub(super) fn measurement() -> MeasurementInput {
    MeasurementInput {
        extra: Default::default(),
        measured_at: "2026-07-10T10:00:00.000Z".into(),
        systolic: None,
        diastolic: None,
        weight_kg: Some(72.0),
        height_cm: Some(180.0),
        temperature_c: None,
        pulse: None,
        glucose_mg_dl: Some(4321.125),
    }
}
fn session(db: &Connection, id: &str) {
    db.execute("UPDATE auth_sessions SET staff_user_id=?1", [id])
        .unwrap();
}
fn fill(db: &mut Connection, cache: &Cache) {
    save_profile(db, cache, "patient".into(), 0, profile()).unwrap();
    save_measurement(db, cache, "patient".into(), None, None, measurement()).unwrap();
}
#[test]
fn doctor_admin_access_receptionist_refusal_and_every_session_revocation() {
    let (mut db, cache) = setup();
    fill(&mut db, &cache);
    let row = load(&db, &cache, "patient".into())
        .unwrap()
        .measurements
        .remove(0);
    session(&db, "a");
    load(&db, &cache, "patient".into()).unwrap();
    save_profile(&mut db, &cache, "patient".into(), 1, profile()).unwrap();
    save_measurement(&mut db, &cache, "patient".into(), None, None, measurement()).unwrap();
    db.execute(
        "UPDATE staff_users SET role='receptionist' WHERE id='a'",
        [],
    )
    .unwrap();
    assert_eq!(
        load(&db, &cache, "patient".into()).unwrap_err(),
        "DATA_FORBIDDEN"
    );
    assert_eq!(
        save_profile(&mut db, &cache, "patient".into(), 2, profile()).unwrap_err(),
        "DATA_FORBIDDEN"
    );
    assert_eq!(
        save_measurement(&mut db, &cache, "patient".into(), None, None, measurement()).unwrap_err(),
        "DATA_FORBIDDEN"
    );
    assert_eq!(
        delete_measurement(&mut db, &cache, row.id.clone(), row.revision).unwrap_err(),
        "DATA_FORBIDDEN"
    );
    for mutation in [
        "DELETE FROM auth_sessions",
        "UPDATE auth_sessions SET expires_at=1",
        "UPDATE staff_users SET is_active=0 WHERE id='admin'",
    ] {
        db.execute_batch("UPDATE staff_users SET is_active=1;INSERT OR REPLACE INTO auth_sessions VALUES ('local','admin',9999999999,'0');").unwrap();
        load(&db, &cache, "patient".into()).unwrap();
        db.execute_batch(mutation).unwrap();
        assert_eq!(
            load(&db, &cache, "patient".into()).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert_eq!(
            save_profile(&mut db, &cache, "patient".into(), 2, profile()).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert_eq!(
            save_measurement(&mut db, &cache, "patient".into(), None, None, measurement())
                .unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert_eq!(
            delete_measurement(&mut db, &cache, row.id.clone(), 1).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert!(cache.lock().unwrap().is_none());
    }
}
#[test]
fn three_allergy_states_are_distinct_and_invalid_combinations_never_save() {
    let (mut db, cache) = setup();
    assert_eq!(
        load(&db, &cache, "patient".into())
            .unwrap()
            .profile
            .input
            .allergy_state,
        "not_recorded"
    );
    let mut p = profile();
    p.allergy_state = "none_known".into();
    p.allergies.clear();
    save_profile(&mut db, &cache, "patient".into(), 0, p.clone()).unwrap();
    assert_eq!(
        load(&db, &cache, "patient".into())
            .unwrap()
            .profile
            .input
            .allergy_state,
        "none_known"
    );
    save_profile(&mut db, &cache, "patient".into(), 1, profile()).unwrap();
    assert_eq!(
        load(&db, &cache, "patient".into())
            .unwrap()
            .profile
            .input
            .allergies,
        vec!["MEDICAL_ALLERGY_SECRET"]
    );
    p.allergy_state = "not_recorded".into();
    save_profile(&mut db, &cache, "patient".into(), 2, p.clone()).unwrap();
    assert_eq!(
        load(&db, &cache, "patient".into())
            .unwrap()
            .profile
            .input
            .allergy_state,
        "not_recorded"
    );
    p.allergy_state = "recorded".into();
    assert_eq!(
        save_profile(&mut db, &cache, "patient".into(), 3, p).unwrap_err(),
        "MEDICAL_INVALID"
    );
    let mut invalid = profile();
    invalid.allergy_state = "none_known".into();
    assert_eq!(
        save_profile(&mut db, &cache, "patient".into(), 3, invalid).unwrap_err(),
        "MEDICAL_INVALID"
    );
    assert_eq!(
        save_profile(&mut db, &cache, "patient".into(), 1, profile()).unwrap_err(),
        "MEDICAL_STALE"
    );
}
#[test]
fn measurement_validation_requires_values_paired_pressure_and_finite_input_without_clinical_labels()
{
    let empty = MeasurementInput {
        extra: Default::default(),
        measured_at: "2026-07-10T10:00:00.000Z".into(),
        systolic: None,
        diastolic: None,
        weight_kg: None,
        height_cm: None,
        temperature_c: None,
        pulse: None,
        glucose_mg_dl: None,
    };
    assert_eq!(validate_measurement(&empty).unwrap_err(), "MEDICAL_INVALID");
    let mut i = empty.clone();
    i.systolic = Some(120.0);
    assert!(validate_measurement(&i).is_err());
    i.diastolic = Some(80.0);
    validate_measurement(&i).unwrap();
    i.diastolic = Some(121.0);
    assert!(validate_measurement(&i).is_err());
    for value in [f64::NAN, f64::INFINITY, -1.0, 0.0, 2001.0] {
        let mut i = empty.clone();
        i.weight_kg = Some(value);
        assert!(validate_measurement(&i).is_err());
    }
    let mut i = empty.clone();
    i.pulse = Some(0.0);
    validate_measurement(&i).unwrap();
    i.glucose_mg_dl = Some(0.0);
    validate_measurement(&i).unwrap();
    let mut json = serde_json::to_value(measurement()).unwrap();
    json["authorStaffUserId"] = serde_json::json!("admin");
    assert!(serde_json::from_value::<MeasurementInput>(json).is_err());
}
#[test]
fn measurements_cannot_be_dated_in_the_future() {
    let (mut db, cache) = setup();
    let at = |offset: &str| -> String {
        db.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now',?1)",
            [offset],
            |r| r.get(0),
        )
        .unwrap()
    };
    let (tomorrow, now) = (at("+1 day"), at("+0 days"));
    let mut input = measurement();
    input.measured_at = tomorrow;
    assert_eq!(
        save_measurement(&mut db, &cache, "patient".into(), None, None, input.clone()).unwrap_err(),
        "MEDICAL_INVALID"
    );
    input.measured_at = now;
    save_measurement(&mut db, &cache, "patient".into(), None, None, input).unwrap();
}
#[test]
fn only_author_or_admin_can_correct_delete_and_authorship_is_preserved() {
    let (mut db, cache) = setup();
    session(&db, "a");
    save_measurement(&mut db, &cache, "patient".into(), None, None, measurement()).unwrap();
    let row = load(&db, &cache, "patient".into())
        .unwrap()
        .measurements
        .remove(0);
    assert_eq!(row.author_staff_user_id.as_deref(), Some("a"));
    session(&db, "b");
    assert_eq!(
        save_measurement(
            &mut db,
            &cache,
            "patient".into(),
            Some(row.id.clone()),
            Some(1),
            measurement()
        )
        .unwrap_err(),
        "DATA_FORBIDDEN"
    );
    assert_eq!(
        delete_measurement(&mut db, &cache, row.id.clone(), 1).unwrap_err(),
        "DATA_FORBIDDEN"
    );
    session(&db, "admin");
    save_measurement(
        &mut db,
        &cache,
        "patient".into(),
        Some(row.id.clone()),
        Some(1),
        measurement(),
    )
    .unwrap();
    let corrected = load(&db, &cache, "patient".into())
        .unwrap()
        .measurements
        .remove(0);
    assert_eq!(corrected.author_staff_user_id.as_deref(), Some("a"));
    assert_eq!(corrected.revision, 2);
    session(&db, "a");
    assert_eq!(
        save_measurement(
            &mut db,
            &cache,
            "patient".into(),
            Some(row.id.clone()),
            Some(1),
            measurement()
        )
        .unwrap_err(),
        "MEDICAL_STALE"
    );
    save_measurement(
        &mut db,
        &cache,
        "patient".into(),
        Some(row.id.clone()),
        Some(2),
        measurement(),
    )
    .unwrap();
    delete_measurement(&mut db, &cache, row.id, 3).unwrap();
    assert!(load(&db, &cache, "patient".into())
        .unwrap()
        .measurements
        .is_empty());
}
#[test]
fn history_is_newest_first_and_audit_failure_rolls_back_all_mutations_without_values_in_audit() {
    let (mut db, cache) = setup();
    fill(&mut db, &cache);
    let mut newer = measurement();
    newer.measured_at = "2026-07-11T10:00:00.000Z".into();
    save_measurement(&mut db, &cache, "patient".into(), None, None, newer.clone()).unwrap();
    let before = load(&db, &cache, "patient".into()).unwrap();
    assert_eq!(before.measurements[0].input.measured_at, newer.measured_at);
    let details: Vec<String> = db
        .prepare("SELECT coalesce(details_json,'') FROM audit_log WHERE action LIKE 'medical.%'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    for json in details {
        assert!(!json.contains("SECRET"));
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(value
            .as_object()
            .unwrap()
            .keys()
            .all(|k| k == "patientId" || k == "count"));
    }
    db.execute_batch("CREATE TRIGGER fail_medical_audit BEFORE INSERT ON audit_log WHEN NEW.action LIKE 'medical.%' BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    assert!(save_profile(&mut db, &cache, "patient".into(), 1, profile()).is_err());
    assert!(
        save_measurement(&mut db, &cache, "patient".into(), None, None, measurement()).is_err()
    );
    let row = &before.measurements[0];
    assert!(save_measurement(
        &mut db,
        &cache,
        "patient".into(),
        Some(row.id.clone()),
        Some(row.revision),
        measurement()
    )
    .is_err());
    assert!(delete_measurement(&mut db, &cache, row.id.clone(), row.revision).is_err());
    assert_eq!(
        serde_json::to_string(&load(&db, &cache, "patient".into()).unwrap()).unwrap(),
        serde_json::to_string(&before).unwrap()
    );
    assert!(!crate::sqlite_column_exists(&db, "patient_measurements", "bmi").unwrap());
}
#[test]
fn medical_values_never_enter_receptionist_patient_appointment_queue_or_export_responses() {
    let (mut db, cache) = setup();
    fill(&mut db, &cache);
    let a = super::super::appointments::AppointmentInput {
        patient_id: "patient".into(),
        practitioner_id: "p".into(),
        starts_at: "2026-07-10T10:00:00.000Z".into(),
        ends_at: "2026-07-10T10:30:00.000Z".into(),
        status: "arrived".into(),
        reason: None,
        notes: None,
        time_off_acknowledgement: None,
    };
    super::super::appointments::save(&mut db, &cache, None, a).unwrap();
    db.execute(
        "UPDATE staff_users SET role='receptionist' WHERE id='admin'",
        [],
    )
    .unwrap();
    let patient = serde_json::to_string(
        &super::super::patients::find(&db, &cache, "patient".into()).unwrap(),
    )
    .unwrap();
    let appointments = serde_json::to_string(
        &super::super::appointments::by_patient(&db, &cache, "patient".into()).unwrap(),
    )
    .unwrap();
    let queue = serde_json::to_string(
        &super::super::queue::load(
            &db,
            &cache,
            "2026-07-10T00:00:00.000Z".into(),
            "2026-07-11T00:00:00.000Z".into(),
            None,
        )
        .unwrap(),
    )
    .unwrap();
    for json in [patient, appointments, queue] {
        assert!(!json.contains("MEDICAL_"));
        assert!(!json.contains("4321.125"));
        assert!(!json.contains("allergyState"));
        assert!(!json.contains("measurements"));
    }
    assert_eq!(
        load(&db, &cache, "patient".into()).unwrap_err(),
        "DATA_FORBIDDEN"
    );
    assert!(crate::clinic_csv(&db, &cache, "patients").is_err());
    db.execute("UPDATE staff_users SET role='admin' WHERE id='admin'", [])
        .unwrap();
    for kind in ["patients", "appointments"] {
        let csv = crate::clinic_csv(&db, &cache, kind).unwrap();
        assert!(!csv.contains("MEDICAL_"));
        assert!(!csv.contains("4321.125"));
    }
}
#[test]
fn every_cleanup_cascades_only_its_owned_medical_rows_and_rollback_leaves_no_orphans() {
    for action in ["appointments", "patients", "practitioners", "operational"] {
        let (mut db, cache) = setup();
        fill(&mut db, &cache);
        let a = super::super::appointments::AppointmentInput {
            patient_id: "patient".into(),
            practitioner_id: "p".into(),
            starts_at: "2026-07-10T10:00:00.000Z".into(),
            ends_at: "2026-07-10T10:30:00.000Z".into(),
            status: "arrived".into(),
            reason: None,
            notes: None,
            time_off_acknowledgement: None,
        };
        super::super::appointments::save(&mut db, &cache, None, a).unwrap();
        crate::delete_clinic_data_core(&mut db, &cache, action).unwrap();
        for table in ["patient_medical_profiles", "patient_measurements"] {
            assert_eq!(
                db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                    .get::<_, i64>(0))
                    .unwrap(),
                if matches!(action, "patients" | "operational") {
                    0
                } else {
                    1
                }
            );
        }
        assert_eq!(
            db.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r
                .get::<_, i64>(
                0
            ))
            .unwrap(),
            0
        );
    }
    let (mut db, cache) = setup();
    fill(&mut db, &cache);
    db.execute_batch("CREATE TRIGGER fail_profile_delete BEFORE DELETE ON patient_medical_profiles BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    assert!(crate::delete_clinic_data_core(&mut db, &cache, "patients").is_err());
    assert_eq!(
        load(&db, &cache, "patient".into())
            .unwrap()
            .measurements
            .len(),
        1
    );
}
#[test]
fn eighth_migration_is_atomic_then_retries_and_preserves_existing_records() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::configure(&db).unwrap();
    db.execute_batch(crate::database::HISTORY).unwrap();
    for (index, (description, sql)) in crate::database::MIGRATIONS.iter().take(7).enumerate() {
        db.execute_batch(sql).unwrap();
        db.execute("INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES (?1,?2,1,?3,0)",params![index+1,description,Sha384::digest(sql.as_bytes()).to_vec()]).unwrap();
    }
    seed(&db);
    db.execute_batch("CREATE TRIGGER interrupt_eight BEFORE INSERT ON _sqlx_migrations WHEN NEW.version=8 BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    assert_eq!(
        crate::database::initialize(&mut db).unwrap_err(),
        "DATABASE_MIGRATION_FAILED"
    );
    assert!(!crate::sqlite_table_exists(&db, "patient_medical_profiles").unwrap());
    assert!(!crate::sqlite_table_exists(&db, "patient_measurements").unwrap());
    assert_eq!(crate::database::check_history(&db).unwrap(), 7);
    db.execute_batch("DROP TRIGGER interrupt_eight").unwrap();
    crate::database::initialize(&mut db).unwrap();
    assert_eq!(
        load(&db, &Mutex::new(None), "patient".into())
            .unwrap()
            .profile
            .input
            .allergy_state,
        "not_recorded"
    );
}

#[test]
fn backup_restore_preserves_medical_data_and_current_schema_requires_both_tables() {
    let suffix = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let backup = std::env::temp_dir().join(format!("clinic-medical-test-{suffix}-backup.db"));
    let restored = std::env::temp_dir().join(format!("clinic-medical-test-{suffix}-restored.db"));
    struct Files(Vec<std::path::PathBuf>);
    impl Drop for Files {
        fn drop(&mut self) {
            for path in &self.0 {
                assert!(path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("clinic-medical-test-"));
                let _ = std::fs::remove_file(path);
                for suffix in ["-wal", "-shm"] {
                    let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
                }
            }
        }
    }
    let _files = Files(vec![backup.clone(), restored.clone()]);
    let (mut db, cache) = setup();
    fill(&mut db, &cache);
    super::super::specialties::save(
        &mut db,
        &cache,
        super::super::specialties::SelectionInput {
            primary: "nutrition".into(),
            additional: vec![],
        },
        1,
    )
    .unwrap();
    let mut extra = measurement();
    extra.extra.insert("waistCm".into(), 90.125);
    extra.extra.insert("hipCm".into(), 100.25);
    save_measurement(&mut db, &cache, "patient".into(), None, None, extra).unwrap();
    let expected = serde_json::to_string(&load(&db, &cache, "patient".into()).unwrap()).unwrap();
    db.execute("VACUUM INTO ?1", [backup.to_string_lossy().as_ref()])
        .unwrap();
    crate::validate_restore_candidate(&backup, None).unwrap();
    crate::snapshot_sqlite_database(&backup, &restored).unwrap();
    let restored_db = crate::database::initialize_path(&restored).unwrap();
    assert_eq!(
        serde_json::to_string(&load(&restored_db, &Mutex::new(None), "patient".into()).unwrap())
            .unwrap(),
        expected
    );
    drop(restored_db);
    {
        let candidate = Connection::open(&backup).unwrap();
        candidate
            .execute(
                "ALTER TABLE patient_measurements DROP COLUMN extra_json",
                [],
            )
            .unwrap_err();
        // Rename preserves constraints while deliberately invalidating this schema-12 backup.
        candidate
            .execute(
                "ALTER TABLE patient_measurements RENAME COLUMN extra_json TO missing_extra",
                [],
            )
            .unwrap();
        assert_eq!(
            crate::validate_restore_candidate(&backup, None).unwrap_err(),
            "RESTORE_INCOMPATIBLE_SCHEMA"
        );
        candidate
            .execute(
                "ALTER TABLE patient_measurements RENAME COLUMN missing_extra TO extra_json",
                [],
            )
            .unwrap();
    }
    for table in ["patient_medical_profiles", "patient_measurements"] {
        let candidate = Connection::open(&backup).unwrap();
        candidate
            .execute_batch(&format!("DROP TABLE {table}"))
            .unwrap();
        drop(candidate);
        assert_eq!(
            crate::validate_restore_candidate(&backup, None).unwrap_err(),
            "RESTORE_INCOMPATIBLE_SCHEMA"
        );
        std::fs::remove_file(&backup).unwrap();
        db.execute("VACUUM INTO ?1", [backup.to_string_lossy().as_ref()])
            .unwrap();
    }
}
