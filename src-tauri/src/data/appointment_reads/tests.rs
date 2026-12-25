use super::*;

fn setup() -> (Connection, Cache) {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::initialize(&mut db).unwrap();
    seed_identity(&db);
    (db, Mutex::new(None))
}
fn seed_identity(db: &Connection) {
    db.execute_batch("INSERT INTO staff_users (id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES ('user','user','hash','User','admin',1,'0','0');
      INSERT INTO auth_sessions VALUES ('local','user',9999999999,'0');
      INSERT INTO practitioners (id,display_name,is_active,created_at,updated_at) VALUES ('active','Active',1,'0','0'),('inactive','Inactive',0,'0','0');
      INSERT INTO patients (id,full_name,phone,notes,archived_at,created_at,updated_at) VALUES ('p','Archived Patient','0123','PATIENT_SECRET','2024-01-01','2024-03-10T05:00:00.000Z','0');").unwrap();
}
fn add(db: &Connection, id: &str, at: &str, status: &str, practitioner: &str) {
    db.execute("INSERT INTO appointments (id,patient_id,practitioner_id,starts_at,ends_at,status,notes,created_at,updated_at) VALUES (?1,'p',?2,?3,strftime('%Y-%m-%dT%H:%M:%fZ',?3,'+10 minutes'),?4,'APPOINTMENT_SECRET','0','0')",params![id,practitioner,at,status]).unwrap();
}
fn day(db: &Connection, cache: &Cache) -> Result<Vec<AppointmentRow>> {
    range(
        db,
        cache,
        "2024-03-10T05:00:00.000Z".into(),
        "2024-03-11T04:00:00.000Z".into(),
        None,
    )
}
#[test]
fn all_read_commands_check_saved_session_and_allow_each_role() {
    let (mut db, cache) = setup();
    for role in ["admin", "doctor", "receptionist"] {
        db.execute("UPDATE staff_users SET role=?1", [role])
            .unwrap();
        day(&db, &cache).unwrap();
        dashboard(
            &mut db,
            &cache,
            "2024-03-10T05:00:00.000Z".into(),
            "2024-03-11T04:00:00.000Z".into(),
        )
        .unwrap();
        notifications(&db, &cache, "2024-03-11T04:00:00.000Z".into()).unwrap();
        crate::data::appointments::find(&db, &cache, "missing".into()).unwrap();
    }
    for mutation in [
        "DELETE FROM auth_sessions",
        "UPDATE auth_sessions SET expires_at=1",
        "UPDATE staff_users SET is_active=0",
    ] {
        db.execute_batch("UPDATE staff_users SET is_active=1; INSERT OR REPLACE INTO auth_sessions VALUES ('local','user',9999999999,'0');").unwrap();
        day(&db, &cache).unwrap(); // prime the cache before revoking authority
        db.execute_batch(mutation).unwrap();
        assert_eq!(day(&db, &cache).unwrap_err(), "DATA_UNAUTHENTICATED");
        assert_eq!(
            dashboard(&mut db, &cache, "bad".into(), "bad".into()).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert_eq!(
            notifications(&db, &cache, "bad".into()).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert_eq!(
            crate::data::appointments::find(&db, &cache, "p".into()).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert!(cache.lock().unwrap().is_none());
    }
}
#[test]
fn half_open_range_filter_and_historical_labels_without_any_notes() {
    let (db, cache) = setup();
    for (id, at, pr) in [
        ("before", "2024-03-10T04:59:59.999Z", "active"),
        ("first", "2024-03-10T05:00:00.000Z", "inactive"),
        ("last", "2024-03-11T03:59:59.999Z", "active"),
        ("end", "2024-03-11T04:00:00.000Z", "active"),
    ] {
        add(&db, id, at, "scheduled", pr);
    }
    let rows = day(&db, &cache).unwrap();
    assert_eq!(
        rows.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
        vec!["first", "last"]
    );
    assert_eq!(rows[0].patient_name, "Archived Patient");
    assert_eq!(rows[0].patient_phone.as_deref(), Some("0123"));
    assert!(rows[0].patient_archived_at.is_some());
    assert_eq!(rows[0].practitioner_name, "Inactive");
    assert!(!rows[0].practitioner_is_active);
    let json = serde_json::to_string(&rows).unwrap();
    assert!(!json.to_lowercase().contains("notes"));
    assert!(!json.contains("SECRET"));
    assert_eq!(
        range(
            &db,
            &cache,
            "2024-03-10T05:00:00.000Z".into(),
            "2024-03-11T04:00:00.000Z".into(),
            Some("inactive".into())
        )
        .unwrap()
        .len(),
        1
    );
    assert!(
        range(
            &db,
            &cache,
            "2024-03-10T05:00:00.000Z".into(),
            "2024-03-11T04:00:00.000Z".into(),
            Some("absent".into())
        )
        .unwrap()
        .is_empty()
    );
    // Editing loads the exact archived/out-of-search patient appointment by ID.
    assert!(
        crate::data::appointments::find(&db, &cache, "first".into())
            .unwrap()
            .is_some()
    );
}
#[test]
fn every_patient_above_one_hundred_is_named_and_counted_without_search() {
    let (mut db, cache) = setup();
    db.execute_batch("WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<150) INSERT INTO patients (id,full_name,created_at,updated_at) SELECT 'p'||i,'Name '||i,'2024-03-10T06:00:00.000Z','0' FROM n;
      INSERT INTO appointments (id,patient_id,practitioner_id,starts_at,ends_at,status,created_at,updated_at) SELECT 'a'||id,id,'active','2024-03-10T06:00:00.000Z','2024-03-10T06:10:00.000Z','scheduled','0','0' FROM patients;").unwrap();
    let rows = day(&db, &cache).unwrap();
    assert_eq!(rows.len(), 151);
    for row in rows {
        let expected = if row.patient_id == "p" {
            "Archived Patient".into()
        } else {
            format!("Name {}", &row.patient_id[1..])
        };
        assert_eq!(row.patient_name, expected);
    }
    let result = dashboard(
        &mut db,
        &cache,
        "2024-03-10T05:00:00.000Z".into(),
        "2024-03-11T04:00:00.000Z".into(),
    )
    .unwrap();
    assert_eq!(result.registered_patients, 151);
}
#[test]
fn canonical_validation_rejects_invalid_reversed_and_oversized_periods() {
    let (db, cache) = setup();
    let start = "2024-01-01T00:00:00.000Z";
    for (from, to) in [
        (start, start),
        ("2024-02-30T00:00:00.000Z", "2024-03-01T00:00:00.000Z"),
        ("2024-01-01T00:00:00Z", "2024-01-02T00:00:00.000Z"),
        ("2024-01-01T00:00:00.000+00:00", "2024-01-02T00:00:00.000Z"),
        ("2024-01-02T00:00:00.000Z", start),
        (start, "2025-01-16T00:00:00.000Z"),
        ("x", "x"),
    ] {
        assert_eq!(
            range(&db, &cache, from.into(), to.into(), None).unwrap_err(),
            "DATA_INVALID"
        );
    }
    range(
        &db,
        &cache,
        start.into(),
        "2025-01-15T00:00:00.000Z".into(),
        None,
    )
    .unwrap(); // 380 days
    assert_eq!(
        range(
            &db,
            &cache,
            start.into(),
            "2024-01-02T00:00:00.000Z".into(),
            Some(" ".into())
        )
        .unwrap_err(),
        "DATA_INVALID"
    );
    assert_eq!(
        notifications(&db, &cache, "2024-01-01".into()).unwrap_err(),
        "DATA_INVALID"
    );
}
#[test]
fn dst_spring_and_fall_ranges_keep_exclusive_local_midnight() {
    let (db, cache) = setup();
    for (from, to) in [
        ("2024-03-10T05:00:00.000Z", "2024-03-11T04:00:00.000Z"),
        ("2024-11-03T04:00:00.000Z", "2024-11-04T05:00:00.000Z"),
    ] {
        add(&db, from, from, "scheduled", "active");
        add(&db, to, to, "scheduled", "active");
        let rows = range(&db, &cache, from.into(), to.into(), None).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].starts_at, from);
    }
}
#[test]
fn dashboard_preview_preserves_start_of_today_statuses_and_far_future_limit() {
    let (mut db, cache) = setup();
    add(
        &db,
        "before",
        "2024-03-10T04:59:59.999Z",
        "scheduled",
        "active",
    );
    for (i, status) in [
        "cancelled",
        "completed",
        "arrived",
        "no_show",
        "confirmed",
        "scheduled",
    ]
    .iter()
    .enumerate()
    {
        add(
            &db,
            &format!("today{i}"),
            "2024-03-10T05:00:00.000Z",
            status,
            "active",
        );
    }
    for i in 0..9 {
        add(
            &db,
            &format!("future{i}"),
            "2035-03-10T05:00:00.000Z",
            "scheduled",
            "active",
        );
    }
    let result = dashboard(
        &mut db,
        &cache,
        "2024-03-10T05:00:00.000Z".into(),
        "2024-03-11T04:00:00.000Z".into(),
    )
    .unwrap();
    assert_eq!(result.today.len(), 6);
    assert_eq!(result.next.len(), 5);
    assert_eq!(result.next[0].id, "today2");
    assert_eq!(result.next[4].id, "future0");
    db.execute(
        "UPDATE patients SET created_at='2024-03-11T04:00:00.000Z'",
        [],
    )
    .unwrap();
    assert_eq!(
        dashboard(
            &mut db,
            &cache,
            "2024-03-10T05:00:00.000Z".into(),
            "2024-03-11T04:00:00.000Z".into()
        )
        .unwrap()
        .registered_patients,
        0
    );
}
#[test]
fn notifications_include_old_overdue_and_exact_upper_bound_without_a_cap() {
    let (db, cache) = setup();
    for i in 0..125 {
        add(
            &db,
            &format!("old{i}"),
            "2001-01-01T00:00:00.000Z",
            "scheduled",
            "inactive",
        );
    }
    for (i, status) in [
        "cancelled",
        "completed",
        "arrived",
        "no_show",
        "confirmed",
        "scheduled",
    ]
    .iter()
    .enumerate()
    {
        add(
            &db,
            &format!("bound{i}"),
            "2024-03-11T04:00:00.000Z",
            status,
            "active",
        );
    }
    add(
        &db,
        "beyond",
        "2024-03-11T04:00:00.001Z",
        "confirmed",
        "active",
    );
    let rows = notifications(&db, &cache, "2024-03-11T04:00:00.000Z".into()).unwrap();
    assert_eq!(rows.len(), 127);
    assert_eq!(rows[0].starts_at, "2001-01-01T00:00:00.000Z");
    assert!(
        rows.iter()
            .all(|r| r.status == "scheduled" || r.status == "confirmed")
    );
}

#[test]
fn measure_joined_ranges_on_fifty_thousand_appointments() {
    use std::time::{Instant, SystemTime, UNIX_EPOCH};
    let path = std::env::temp_dir().join(format!(
        "clinic-range-benchmark-{}-{}.db",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    struct TemporaryDatabase(std::path::PathBuf);
    impl Drop for TemporaryDatabase {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _temporary = TemporaryDatabase(path.clone());
    let db = crate::database::initialize_path(&path).unwrap();
    seed_identity(&db);
    db.execute_batch("BEGIN;
      WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<4999) INSERT INTO patients (id,full_name,created_at,updated_at) SELECT 'p'||i,'Patient '||i,'2024-01-01T00:00:00.000Z','0' FROM n;
      WITH RECURSIVE n(i) AS (VALUES(0) UNION ALL SELECT i+1 FROM n WHERE i<49999) INSERT INTO appointments (id,patient_id,practitioner_id,starts_at,ends_at,status,created_at,updated_at) SELECT 'a'||i,CASE WHEN i%5000=0 THEN 'p' ELSE 'p'||(i%5000) END,CASE WHEN i%2=0 THEN 'active' ELSE 'inactive' END,strftime('%Y-%m-%dT%H:%M:%fZ','2024-01-01','+'||(i%365)||' days','+'||(i%1440)||' minutes'),strftime('%Y-%m-%dT%H:%M:%fZ','2024-01-01','+'||(i%365)||' days','+'||((i%1440)+10)||' minutes'),CASE WHEN i%3=0 THEN 'confirmed' ELSE 'completed' END,'0','0' FROM n;
      COMMIT;").unwrap();
    let cache = Mutex::new(None);
    println!(
        "RANGE_BENCH sqlite={} temporary file, debug profile, warm cache",
        rusqlite::version()
    );
    for (label, from, to, pr, repeats) in [
        (
            "day",
            "2024-06-01T00:00:00.000Z",
            "2024-06-02T00:00:00.000Z",
            None,
            30,
        ),
        (
            "filtered-day",
            "2024-06-01T00:00:00.000Z",
            "2024-06-02T00:00:00.000Z",
            Some("active"),
            30,
        ),
        (
            "year",
            "2024-01-01T00:00:00.000Z",
            "2025-01-01T00:00:00.000Z",
            None,
            5,
        ),
    ] {
        let mut elapsed = vec![];
        let expected = range(&db, &cache, from.into(), to.into(), pr.map(String::from))
            .unwrap()
            .len(); // warm cache
        for _ in 0..repeats {
            let start = Instant::now();
            let rows = range(&db, &cache, from.into(), to.into(), pr.map(String::from)).unwrap();
            elapsed.push(start.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(rows.len(), expected);
        }
        elapsed.sort_by(f64::total_cmp);
        println!(
            "RANGE_BENCH {label}: rows={expected} runs={repeats} median_ms={:.3} p95_ms={:.3}",
            elapsed[elapsed.len() / 2],
            elapsed[((elapsed.len() as f64 * 0.95).ceil() as usize) - 1]
        );
        let sql = format!("EXPLAIN QUERY PLAN {}", range_sql(pr.is_some()));
        let plan = match pr {
            Some(id) => collect(&db, &sql, params![from, to, id], |r| r.get::<_, String>(3)),
            None => collect(&db, &sql, params![from, to], |r| r.get::<_, String>(3)),
        }
        .unwrap();
        println!("RANGE_PLAN {label}: {}", plan.join("; "));
    }
    assert_eq!(
        db.query_row("SELECT count(*) FROM patients", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        5000
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM appointments", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        50000
    );
    drop(db);
    std::fs::remove_file(&path).unwrap();
}
