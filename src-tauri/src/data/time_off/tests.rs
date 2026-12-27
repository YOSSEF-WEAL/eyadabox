use super::*;
use sha2::{Digest, Sha384};

fn seed(db: &Connection) {
    db.execute_batch("INSERT INTO staff_users (id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES ('admin','admin','hash','Admin','admin',1,'0','0');
      INSERT INTO auth_sessions VALUES ('local','admin',9999999999,'0');
      INSERT INTO practitioners (id,display_name,created_at,updated_at) VALUES ('p','Practitioner','0','0'),('other','Other','0','0');
      INSERT INTO patients (id,full_name,notes,created_at,updated_at) VALUES ('patient','Patient','NEVER_RETURN_GENERAL_NOTES','0','0');").unwrap();
}
fn setup() -> (Connection, Cache) {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::initialize(&mut db).unwrap();
    seed(&db);
    (db, Mutex::new(None))
}
fn input() -> PeriodInput {
    PeriodInput {
        practitioner_id: "p".into(),
        first_date: "2026-07-10".into(),
        last_date: "2026-07-12".into(),
        reason: Some("PRIVATE_REASON_SENTINEL".into()),
    }
}
fn make(db: &mut Connection, cache: &Cache) -> TimeOff {
    save(db, cache, None, None, input(), vec![]).unwrap()
}
fn utc(db: &Connection, local: &str) -> String {
    db.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%fZ',?1,'utc')",
        [local],
        |r| r.get(0),
    )
    .unwrap()
}
fn booking(
    db: &Connection,
    start: &str,
    end: &str,
) -> super::super::appointments::AppointmentInput {
    super::super::appointments::AppointmentInput {
        patient_id: "patient".into(),
        practitioner_id: "p".into(),
        starts_at: utc(db, start),
        ends_at: utc(db, end),
        status: "scheduled".into(),
        reason: None,
        notes: None,
        time_off_acknowledgement: None,
    }
}
fn acknowledgement(
    db: &Connection,
    input: &super::super::appointments::AppointmentInput,
) -> BookingAcknowledgement {
    BookingAcknowledgement {
        practitioner_id: input.practitioner_id.clone(),
        starts_at: input.starts_at.clone(),
        ends_at: input.ends_at.clone(),
        periods: matching(db, &input.practitioner_id, &input.starts_at, &input.ends_at)
            .unwrap()
            .into_iter()
            .map(|p| PeriodRevision {
                id: p.id,
                revision: p.revision,
            })
            .collect(),
    }
}
fn rows(db: &Connection, table: &str) -> Vec<Vec<rusqlite::types::Value>> {
    let mut statement = db
        .prepare(&format!("SELECT * FROM {table} ORDER BY rowid"))
        .unwrap();
    let columns = statement.column_count();
    statement
        .query_map([], |r| (0..columns).map(|i| r.get(i)).collect())
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}
#[test]
fn role_matrix_and_saved_session_revocation_for_every_command() {
    let (mut db, cache) = setup();
    let period = make(&mut db, &cache);
    for role in ["admin", "doctor", "receptionist"] {
        db.execute("UPDATE staff_users SET role=?1", [role])
            .unwrap();
        assert_eq!(list(&db, &cache, None, None, None).unwrap().len(), 1);
        let b = booking(&db, "2026-07-10 10:00:00", "2026-07-10 10:30:00");
        assert_eq!(
            check_appointment(&db, &cache, "p".into(), b.starts_at, b.ends_at)
                .unwrap()
                .len(),
            1
        );
        if role != "admin" {
            assert_eq!(preview(&db, &cache, input()).unwrap_err(), "DATA_FORBIDDEN");
            assert_eq!(
                save(&mut db, &cache, None, None, input(), vec![]).unwrap_err(),
                "DATA_FORBIDDEN"
            );
            assert_eq!(
                delete(&mut db, &cache, period.id.clone(), period.revision).unwrap_err(),
                "DATA_FORBIDDEN"
            );
        } else {
            preview(&db, &cache, input()).unwrap();
        }
    }
    for mutation in [
        "DELETE FROM auth_sessions",
        "UPDATE auth_sessions SET expires_at=1",
        "UPDATE staff_users SET is_active=0",
    ] {
        db.execute_batch("UPDATE staff_users SET role='admin',is_active=1;INSERT OR REPLACE INTO auth_sessions VALUES ('local','admin',9999999999,'0');").unwrap();
        list(&db, &cache, None, None, None).unwrap();
        db.execute_batch(mutation).unwrap();
        assert_eq!(
            list(&db, &cache, None, None, None).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert_eq!(
            preview(&db, &cache, input()).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert_eq!(
            save(&mut db, &cache, None, None, input(), vec![]).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert_eq!(
            delete(&mut db, &cache, period.id.clone(), 1).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert_eq!(
            check_appointment(&db, &cache, "p".into(), "bad".into(), "bad".into()).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert!(cache.lock().unwrap().is_none());
    }
}
#[test]
fn inclusive_overlap_edges_adjacency_other_practitioner_and_revisions() {
    let (mut db, cache) = setup();
    let record = make(&mut db, &cache);
    for (from, to) in [
        ("2026-07-09", "2026-07-10"),
        ("2026-07-12", "2026-07-13"),
        ("2026-07-11", "2026-07-11"),
    ] {
        let mut i = input();
        i.first_date = from.into();
        i.last_date = to.into();
        assert_eq!(
            save(&mut db, &cache, None, None, i, vec![]).unwrap_err(),
            "TIME_OFF_OVERLAP"
        );
    }
    let mut i = input();
    i.first_date = "2026-07-13".into();
    i.last_date = i.first_date.clone();
    save(&mut db, &cache, None, None, i, vec![]).unwrap();
    let mut i = input();
    i.practitioner_id = "other".into();
    save(&mut db, &cache, None, None, i, vec![]).unwrap();
    assert_eq!(
        list(
            &db,
            &cache,
            Some("p".into()),
            Some("2026-07-12".into()),
            Some("2026-07-12".into())
        )
        .unwrap()
        .len(),
        1
    );
    let edited = save(
        &mut db,
        &cache,
        Some(record.id.clone()),
        Some(1),
        input(),
        vec![],
    )
    .unwrap();
    assert_eq!(edited.revision, 2);
    assert_eq!(
        save(
            &mut db,
            &cache,
            Some(record.id.clone()),
            Some(1),
            input(),
            vec![]
        )
        .unwrap_err(),
        "TIME_OFF_STALE"
    );
    assert_eq!(
        delete(&mut db, &cache, record.id.clone(), 1).unwrap_err(),
        "TIME_OFF_STALE"
    );
    delete(&mut db, &cache, record.id, 2).unwrap();
    assert_eq!(list(&db, &cache, None, None, None).unwrap().len(), 2);
}
#[test]
fn invalid_inputs_and_unpaired_filters_are_refused() {
    let (mut db, cache) = setup();
    for (from, to) in [
        ("2026-02-29", "2026-03-01"),
        ("2026-07-12", "2026-07-10"),
        ("2026-7-10", "2026-07-12"),
        ("0000-01-01", "0000-01-01"),
        ("9999-12-31", "9999-12-31"),
    ] {
        let mut i = input();
        i.first_date = from.into();
        i.last_date = to.into();
        assert_eq!(
            save(&mut db, &cache, None, None, i, vec![]).unwrap_err(),
            "DATA_INVALID"
        );
    }
    let mut i = input();
    i.reason = Some("a".repeat(1001));
    assert_eq!(
        save(&mut db, &cache, None, None, i, vec![]).unwrap_err(),
        "DATA_INVALID"
    );
    let mut i = input();
    i.practitioner_id = "missing".into();
    assert_eq!(
        save(&mut db, &cache, None, None, i, vec![]).unwrap_err(),
        "DATA_NOT_FOUND"
    );
    assert_eq!(
        list(&db, &cache, None, Some("2026-07-10".into()), None).unwrap_err(),
        "DATA_INVALID"
    );
}
#[test]
fn preview_preserves_all_appointments_and_detects_changes_before_save() {
    let (mut db, cache) = setup();
    for (id, start, end, status) in [
        (
            "before",
            "2026-07-09 23:30:00",
            "2026-07-10 00:00:00",
            "scheduled",
        ),
        (
            "first",
            "2026-07-10 00:00:00",
            "2026-07-10 00:30:00",
            "scheduled",
        ),
        (
            "last",
            "2026-07-12 23:30:00",
            "2026-07-13 00:00:00",
            "confirmed",
        ),
        (
            "cross",
            "2026-07-09 23:00:00",
            "2026-07-10 01:00:00",
            "arrived",
        ),
        (
            "after",
            "2026-07-13 00:00:00",
            "2026-07-13 00:30:00",
            "scheduled",
        ),
        (
            "done",
            "2026-07-11 10:00:00",
            "2026-07-11 10:30:00",
            "completed",
        ),
        (
            "cancel",
            "2026-07-11 11:00:00",
            "2026-07-11 11:30:00",
            "cancelled",
        ),
        (
            "no-show",
            "2026-07-11 12:00:00",
            "2026-07-11 12:30:00",
            "no_show",
        ),
    ] {
        let a = booking(&db, start, end);
        db.execute("INSERT INTO appointments (id,patient_id,practitioner_id,starts_at,ends_at,status,notes,created_at,updated_at) VALUES (?1,'patient','p',?2,?3,?4,'APPOINTMENT_NOTES','0','0')",params![id,a.starts_at,a.ends_at,status]).unwrap();
    }
    let before = rows(&db, "appointments");
    let reviewed = preview(&db, &cache, input()).unwrap();
    assert_eq!(
        reviewed.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
        vec!["cross", "first", "last"]
    );
    assert!(!serde_json::to_string(&reviewed).unwrap().contains("NOTES"));
    assert_eq!(
        save(&mut db, &cache, None, None, input(), vec![]).unwrap_err(),
        "TIME_OFF_PREVIEW_STALE"
    );
    let receipt = reviewed.clone();
    save(&mut db, &cache, None, None, input(), receipt).unwrap();
    assert_eq!(rows(&db, "appointments"), before);
    db.execute(
        "UPDATE appointments SET updated_at='changed' WHERE id='first'",
        [],
    )
    .unwrap();
    let record = list(&db, &cache, None, None, None).unwrap().remove(0);
    let old_receipt = reviewed;
    assert_eq!(
        save(
            &mut db,
            &cache,
            Some(record.id),
            Some(record.revision),
            input(),
            old_receipt
        )
        .unwrap_err(),
        "TIME_OFF_PREVIEW_STALE"
    );
}
#[test]
fn booking_requires_exact_current_confirmation_for_all_roles_and_exempts_cancelled() {
    let (mut db, cache) = setup();
    let record = make(&mut db, &cache);
    let mut other = input();
    other.practitioner_id = "other".into();
    save(&mut db, &cache, None, None, other, vec![]).unwrap();
    for role in ["admin", "doctor", "receptionist"] {
        db.execute("UPDATE staff_users SET role=?1", [role])
            .unwrap();
        let mut b = booking(&db, "2026-07-10 10:00:00", "2026-07-10 10:30:00");
        assert_eq!(
            super::super::appointments::save(&mut db, &cache, None, b.clone()).unwrap_err(),
            "APPOINTMENT_TIME_OFF"
        );
        b.time_off_acknowledgement = Some(acknowledgement(&db, &b));
        let mut changed = b.clone();
        changed.ends_at = utc(&db, "2026-07-10 10:45:00");
        assert_eq!(
            super::super::appointments::save(&mut db, &cache, None, changed).unwrap_err(),
            "APPOINTMENT_TIME_OFF"
        );
        let mut changed = b.clone();
        changed.practitioner_id = "other".into();
        assert_eq!(
            super::super::appointments::save(&mut db, &cache, None, changed).unwrap_err(),
            "APPOINTMENT_TIME_OFF"
        );
        let saved = super::super::appointments::save(&mut db, &cache, None, b.clone()).unwrap();
        let saved_id = serde_json::to_value(saved).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        b.time_off_acknowledgement = None;
        b.notes = Some("Edit unchanged booking".into());
        super::super::appointments::save(&mut db, &cache, Some(saved_id.clone()), b.clone())
            .unwrap();
        b.starts_at = utc(&db, "2026-07-11 10:00:00");
        b.ends_at = utc(&db, "2026-07-11 10:30:00");
        assert_eq!(
            super::super::appointments::save(&mut db, &cache, Some(saved_id), b.clone())
                .unwrap_err(),
            "APPOINTMENT_TIME_OFF"
        );
        b.status = "cancelled".into();
        super::super::appointments::save(&mut db, &cache, None, b).unwrap();
        db.execute("DELETE FROM appointments", []).unwrap();
    }
    db.execute("UPDATE staff_users SET role='admin'", [])
        .unwrap();
    let mut b = booking(&db, "2026-07-12 23:30:00", "2026-07-13 00:00:00");
    b.time_off_acknowledgement = Some(acknowledgement(&db, &b));
    save(
        &mut db,
        &cache,
        Some(record.id),
        Some(record.revision),
        input(),
        vec![],
    )
    .unwrap();
    assert_eq!(
        super::super::appointments::save(&mut db, &cache, None, b).unwrap_err(),
        "APPOINTMENT_TIME_OFF"
    );
    let before = booking(&db, "2026-07-09 23:30:00", "2026-07-10 00:00:00");
    super::super::appointments::save(&mut db, &cache, None, before).unwrap();
}
#[test]
fn audit_failure_rolls_back_create_update_and_delete_and_audit_has_only_ids_and_counts() {
    let (mut db, cache) = setup();
    let record = make(&mut db, &cache);
    let details: String = db
        .query_row(
            "SELECT details_json FROM audit_log WHERE action='time_off.create'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&details).unwrap(),
        serde_json::json!({"practitionerId":"p","reviewedAppointmentCount":0})
    );
    db.execute_batch("CREATE TRIGGER reject_time_off_audit BEFORE INSERT ON audit_log WHEN NEW.action LIKE 'time_off.%' BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    let before = rows(&db, "practitioner_time_off");
    let mut new = input();
    new.practitioner_id = "other".into();
    assert!(save(&mut db, &cache, None, None, new, vec![]).is_err());
    assert!(save(
        &mut db,
        &cache,
        Some(record.id.clone()),
        Some(1),
        input(),
        vec![]
    )
    .is_err());
    assert!(delete(&mut db, &cache, record.id, 1).is_err());
    assert_eq!(rows(&db, "practitioner_time_off"), before);
}
#[test]
fn every_danger_action_preserves_or_cascades_time_off_and_rolls_back_mid_failure() {
    for action in ["appointments", "patients", "practitioners", "operational"] {
        let (mut db, cache) = setup();
        make(&mut db, &cache);
        let b = booking(&db, "2026-07-09 10:00:00", "2026-07-09 10:30:00");
        super::super::appointments::save(&mut db, &cache, None, b).unwrap();
        crate::delete_clinic_data_core(&mut db, &cache, action).unwrap();
        let count: i64 = db
            .query_row("SELECT count(*) FROM practitioner_time_off", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            count,
            if action == "appointments" || action == "patients" {
                1
            } else {
                0
            }
        );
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
    make(&mut db, &cache);
    let b = booking(&db, "2026-07-09 10:00:00", "2026-07-09 10:30:00");
    super::super::appointments::save(&mut db, &cache, None, b).unwrap();
    db.execute_batch("CREATE TRIGGER reject_practitioner_delete BEFORE DELETE ON practitioners BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    let before = rows(&db, "appointments");
    assert!(crate::delete_clinic_data_core(&mut db, &cache, "operational").is_err());
    assert_eq!(rows(&db, "appointments"), before);
    assert_eq!(list(&db, &cache, None, None, None).unwrap().len(), 1);
}

struct Workspace(std::path::PathBuf);
impl Workspace {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "clinic-time-off-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Workspace {
    fn drop(&mut self) {
        assert_eq!(self.0.parent(), Some(std::env::temp_dir().as_path()));
        assert!(self
            .0
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("clinic-time-off-"));
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
#[test]
fn schemas_four_and_five_restore_then_upgrade_preserving_every_row() {
    for version in [4, 5] {
        let w = Workspace::new();
        let path = w.0.join("old.db");
        let db = Connection::open(&path).unwrap();
        crate::database::configure(&db).unwrap();
        db.execute_batch(crate::database::HISTORY).unwrap();
        for (index, (description, sql)) in
            crate::database::MIGRATIONS.iter().take(version).enumerate()
        {
            db.execute_batch(sql).unwrap();
            db.execute("INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES (?1,?2,1,?3,0)",params![index+1,description,Sha384::digest(sql.as_bytes()).to_vec()]).unwrap();
        }
        seed(&db);
        db.execute("INSERT INTO clinic_settings(id,clinic_name,created_at,updated_at) VALUES ('default','Original','original','original')",[]).unwrap();
        let b = booking(&db, "2026-07-10 10:00:00", "2026-07-10 10:30:00");
        db.execute("INSERT INTO appointments(id,patient_id,practitioner_id,starts_at,ends_at,status,created_at,updated_at) VALUES ('old','patient','p',?1,?2,'arrived','original','original')",params![b.starts_at,b.ends_at]).unwrap();
        db.execute("INSERT INTO working_hours(id,practitioner_id,weekday,starts_at,ends_at,created_at,updated_at) VALUES ('hours','p',1,'09:00','17:00','original','original')",[]).unwrap();
        crate::audit_event(
            &db,
            Some("admin"),
            "test.preserved",
            "patient",
            "patient",
            None,
        )
        .unwrap();
        if version == 5 {
            db.execute_batch("INSERT INTO patient_private_notes VALUES ('note','patient','admin',x'01',x'0203','original','original'); INSERT INTO private_notes_keyring VALUES ('admin',x'01',1,1,x'02',x'03','original'); INSERT INTO private_notes_grants VALUES ('admin',x'04',x'05',9999999999); INSERT INTO private_notes_recovery VALUES ('default',x'06',x'07','original');").unwrap();
        }
        let tables:Vec<String>=db.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name").unwrap().query_map([],|r|r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        let before: Vec<_> = tables
            .iter()
            .map(|table| {
                let columns: Vec<String> = db
                    .prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")
                    .unwrap()
                    .query_map([table], |r| r.get(0))
                    .unwrap()
                    .collect::<rusqlite::Result<_>>()
                    .unwrap();
                (table.clone(), columns, rows(&db, table))
            })
            .collect();
        drop(db);
        crate::validate_restore_candidate(&path, None).unwrap();
        let restored = w.0.join("restored.db");
        crate::snapshot_sqlite_database(&path, &restored).unwrap();
        let db = crate::database::initialize_path(&restored).unwrap();
        for (table, columns, expected) in before {
            let select = columns
                .iter()
                .map(|c| format!("\"{}\"", c.replace('"', "\"\"")))
                .collect::<Vec<_>>()
                .join(",");
            let mut statement = db
                .prepare(&format!("SELECT {select} FROM {table} ORDER BY rowid"))
                .unwrap();
            let actual: Vec<Vec<rusqlite::types::Value>> = statement
                .query_map([], |r| (0..columns.len()).map(|i| r.get(i)).collect())
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            if table == "_sqlx_migrations" {
                assert_eq!(actual[..version], expected);
            } else {
                assert_eq!(actual, expected, "schema {version}: {table}");
            }
        }
        assert_eq!(
            crate::database::check_history(&db).unwrap(),
            crate::database::MIGRATIONS.len()
        );
        assert_eq!(rows(&db, "practitioner_time_off").len(), 0);
        drop(db);
        crate::validate_restore_candidate(&restored, None).unwrap();
    }
}
#[test]
fn interrupted_sixth_migration_rolls_back_schema_and_history_and_can_retry() {
    let w = Workspace::new();
    let path = w.0.join("old.db");
    let mut db = Connection::open(path).unwrap();
    db.execute_batch(crate::database::HISTORY).unwrap();
    for (index, (description, sql)) in crate::database::MIGRATIONS.iter().take(5).enumerate() {
        db.execute_batch(sql).unwrap();
        db.execute("INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES (?1,?2,1,?3,0)",params![index+1,description,Sha384::digest(sql.as_bytes()).to_vec()]).unwrap();
    }
    db.execute_batch("CREATE TRIGGER reject_six BEFORE INSERT ON _sqlx_migrations WHEN NEW.version=6 BEGIN SELECT RAISE(ABORT,'interrupted'); END;").unwrap();
    assert_eq!(
        crate::database::initialize(&mut db).unwrap_err(),
        "DATABASE_MIGRATION_FAILED"
    );
    assert!(!crate::sqlite_table_exists(&db, "practitioner_time_off").unwrap());
    assert_eq!(crate::database::check_history(&db).unwrap(), 5);
    db.execute_batch("DROP TRIGGER reject_six").unwrap();
    crate::database::initialize(&mut db).unwrap();
    assert_eq!(
        crate::database::check_history(&db).unwrap(),
        crate::database::MIGRATIONS.len()
    );
}
#[test]
fn current_backup_requires_time_off_table_and_factory_move_preserves_then_resets_it() {
    let w = Workspace::new();
    let live = w.0.join("live.db");
    let mut db = crate::database::initialize_path(&live).unwrap();
    seed(&db);
    make(&mut db, &Mutex::new(None));
    let mut arrived = booking(&db, "2026-07-09 10:00:00", "2026-07-09 10:30:00");
    arrived.status = "arrived".into();
    super::super::appointments::save(&mut db, &Mutex::new(None), None, arrived).unwrap();
    super::super::medical::save_profile(
        &mut db,
        &Mutex::new(None),
        "patient".into(),
        0,
        super::super::medical::ProfileInput {
            allergy_state: "recorded".into(),
            allergies: vec!["Preserved allergy".into()],
            chronic_conditions: "Preserved condition".into(),
            current_medications: "Preserved medication".into(),
        },
    )
    .unwrap();
    super::super::medical::save_measurement(
        &mut db,
        &Mutex::new(None),
        "patient".into(),
        None,
        None,
        super::super::medical::MeasurementInput {
            extra: Default::default(),
        measured_at: "2026-07-09T10:00:00.000Z".into(),
            systolic: None,
            diastolic: None,
            weight_kg: Some(70.0),
            height_cm: Some(170.0),
            temperature_c: None,
            pulse: None,
            glucose_mg_dl: None,
        },
    )
    .unwrap();
    let extra = booking(&db, "2026-07-09 11:00:00", "2026-07-09 11:30:00");
    super::super::appointments::save(&mut db, &Mutex::new(None), None, extra).unwrap();
    db.execute("INSERT INTO appointment_series(id,patient_id,practitioner_id,created_by,created_at) VALUES ('factory-series','patient','p','admin','original')",[]).unwrap();
    db.execute("UPDATE appointments SET series_id='factory-series'", [])
        .unwrap();
    db.execute("INSERT INTO patient_attachments(id,patient_id,appointment_id,category,title,file_date,mime_type,size_bytes,created_at) SELECT 'factory-attachment','patient',id,'photo','Preserved title','2026-07-09','image/png',4,'original' FROM appointments LIMIT 1",[]).unwrap();
    db.execute(
        "INSERT INTO patient_attachment_bytes VALUES ('factory-attachment',x'01020304')",
        [],
    )
    .unwrap();
    let expected_attachments = rows(&db, "patient_attachments");
    let expected_bytes = rows(&db, "patient_attachment_bytes");
    let expected_series = rows(&db, "appointment_series");
    let expected = rows(&db, "practitioner_time_off");
    let expected_queue = rows(&db, "appointment_queue");
    let expected_medical = rows(&db, "patient_medical_profiles");
    let expected_measurements = rows(&db, "patient_measurements");
    let backup = w.0.join("backup.db");
    db.execute("VACUUM INTO ?1", [backup.to_string_lossy().as_ref()])
        .unwrap();
    drop(db);
    crate::validate_restore_candidate(&backup, None).unwrap();
    let restored = w.0.join("restored.db");
    crate::snapshot_sqlite_database(&backup, &restored).unwrap();
    let db = crate::database::initialize_path(&restored).unwrap();
    assert_eq!(rows(&db, "practitioner_time_off"), expected);
    assert_eq!(rows(&db, "appointment_queue"), expected_queue);
    assert_eq!(rows(&db, "patient_medical_profiles"), expected_medical);
    assert_eq!(rows(&db, "patient_measurements"), expected_measurements);
    assert_eq!(rows(&db, "appointment_series"), expected_series);
    assert_eq!(rows(&db, "patient_attachments"), expected_attachments);
    assert_eq!(rows(&db, "patient_attachment_bytes"), expected_bytes);
    drop(db);
    crate::stage_database_recovery(&live, &w.0, "factory-safety.db").unwrap();
    let db = crate::database::initialize_path(&live).unwrap();
    assert!(rows(&db, "practitioner_time_off").is_empty());
    assert!(rows(&db, "appointment_queue").is_empty());
    assert!(rows(&db, "patient_medical_profiles").is_empty());
    assert!(rows(&db, "patient_measurements").is_empty());
    assert!(rows(&db, "appointment_series").is_empty());
    assert!(rows(&db, "patient_attachments").is_empty());
    assert!(rows(&db, "patient_attachment_bytes").is_empty());
    drop(db);
    let safety = Connection::open(w.0.join("factory-safety.db")).unwrap();
    assert_eq!(rows(&safety, "practitioner_time_off"), expected);
    assert_eq!(rows(&safety, "appointment_queue"), expected_queue);
    assert_eq!(rows(&safety, "patient_medical_profiles"), expected_medical);
    assert_eq!(rows(&safety, "patient_measurements"), expected_measurements);
    assert_eq!(rows(&safety, "appointment_series"), expected_series);
    assert_eq!(rows(&safety, "patient_attachments"), expected_attachments);
    assert_eq!(rows(&safety, "patient_attachment_bytes"), expected_bytes);
    drop(safety);
    Connection::open(&backup)
        .unwrap()
        .execute_batch("DROP TABLE practitioner_time_off")
        .unwrap();
    assert_eq!(
        crate::validate_restore_candidate(&backup, None).unwrap_err(),
        "RESTORE_INCOMPATIBLE_SCHEMA"
    );
}
