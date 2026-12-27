use super::*;
use sha2::{Digest, Sha384};
fn seed(db: &Connection) {
    db.execute_batch("INSERT INTO staff_users(id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES ('admin','admin','hash','Admin','admin',1,'0','0');INSERT INTO auth_sessions VALUES ('local','admin',9999999999,'0');INSERT INTO patients(id,full_name,created_at,updated_at) VALUES ('patient','Patient','0','0');INSERT INTO practitioners(id,display_name,created_at,updated_at) VALUES ('p','Practitioner','0','0');INSERT INTO practitioner_time_off(id,practitioner_id,first_date,last_date,created_at,updated_at) VALUES ('off','p','2025-01-01','2025-01-01','0','0');INSERT INTO patient_medical_profiles(patient_id,allergy_state,allergies_json,chronic_conditions,current_medications,updated_by,updated_at) VALUES ('patient','recorded','[\"MEDICAL_SECRET\"]','MEDICAL_SECRET','MEDICAL_SECRET','admin','0');INSERT INTO patient_measurements(id,patient_id,author_staff_user_id,measured_at,weight_kg,created_at,updated_at) VALUES ('measurement','patient','admin','2025-01-01T00:00:00.000Z',72,'0','0');").unwrap();
    for day in 0..7 {
        db.execute("INSERT INTO working_hours(id,practitioner_id,weekday,starts_at,ends_at,created_at,updated_at) VALUES (?1,'p',?2,'00:00','23:59','0','0')",params![format!("hours{day}"),day]).unwrap();
    }
}
fn setup() -> (Connection, Cache) {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::initialize(&mut db).unwrap();
    seed(&db);
    (db, Mutex::new(None))
}
fn base() -> AppointmentInput {
    AppointmentInput {
        patient_id: "patient".into(),
        practitioner_id: "p".into(),
        starts_at: "2026-07-10T10:00:00.000Z".into(),
        ends_at: "2026-07-10T10:30:00.000Z".into(),
        status: "scheduled".into(),
        reason: Some("Review".into()),
        notes: None,
        time_off_acknowledgement: None,
    }
}
fn visits(db: &Connection, count: usize) -> Vec<Visit> {
    (0..count)
        .map(|index| {
            let start: String = db
                .query_row(
                    "SELECT strftime('%Y-%m-%dT10:00:00.000Z','2026-07-10',?1||' days')",
                    [index as i64],
                    |r| r.get(0),
                )
                .unwrap();
            let end: String = db
                .query_row(
                    "SELECT strftime('%Y-%m-%dT%H:%M:%fZ',?1,'+30 minutes')",
                    [&start],
                    |r| r.get(0),
                )
                .unwrap();
            Visit {
                starts_at: start,
                ends_at: end,
                time_off_acknowledgement: None,
                acknowledge_outside_working_hours: false,
            }
        })
        .collect()
}
fn count(db: &Connection, table: &str) -> i64 {
    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
fn state(db: &Connection, id: &str) -> (String, String) {
    db.query_row(
        "SELECT status,updated_at FROM appointments WHERE id=?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap()
}
#[test]
fn all_roles_can_preview_save_cancel_and_all_revoked_sessions_fail_closed() {
    let (mut db, cache) = setup();
    for role in ["admin", "doctor", "receptionist"] {
        db.execute("UPDATE staff_users SET role=?1", [role])
            .unwrap();
        let dates = visits(&db, 2);
        let review = preview(&mut db, &cache, base(), dates.clone()).unwrap();
        assert_eq!(review.len(), 2);
        assert!(!serde_json::to_string(&review)
            .unwrap()
            .contains("MEDICAL_SECRET"));
        assert_eq!(count(&db, "appointments"), 0);
        let saved = save(&mut db, &cache, base(), dates).unwrap();
        assert!(saved.failures.is_empty());
        assert_eq!(saved.appointment_ids.len(), 2);
        let id = &saved.appointment_ids[0];
        let (status, updated) = state(&db, id);
        assert_eq!(
            cancel(&mut db, &cache, id.clone(), updated, status, "later".into()).unwrap(),
            2
        );
        db.execute_batch("DELETE FROM appointments;DELETE FROM appointment_series;")
            .unwrap();
    }
    db.execute("UPDATE staff_users SET role='admin'", [])
        .unwrap();
    let dates = visits(&db, 2);
    let saved = save(&mut db, &cache, base(), dates.clone()).unwrap();
    let id = saved.appointment_ids[0].clone();
    for mutation in [
        "DELETE FROM auth_sessions",
        "UPDATE auth_sessions SET expires_at=1",
        "UPDATE staff_users SET is_active=0",
    ] {
        db.execute_batch("UPDATE staff_users SET is_active=1;INSERT OR REPLACE INTO auth_sessions VALUES ('local','admin',9999999999,'0');").unwrap();
        preview(&mut db, &cache, base(), dates.clone()).unwrap();
        db.execute_batch(mutation).unwrap();
        assert_eq!(
            preview(&mut db, &cache, base(), dates.clone()).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert_eq!(
            save(&mut db, &cache, base(), dates.clone()).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert_eq!(
            cancel(
                &mut db,
                &cache,
                id.clone(),
                "0".into(),
                "scheduled".into(),
                "later".into()
            )
            .unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
    }
}
#[test]
fn preview_does_not_write_and_save_rechecks_new_conflicts_inside_the_transaction() {
    let (mut db, cache) = setup();
    let dates = visits(&db, 2);
    let review = preview(&mut db, &cache, base(), dates.clone()).unwrap();
    assert!(review
        .iter()
        .all(|r| !r.conflict && !r.outside_working_hours));
    assert_eq!(count(&db, "appointment_series"), 0);
    super::super::appointments::save(&mut db, &cache, None, base()).unwrap();
    let result = save(&mut db, &cache, base(), dates).unwrap();
    assert!(result.series_id.is_none());
    assert_eq!(result.failures[0].index, 0);
    assert_eq!(result.failures[0].code, "APPOINTMENT_CONFLICT");
    assert_eq!(count(&db, "appointments"), 1);
    assert_eq!(count(&db, "appointment_series"), 0);
}
#[test]
fn time_off_and_working_hours_need_explicit_fresh_confirmations() {
    let (mut db, cache) = setup();
    let mut dates = visits(&db, 2);
    let local: String = db
        .query_row("SELECT date(?1,'localtime')", [&dates[0].starts_at], |r| {
            r.get(0)
        })
        .unwrap();
    let p = super::super::time_off::PeriodInput {
        practitioner_id: "p".into(),
        first_date: local.clone(),
        last_date: local,
        reason: None,
    };
    let period =
        super::super::time_off::save(&mut db, &cache, None, None, p.clone(), vec![]).unwrap();
    let result = save(&mut db, &cache, base(), dates.clone()).unwrap();
    assert_eq!(result.failures[0].code, "APPOINTMENT_TIME_OFF");
    assert_eq!(count(&db, "appointments"), 0);
    dates[0].time_off_acknowledgement = Some(super::super::time_off::BookingAcknowledgement {
        practitioner_id: "p".into(),
        starts_at: dates[0].starts_at.clone(),
        ends_at: dates[0].ends_at.clone(),
        periods: vec![super::super::time_off::PeriodRevision {
            id: period.id.clone(),
            revision: period.revision,
        }],
    });
    super::super::time_off::save(
        &mut db,
        &cache,
        Some(period.id.clone()),
        Some(period.revision),
        p,
        vec![],
    )
    .unwrap();
    assert_eq!(
        save(&mut db, &cache, base(), dates.clone())
            .unwrap()
            .failures[0]
            .code,
        "APPOINTMENT_TIME_OFF"
    );
    dates[0].time_off_acknowledgement.as_mut().unwrap().periods[0].revision += 1;
    db.execute("DELETE FROM working_hours", []).unwrap();
    let review = preview(&mut db, &cache, base(), dates.clone()).unwrap();
    assert!(review.iter().all(|r| r.outside_working_hours));
    assert_eq!(
        save(&mut db, &cache, base(), dates.clone())
            .unwrap()
            .failures[0]
            .code,
        "APPOINTMENT_OUTSIDE_WORKING_HOURS"
    );
    for d in &mut dates {
        d.acknowledge_outside_working_hours = true;
    }
    assert!(save(&mut db, &cache, base(), dates)
        .unwrap()
        .failures
        .is_empty());
}
#[test]
fn failure_midway_and_final_audit_failure_roll_back_series_visits_queue_and_audits() {
    let (mut db, cache) = setup();
    let b = base();
    let dates = visits(&db, 2);
    db.execute_batch("CREATE TRIGGER reject_second BEFORE INSERT ON appointments WHEN NEW.starts_at='2026-07-11T10:00:00.000Z' BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    let result = save(&mut db, &cache, b.clone(), dates.clone()).unwrap();
    assert_eq!(result.failures[0].index, 1);
    for table in [
        "appointments",
        "appointment_series",
        "appointment_queue",
        "audit_log",
    ] {
        assert_eq!(count(&db, table), 0);
    }
    db.execute_batch("DROP TRIGGER reject_second;CREATE TRIGGER reject_series_audit BEFORE INSERT ON audit_log WHEN NEW.action='series.create' BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    assert!(save(&mut db, &cache, b, dates).is_err());
    for table in [
        "appointments",
        "appointment_series",
        "appointment_queue",
        "audit_log",
    ] {
        assert_eq!(count(&db, table), 0);
    }
}
#[test]
fn editing_one_visit_keeps_its_group_and_cancellation_skips_all_protected_statuses() {
    let (mut db, cache) = setup();
    let dates = visits(&db, 6);
    let saved = save(&mut db, &cache, base(), dates.clone()).unwrap();
    let ids = &saved.appointment_ids;
    let group = saved.series_id.unwrap();
    let mut edited = base();
    edited.starts_at = "2026-07-10T12:00:00.000Z".into();
    edited.ends_at = "2026-07-10T12:30:00.000Z".into();
    let output =
        super::super::appointments::save(&mut db, &cache, Some(ids[0].clone()), edited).unwrap();
    assert_eq!(serde_json::to_value(output).unwrap()["seriesId"], group);
    assert_eq!(
        db.query_row(
            "SELECT starts_at FROM appointments WHERE id=?1",
            [&ids[1]],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        dates[1].starts_at
    );
    for (index, status) in [
        (1, "confirmed"),
        (2, "arrived"),
        (3, "completed"),
        (4, "no_show"),
    ] {
        let mut b = base();
        b.starts_at = dates[index].starts_at.clone();
        b.ends_at = dates[index].ends_at.clone();
        b.status = status.into();
        super::super::appointments::save(&mut db, &cache, Some(ids[index].clone()), b).unwrap();
    }
    let (status, updated) = state(&db, &ids[1]);
    assert_eq!(
        cancel(
            &mut db,
            &cache,
            ids[1].clone(),
            updated.clone(),
            status.clone(),
            "later".into()
        )
        .unwrap(),
        2
    );
    assert_eq!(
        ids.iter().map(|id| state(&db, id).0).collect::<Vec<_>>(),
        [
            "scheduled",
            "cancelled",
            "arrived",
            "completed",
            "no_show",
            "cancelled"
        ]
    );
    assert_eq!(
        cancel(
            &mut db,
            &cache,
            ids[1].clone(),
            updated,
            status,
            "later".into()
        )
        .unwrap_err(),
        "SERIES_STALE"
    );
    let mut forbidden = base();
    forbidden.starts_at = dates[2].starts_at.clone();
    forbidden.ends_at = dates[2].ends_at.clone();
    forbidden.status = "cancelled".into();
    assert_eq!(
        super::super::appointments::save(&mut db, &cache, Some(ids[2].clone()), forbidden)
            .unwrap_err(),
        "SERIES_PROTECTED_VISIT"
    );
    let (status, updated) = state(&db, &ids[0]);
    assert_eq!(
        cancel(
            &mut db,
            &cache,
            ids[0].clone(),
            updated,
            status,
            "this".into()
        )
        .unwrap(),
        1
    );
}
#[test]
fn invalid_counts_durations_and_internal_overlaps_are_refused_and_fifty_two_visits_save() {
    let (mut db, cache) = setup();
    for n in [0, 1, 53] {
        let v = visits(&db, n);
        assert_eq!(
            save(&mut db, &cache, base(), v).unwrap_err(),
            "DATA_INVALID"
        );
    }
    let mut v = visits(&db, 2);
    v[1].ends_at = v[1].starts_at.clone();
    assert_eq!(
        save(&mut db, &cache, base(), v).unwrap().failures[0].code,
        "DATA_INVALID"
    );
    let mut v = visits(&db, 2);
    v[1].ends_at = "2026-07-11T10:45:00.000Z".into();
    assert_eq!(
        save(&mut db, &cache, base(), v).unwrap().failures[0].code,
        "SERIES_DURATION_MISMATCH"
    );
    let mut v = visits(&db, 2);
    v[1] = v[0].clone();
    assert!(preview(&mut db, &cache, base(), v)
        .unwrap()
        .iter()
        .all(|r| r.conflict));
    assert_eq!(count(&db, "appointments"), 0);
    let v = visits(&db, 52);
    assert_eq!(
        save(&mut db, &cache, base(), v)
            .unwrap()
            .appointment_ids
            .len(),
        52
    );
}
#[test]
fn cleanup_removes_series_with_no_children_and_rolls_back_failures_with_every_new_table_populated()
{
    for action in ["appointments", "patients", "practitioners", "operational"] {
        let (mut db, cache) = setup();
        let v = visits(&db, 2);
        let saved = save(&mut db, &cache, base(), v).unwrap();
        for id in &saved.appointment_ids {
            db.execute("UPDATE appointments SET status='arrived' WHERE id=?1", [id])
                .unwrap();
            super::super::queue::sync(&db, id, "arrived").unwrap();
        }
        assert_eq!(count(&db, "appointment_queue"), 2);
        crate::delete_clinic_data_core(&mut db, &cache, action).unwrap();
        assert_eq!(count(&db, "appointment_series"), 0);
        assert_eq!(count(&db, "appointment_queue"), 0);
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
    let v = visits(&db, 2);
    save(&mut db, &cache, base(), v).unwrap();
    db.execute_batch("CREATE TRIGGER reject_series_cleanup BEFORE DELETE ON appointment_series BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    assert!(crate::delete_clinic_data_core(&mut db, &cache, "appointments").is_err());
    assert_eq!(count(&db, "appointments"), 2);
    assert_eq!(count(&db, "appointment_series"), 1);
}
#[test]
fn ninth_migration_atomically_adds_nullable_links_preserving_previous_schema_rows() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::configure(&db).unwrap();
    db.execute_batch(crate::database::HISTORY).unwrap();
    for (index, (description, sql)) in crate::database::MIGRATIONS.iter().take(8).enumerate() {
        db.execute_batch(sql).unwrap();
        db.execute("INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES (?1,?2,1,?3,0)",params![index+1,description,Sha384::digest(sql.as_bytes()).to_vec()]).unwrap();
    }
    seed(&db);
    db.execute_batch("INSERT INTO appointments(id,patient_id,practitioner_id,starts_at,ends_at,status,created_at,updated_at) VALUES ('old','patient','p','2026-01-01T10:00:00.000Z','2026-01-01T10:30:00.000Z','scheduled','original','original');CREATE TRIGGER interrupt_nine BEFORE INSERT ON _sqlx_migrations WHEN NEW.version=9 BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    assert_eq!(
        crate::database::initialize(&mut db).unwrap_err(),
        "DATABASE_MIGRATION_FAILED"
    );
    assert!(!crate::sqlite_table_exists(&db, "appointment_series").unwrap());
    assert!(!crate::sqlite_column_exists(&db, "appointments", "series_id").unwrap());
    assert_eq!(crate::database::check_history(&db).unwrap(), 8);
    db.execute_batch("DROP TRIGGER interrupt_nine").unwrap();
    crate::database::initialize(&mut db).unwrap();
    assert_eq!(state(&db, "old"), ("scheduled".into(), "original".into()));
    assert!(db
        .query_row(
            "SELECT series_id FROM appointments WHERE id='old'",
            [],
            |r| r.get::<_, Option<String>>(0)
        )
        .unwrap()
        .is_none());
}
#[test]
fn backup_restores_series_links_and_requires_the_versioned_table_and_column() {
    let suffix = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let backup = std::env::temp_dir().join(format!("clinic-series-test-{suffix}-backup.db"));
    let restored = std::env::temp_dir().join(format!("clinic-series-test-{suffix}-restored.db"));
    struct Files(Vec<std::path::PathBuf>);
    impl Drop for Files {
        fn drop(&mut self) {
            for path in &self.0 {
                assert!(path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("clinic-series-test-"));
                let _ = std::fs::remove_file(path);
                for suffix in ["-wal", "-shm"] {
                    let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
                }
            }
        }
    }
    let _files = Files(vec![backup.clone(), restored.clone()]);
    let (mut db, cache) = setup();
    let v = visits(&db, 2);
    let saved = save(&mut db, &cache, base(), v).unwrap();
    db.execute("VACUUM INTO ?1", [backup.to_string_lossy().as_ref()])
        .unwrap();
    crate::validate_restore_candidate(&backup, None).unwrap();
    crate::snapshot_sqlite_database(&backup, &restored).unwrap();
    let copy = crate::database::initialize_path(&restored).unwrap();
    assert_eq!(count(&copy, "appointment_series"), 1);
    for id in saved.appointment_ids {
        assert_eq!(
            copy.query_row(
                "SELECT series_id FROM appointments WHERE id=?1",
                [id],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            saved.series_id.as_ref().unwrap().as_str()
        );
    }
    drop(copy);
    Connection::open(&backup).unwrap().execute_batch("DROP INDEX idx_appointments_series_start;ALTER TABLE appointments DROP COLUMN series_id;").unwrap();
    assert_eq!(
        crate::validate_restore_candidate(&backup, None).unwrap_err(),
        "RESTORE_INCOMPATIBLE_SCHEMA"
    );
    std::fs::remove_file(&backup).unwrap();
    db.execute("VACUUM INTO ?1", [backup.to_string_lossy().as_ref()])
        .unwrap();
    Connection::open(&backup)
        .unwrap()
        .execute_batch("UPDATE appointments SET series_id=NULL;DROP TABLE appointment_series;")
        .unwrap();
    assert_eq!(
        crate::validate_restore_candidate(&backup, None).unwrap_err(),
        "RESTORE_INCOMPATIBLE_SCHEMA"
    );
}
#[test]
fn a_series_cannot_start_as_arrived_finished_missed_or_cancelled() {
    let (mut db, cache) = setup();
    for status in ["arrived", "completed", "no_show", "cancelled"] {
        let mut b = base();
        b.status = status.into();
        let v = visits(&db, 2);
        assert_eq!(
            preview(&mut db, &cache, b.clone(), v.clone()).unwrap_err(),
            "DATA_INVALID"
        );
        assert_eq!(save(&mut db, &cache, b, v).unwrap_err(), "DATA_INVALID");
    }
    assert_eq!(count(&db, "appointments"), 0);
    let mut b = base();
    b.status = "confirmed".into();
    let v = visits(&db, 2);
    assert!(save(&mut db, &cache, b, v).unwrap().failures.is_empty());
}
