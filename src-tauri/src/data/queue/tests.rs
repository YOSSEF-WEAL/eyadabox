use super::*;
use sha2::{Digest, Sha384};
fn seed(db: &Connection) {
    db.execute_batch("INSERT INTO staff_users(id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES ('admin','admin','hash','Admin','admin',1,'0','0');INSERT INTO auth_sessions VALUES ('local','admin',9999999999,'0');INSERT INTO practitioners(id,display_name,created_at,updated_at) VALUES ('p','Practitioner','0','0'),('other','Other','0','0');INSERT INTO patients(id,full_name,notes,created_at,updated_at) VALUES ('patient','Patient','HIDDEN_PATIENT_NOTE','0','0');").unwrap();
    db.execute("INSERT INTO practitioner_time_off(id,practitioner_id,first_date,last_date,created_at,updated_at) VALUES ('off','p','2026-08-01','2026-08-01','original','original')",[]).unwrap();
}
fn setup() -> (Connection, Cache) {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::initialize(&mut db).unwrap();
    seed(&db);
    (db, Mutex::new(None))
}
fn add(
    db: &mut Connection,
    cache: &Cache,
    id_suffix: &str,
    status: &str,
    practitioner: &str,
) -> String {
    let input = super::super::appointments::AppointmentInput {
        patient_id: "patient".into(),
        practitioner_id: practitioner.into(),
        starts_at: format!("2026-07-10T{id_suffix}:00.000Z"),
        ends_at: format!("2026-07-10T{id_suffix}:30.000Z"),
        status: status.into(),
        reason: None,
        notes: Some("HIDDEN_APPOINTMENT_NOTE".into()),
        time_off_acknowledgement: None,
    };
    let value = super::super::appointments::save(db, cache, None, input).unwrap();
    serde_json::to_value(value).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}
fn today(db: &Connection, cache: &Cache, pr: Option<String>) -> Vec<QueueRow> {
    load(
        db,
        cache,
        "2026-07-10T00:00:00.000Z".into(),
        "2026-07-11T00:00:00.000Z".into(),
        pr,
    )
    .unwrap()
}
fn input(row: &QueueRow, action: &str) -> Action {
    Action {
        appointment_id: row.appointment_id.clone(),
        expected_status: row.status.clone(),
        expected_updated_at: row.updated_at.clone(),
        expected_revision: row.revision,
        action: action.into(),
        practitioner_id: None,
        neighbor: None,
    }
}
#[test]
fn all_roles_can_load_and_act_but_revoked_expired_and_deactivated_sessions_cannot() {
    let (mut db, cache) = setup();
    for (i, role) in ["admin", "doctor", "receptionist"].iter().enumerate() {
        db.execute("UPDATE staff_users SET role=?1", [role])
            .unwrap();
        add(
            &mut db,
            &cache,
            &format!("{:02}:00", i + 8),
            "scheduled",
            "p",
        );
        let row = today(&db, &cache, None)
            .into_iter()
            .find(|r| r.status == "scheduled")
            .unwrap();
        act(&mut db, &cache, input(&row, "arrive")).unwrap();
    }
    for mutation in [
        "DELETE FROM auth_sessions",
        "UPDATE auth_sessions SET expires_at=1",
        "UPDATE staff_users SET is_active=0",
    ] {
        db.execute_batch("UPDATE staff_users SET is_active=1;INSERT OR REPLACE INTO auth_sessions VALUES ('local','admin',9999999999,'0');").unwrap();
        let row = today(&db, &cache, None).remove(0);
        db.execute_batch(mutation).unwrap();
        assert_eq!(
            load(&db, &cache, "bad".into(), "bad".into(), None).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert_eq!(
            act(&mut db, &cache, input(&row, "call")).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert!(cache.lock().unwrap().is_none());
    }
}
#[test]
fn every_appointment_status_save_synchronizes_queue_in_one_transaction_without_duplicates() {
    let (mut db, cache) = setup();
    let id = add(&mut db, &cache, "09:00", "arrived", "p");
    let first = today(&db, &cache, None).remove(0);
    assert!(first.arrived_at.is_some());
    let mut a = super::super::appointments::AppointmentInput {
        patient_id: "patient".into(),
        practitioner_id: "p".into(),
        starts_at: first.starts_at.clone(),
        ends_at: "2026-07-10T09:00:30.000Z".into(),
        status: "arrived".into(),
        reason: None,
        notes: None,
        time_off_acknowledgement: None,
    };
    super::super::appointments::save(&mut db, &cache, Some(id.clone()), a.clone()).unwrap();
    let again = today(&db, &cache, None).remove(0);
    assert_eq!(again.arrived_at, first.arrived_at);
    assert!(again.revision > first.revision);
    for status in [
        "completed",
        "confirmed",
        "scheduled",
        "no_show",
        "cancelled",
    ] {
        a.status = status.into();
        super::super::appointments::save(&mut db, &cache, Some(id.clone()), a.clone()).unwrap();
        assert!(
            db.query_row(
                "SELECT closed_at IS NOT NULL FROM appointment_queue WHERE appointment_id=?1",
                [&id],
                |r| r.get::<_, bool>(0)
            )
            .unwrap()
        );
        a.status = "arrived".into();
        super::super::appointments::save(&mut db, &cache, Some(id.clone()), a.clone()).unwrap();
        assert_eq!(
            db.query_row("SELECT count(*) FROM appointment_queue", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
    }
}
#[test]
fn order_follows_arrival_then_explicit_moves_and_call_return_keep_position() {
    let (mut db, cache) = setup();
    let first = add(&mut db, &cache, "11:00", "arrived", "p");
    let second = add(&mut db, &cache, "09:00", "arrived", "p");
    let third = add(&mut db, &cache, "10:00", "arrived", "other");
    let rows = today(&db, &cache, None);
    assert_eq!(
        rows.iter().map(|r| &r.appointment_id).collect::<Vec<_>>(),
        vec![&first, &second, &third]
    );
    let mut move_up = input(&rows[1], "up");
    move_up.neighbor = Some(Neighbor {
        appointment_id: first.clone(),
        revision: rows[0].revision.unwrap(),
    });
    act(&mut db, &cache, move_up).unwrap();
    let rows = today(&db, &cache, None);
    assert_eq!(rows[0].appointment_id, second);
    act(&mut db, &cache, input(&rows[0], "call")).unwrap();
    let called = today(&db, &cache, None).remove(0);
    assert!(called.called_at.is_some());
    act(&mut db, &cache, input(&called, "return")).unwrap();
    let returned = today(&db, &cache, None).remove(0);
    assert!(returned.called_at.is_none());
    assert_eq!(returned.position, called.position);
    assert_eq!(today(&db, &cache, Some("p".into())).len(), 2);
}
#[test]
fn conflicting_actions_and_changed_neighbors_are_refused() {
    let (mut db, cache) = setup();
    add(&mut db, &cache, "09:00", "arrived", "p");
    add(&mut db, &cache, "10:00", "arrived", "p");
    let rows = today(&db, &cache, None);
    act(&mut db, &cache, input(&rows[0], "call")).unwrap();
    assert_eq!(
        act(&mut db, &cache, input(&rows[0], "complete")).unwrap_err(),
        "QUEUE_STALE"
    );
    let mut reorder = input(&rows[1], "up");
    reorder.neighbor = Some(Neighbor {
        appointment_id: rows[0].appointment_id.clone(),
        revision: rows[0].revision.unwrap(),
    });
    assert_eq!(act(&mut db, &cache, reorder).unwrap_err(), "QUEUE_STALE");
    let current = today(&db, &cache, None);
    act(&mut db, &cache, input(&current[0], "complete")).unwrap();
    assert_eq!(
        act(&mut db, &cache, input(&current[0], "no_show")).unwrap_err(),
        "QUEUE_STALE"
    );
    let remaining = today(&db, &cache, None).remove(0);
    act(&mut db, &cache, input(&remaining, "no_show")).unwrap();
    assert!(today(&db, &cache, None).is_empty());
}
#[test]
fn invalid_input_limits_half_open_period_and_note_free_projection() {
    let (mut db, cache) = setup();
    add(&mut db, &cache, "09:00", "scheduled", "p");
    let row = today(&db, &cache, None).remove(0);
    assert!(!serde_json::to_string(&row).unwrap().contains("NOTE"));
    let mut i = input(&row, "destroy");
    assert_eq!(act(&mut db, &cache, i.clone()).unwrap_err(), "DATA_INVALID");
    i.action = "call".into();
    assert_eq!(act(&mut db, &cache, i).unwrap_err(), "QUEUE_STALE");
    for (from, to) in [
        ("bad", "bad"),
        ("2026-07-11T00:00:00.000Z", "2026-07-10T00:00:00.000Z"),
        ("2026-07-10T00:00:00.000Z", "2026-07-13T00:00:00.000Z"),
    ] {
        assert_eq!(
            load(&db, &cache, from.into(), to.into(), None).unwrap_err(),
            "DATA_INVALID"
        );
    }
    assert!(
        load(
            &db,
            &cache,
            "2026-07-09T00:00:00.000Z".into(),
            "2026-07-10T00:00:00.000Z".into(),
            None
        )
        .unwrap()
        .is_empty()
    );
}
#[test]
fn failures_after_appointment_update_and_between_reorder_updates_roll_back_every_row() {
    let (mut db, cache) = setup();
    db.execute_batch("CREATE TRIGGER reject_enqueue BEFORE INSERT ON appointment_queue BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    let a = super::super::appointments::AppointmentInput {
        patient_id: "patient".into(),
        practitioner_id: "p".into(),
        starts_at: "2026-07-10T09:00:00.000Z".into(),
        ends_at: "2026-07-10T09:30:00.000Z".into(),
        status: "arrived".into(),
        reason: None,
        notes: None,
        time_off_acknowledgement: None,
    };
    assert!(super::super::appointments::save(&mut db, &cache, None, a).is_err());
    assert_eq!(
        db.query_row("SELECT count(*) FROM appointments", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    db.execute_batch("DROP TRIGGER reject_enqueue").unwrap();
    add(&mut db, &cache, "09:00", "arrived", "p");
    add(&mut db, &cache, "10:00", "arrived", "p");
    let before = serde_json::to_string(&today(&db, &cache, None)).unwrap();
    let rows = today(&db, &cache, None);
    db.execute_batch("CREATE TRIGGER reject_queue_audit BEFORE INSERT ON audit_log WHEN NEW.action LIKE 'queue.%' BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    let mut reorder = input(&rows[1], "up");
    reorder.neighbor = Some(Neighbor {
        appointment_id: rows[0].appointment_id.clone(),
        revision: rows[0].revision.unwrap(),
    });
    assert!(act(&mut db, &cache, reorder).is_err());
    assert_eq!(
        serde_json::to_string(&today(&db, &cache, None)).unwrap(),
        before
    );
    assert!(act(&mut db, &cache, input(&rows[0], "complete")).is_err());
    assert_eq!(
        serde_json::to_string(&today(&db, &cache, None)).unwrap(),
        before
    );
}
#[test]
fn legacy_arrivals_have_no_invented_time_and_are_never_hidden_by_today_filter() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::configure(&db).unwrap();
    db.execute_batch(crate::database::HISTORY).unwrap();
    for (index, (description, sql)) in crate::database::MIGRATIONS.iter().take(6).enumerate() {
        db.execute_batch(sql).unwrap();
        db.execute("INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES (?1,?2,1,?3,0)",params![index+1,description,Sha384::digest(sql.as_bytes()).to_vec()]).unwrap();
    }
    seed(&db);
    db.execute_batch("INSERT INTO appointments(id,patient_id,practitioner_id,starts_at,ends_at,status,created_at,updated_at) VALUES ('late','patient','p','2020-01-02T10:00:00.000Z','2020-01-02T10:30:00.000Z','arrived','original','original'),('early','patient','p','2020-01-01T10:00:00.000Z','2020-01-01T10:30:00.000Z','arrived','original','original');").unwrap();
    crate::database::initialize(&mut db).unwrap();
    let cache = Mutex::new(None);
    let rows = today(&db, &cache, None);
    assert_eq!(
        rows.iter()
            .map(|r| r.appointment_id.as_str())
            .collect::<Vec<_>>(),
        vec!["early", "late"]
    );
    assert!(rows.iter().all(|r| r.arrived_at.is_none()));
    crate::database::initialize(&mut db).unwrap();
    assert_eq!(today(&db, &cache, None).len(), 2);
}
#[test]
fn queue_cascades_for_every_cleanup_and_mid_delete_failure_is_atomic() {
    for action in ["appointments", "patients", "practitioners", "operational"] {
        let (mut db, cache) = setup();
        add(&mut db, &cache, "09:00", "arrived", "p");
        crate::delete_clinic_data_core(&mut db, &cache, action).unwrap();
        assert_eq!(
            db.query_row("SELECT count(*) FROM appointment_queue", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM practitioner_time_off", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            if matches!(action, "appointments" | "patients") {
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
    add(&mut db, &cache, "09:00", "arrived", "p");
    db.execute_batch("CREATE TRIGGER fail_cleanup BEFORE DELETE ON patients BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    assert!(crate::delete_clinic_data_core(&mut db, &cache, "patients").is_err());
    assert_eq!(today(&db, &cache, None).len(), 1);
}

#[test]
fn seventh_migration_and_legacy_backfill_are_atomic_and_retryable() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::configure(&db).unwrap();
    db.execute_batch(crate::database::HISTORY).unwrap();
    for (index, (description, sql)) in crate::database::MIGRATIONS.iter().take(6).enumerate() {
        db.execute_batch(sql).unwrap();
        db.execute("INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES (?1,?2,1,?3,0)",params![index+1,description,Sha384::digest(sql.as_bytes()).to_vec()]).unwrap();
    }
    seed(&db);
    db.execute_batch("INSERT INTO appointments(id,patient_id,practitioner_id,starts_at,ends_at,status,created_at,updated_at) VALUES ('legacy','patient','p','2020-01-01T10:00:00.000Z','2020-01-01T10:30:00.000Z','arrived','original','original');CREATE TRIGGER interrupt_seven BEFORE INSERT ON _sqlx_migrations WHEN NEW.version=7 BEGIN SELECT RAISE(ABORT,'interrupted'); END;").unwrap();
    assert_eq!(
        crate::database::initialize(&mut db).unwrap_err(),
        "DATABASE_MIGRATION_FAILED"
    );
    assert!(!crate::sqlite_table_exists(&db, "appointment_queue").unwrap());
    assert_eq!(crate::database::check_history(&db).unwrap(), 6);
    db.execute_batch("DROP TRIGGER interrupt_seven").unwrap();
    crate::database::initialize(&mut db).unwrap();
    let rows = today(&db, &Mutex::new(None), None);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].arrived_at.is_none());
    assert_eq!(rows[0].updated_at, "original");
}
#[test]
fn backup_round_trip_preserves_queue_fields_and_current_schema_requires_the_table() {
    let suffix = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let backup = std::env::temp_dir().join(format!("clinic-queue-test-{suffix}-backup.db"));
    let restored = std::env::temp_dir().join(format!("clinic-queue-test-{suffix}-restored.db"));
    struct Files(Vec<std::path::PathBuf>);
    impl Drop for Files {
        fn drop(&mut self) {
            for path in &self.0 {
                assert!(
                    path.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("clinic-queue-test-")
                );
                let _ = std::fs::remove_file(path);
                for suffix in ["-wal", "-shm"] {
                    let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
                }
            }
        }
    }
    let _files = Files(vec![backup.clone(), restored.clone()]);
    let (mut db, cache) = setup();
    add(&mut db, &cache, "09:00", "arrived", "p");
    let row = today(&db, &cache, None).remove(0);
    act(&mut db, &cache, input(&row, "call")).unwrap();
    let expected = serde_json::to_string(&today(&db, &cache, None)).unwrap();
    db.execute("VACUUM INTO ?1", [backup.to_string_lossy().as_ref()])
        .unwrap();
    crate::validate_restore_candidate(&backup, None).unwrap();
    crate::snapshot_sqlite_database(&backup, &restored).unwrap();
    let restored_db = crate::database::initialize_path(&restored).unwrap();
    assert_eq!(
        serde_json::to_string(&today(&restored_db, &Mutex::new(None), None)).unwrap(),
        expected
    );
    drop(restored_db);
    Connection::open(&backup)
        .unwrap()
        .execute_batch("DROP TABLE appointment_queue")
        .unwrap();
    assert_eq!(
        crate::validate_restore_candidate(&backup, None).unwrap_err(),
        "RESTORE_INCOMPATIBLE_SCHEMA"
    );
}
