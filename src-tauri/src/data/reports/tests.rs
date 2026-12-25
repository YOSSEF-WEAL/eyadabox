use super::*;

fn setup() -> (Connection, Cache) {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::initialize(&mut db).unwrap();
    db.execute("INSERT INTO staff_users (id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES ('admin','admin','hash','Admin','admin',1,'0','0')",[]).unwrap();
    db.execute(
        "INSERT INTO auth_sessions VALUES ('local','admin',9999999999,'0')",
        [],
    )
    .unwrap();
    for id in ["active", "inactive"] {
        db.execute("INSERT INTO practitioners (id,display_name,is_active,created_at,updated_at) VALUES (?1,?1,?2,'0','0')",params![id,id=="active"]).unwrap();
    }
    db.execute("INSERT INTO patients (id,full_name,archived_at,created_at,updated_at) VALUES ('archived','Archived','2024-12-01T00:00:00.000Z','2024-03-10T05:00:00.000Z','0')",[]).unwrap();
    (db, Mutex::new(None))
}
fn input(date: &str, from: &str, to: &str) -> ReportInput {
    ReportInput {
        days: vec![LocalDay {
            date: date.into(),
            from: from.into(),
            to: to.into(),
        }],
        practitioner_id: None,
    }
}
fn spring() -> ReportInput {
    input(
        "2024-03-10",
        "2024-03-10T05:00:00.000Z",
        "2024-03-11T04:00:00.000Z",
    )
}
fn appointment(db: &Connection, id: &str, at: &str, status: &str, practitioner: &str) {
    db.execute("INSERT INTO appointments (id,patient_id,practitioner_id,starts_at,ends_at,status,created_at,updated_at) VALUES (?1,'archived',?2,?3,strftime('%Y-%m-%dT%H:%M:%fZ',?3,'+10 minutes'),?4,'0','0')",params![id,practitioner,at,status]).unwrap();
}
fn total(counts: &Counts) -> i64 {
    counts.scheduled
        + counts.confirmed
        + counts.arrived
        + counts.completed
        + counts.no_show
        + counts.cancelled
}

#[test]
fn administrator_allowed_and_every_other_session_refused() {
    let (mut db, cache) = setup();
    load(&mut db, &cache, spring()).unwrap();
    for role in ["doctor", "receptionist"] {
        db.execute("UPDATE staff_users SET role=?1", [role])
            .unwrap();
        assert_eq!(
            load(&mut db, &cache, spring()).unwrap_err(),
            "DATA_FORBIDDEN"
        );
    }
    db.execute("UPDATE staff_users SET role='admin'", [])
        .unwrap();
    for mutation in [
        "UPDATE auth_sessions SET expires_at=1",
        "UPDATE staff_users SET is_active=0",
        "DELETE FROM auth_sessions",
    ] {
        db.execute("UPDATE staff_users SET is_active=1", [])
            .unwrap();
        db.execute(
            "INSERT OR REPLACE INTO auth_sessions VALUES ('local','admin',9999999999,'0')",
            [],
        )
        .unwrap();
        load(&mut db, &cache, spring()).unwrap();
        db.execute_batch(mutation).unwrap();
        assert_eq!(
            load(&mut db, &cache, spring()).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert!(cache.lock().unwrap().is_none());
    }
}
#[test]
fn every_status_and_historical_record_counts_and_breakdowns_agree() {
    let (mut db, cache) = setup();
    for (i, status) in [
        "scheduled",
        "confirmed",
        "arrived",
        "completed",
        "no_show",
        "cancelled",
    ]
    .iter()
    .enumerate()
    {
        appointment(
            &db,
            &format!("a{i}"),
            &format!("2024-03-10T{:02}:00:00.000Z", i + 6),
            status,
            if i % 2 == 0 { "active" } else { "inactive" },
        );
    }
    let report = load(&mut db, &cache, spring()).unwrap();
    assert_eq!(report.counts.total, 6);
    assert_eq!(total(&report.counts), 6);
    assert_eq!(
        (
            report.counts.scheduled,
            report.counts.confirmed,
            report.counts.arrived,
            report.counts.completed,
            report.counts.no_show,
            report.counts.cancelled
        ),
        (1, 1, 1, 1, 1, 1)
    );
    assert_eq!(
        report.per_day.iter().map(|d| d.counts.total).sum::<i64>(),
        6
    );
    assert_eq!(
        report
            .per_practitioner
            .iter()
            .map(|p| p.counts.total)
            .sum::<i64>(),
        6
    );
    assert_eq!(
        report
            .per_practitioner
            .iter()
            .find(|p| p.id == "inactive")
            .unwrap()
            .counts
            .total,
        3
    );
    assert!(
        !report
            .practitioners
            .iter()
            .find(|p| p.id == "inactive")
            .unwrap()
            .is_active
    );
    assert_eq!(report.registered_patients, 1);
}
#[test]
fn half_open_boundaries_and_local_day_instead_of_utc_date() {
    let (mut db, cache) = setup();
    for (id, at) in [
        ("before", "2024-03-10T04:59:59.999Z"),
        ("start", "2024-03-10T05:00:00.000Z"),
        ("next-utc-date", "2024-03-11T00:30:00.000Z"),
        ("last", "2024-03-11T03:59:59.999Z"),
        ("end", "2024-03-11T04:00:00.000Z"),
    ] {
        appointment(&db, id, at, "completed", "active");
    }
    let report = load(&mut db, &cache, spring()).unwrap();
    assert_eq!(report.counts.total, 3);
    assert_eq!(report.per_day[0].counts.total, 3);
    assert_eq!(report.per_day[0].date, "2024-03-10");
    db.execute("INSERT INTO patients (id,full_name,created_at,updated_at) VALUES ('end','End','2024-03-11T04:00:00.000Z','0'),('before','Before','2024-03-10T04:59:59.999Z','0')",[]).unwrap();
    assert_eq!(
        load(&mut db, &cache, spring()).unwrap().registered_patients,
        1
    );
}
#[test]
fn twenty_three_and_twenty_five_hour_days_and_contiguous_breakdowns() {
    let (mut db, cache) = setup();
    load(&mut db, &cache, spring()).unwrap(); // 23 hours is valid.
    for (id, at) in [
        ("first-0130", "2024-11-03T05:30:00.000Z"),
        ("second-0130", "2024-11-03T06:30:00.000Z"),
        ("late", "2024-11-04T04:59:00.000Z"),
        ("next-day", "2024-11-04T05:00:00.000Z"),
    ] {
        appointment(&db, id, at, "confirmed", "active");
    }
    let mut request = input(
        "2024-11-03",
        "2024-11-03T04:00:00.000Z",
        "2024-11-04T05:00:00.000Z",
    );
    assert_eq!(
        load(&mut db, &cache, request.clone()).unwrap().counts.total,
        3
    );
    request.days.push(LocalDay {
        date: "2024-11-04".into(),
        from: "2024-11-04T05:00:00.000Z".into(),
        to: "2024-11-05T05:00:00.000Z".into(),
    });
    let report = load(&mut db, &cache, request).unwrap();
    assert_eq!(report.counts.total, 4);
    assert_eq!(report.per_day[0].counts.total, 3);
    assert_eq!(report.per_day[1].counts.total, 1);
}
#[test]
fn practitioner_filter_does_not_change_clinic_wide_patient_registrations() {
    let (mut db, cache) = setup();
    appointment(&db, "a", "2024-03-10T10:00:00.000Z", "completed", "active");
    appointment(
        &db,
        "b",
        "2024-03-10T10:00:00.000Z",
        "cancelled",
        "inactive",
    );
    let mut request = spring();
    request.practitioner_id = Some("inactive".into());
    let report = load(&mut db, &cache, request).unwrap();
    assert_eq!(report.counts.total, 1);
    assert_eq!(report.counts.cancelled, 1);
    assert_eq!(report.registered_patients, 1);
    assert_eq!(report.per_practitioner.len(), 1);
    assert_eq!(report.per_day[0].counts, report.counts);
    let mut missing = spring();
    missing.practitioner_id = Some("missing".into());
    assert_eq!(
        load(&mut db, &cache, missing).unwrap_err(),
        "DATA_NOT_FOUND"
    );
}
#[test]
fn empty_data_keeps_zero_day_buckets() {
    let (mut db, cache) = setup();
    let report = load(&mut db, &cache, spring()).unwrap();
    assert_eq!(report.counts, Counts::default());
    assert_eq!(report.per_day.len(), 1);
    assert_eq!(report.per_day[0].counts, Counts::default());
    assert!(report.per_practitioner.is_empty());
}
#[test]
fn invalid_and_oversized_requests_are_rejected() {
    let (mut db, cache) = setup();
    let mut invalid = vec![
        ReportInput {
            days: vec![],
            practitioner_id: None,
        },
        input(
            "2024-02-30",
            "2024-03-10T05:00:00.000Z",
            "2024-03-11T04:00:00.000Z",
        ),
        input(
            "2024-03-10",
            "2024-03-11T04:00:00.000Z",
            "2024-03-10T05:00:00.000Z",
        ),
        input("2024-03-10", "bad", "bad"),
        input(
            "2024-03-10",
            "2024-03-10T05:00:00.000Z",
            "2025-03-10T05:00:00.000Z",
        ),
    ];
    for (date, from) in [
        ("2024-03-11", "2024-03-11T05:00:00.000Z"),
        ("2024-03-11", "2024-03-11T03:00:00.000Z"),
        ("2024-03-12", "2024-03-11T04:00:00.000Z"),
    ] {
        let mut request = spring();
        request.days.push(LocalDay {
            date: date.into(),
            from: from.into(),
            to: "2024-03-12T04:00:00.000Z".into(),
        });
        invalid.push(request);
    }
    let mut full = ReportInput {
        days: vec![],
        practitioner_id: None,
    };
    for i in 0..366 {
        let date: String = db
            .query_row("SELECT date('2024-01-01',?1)", [format!("+{i} day")], |r| {
                r.get(0)
            })
            .unwrap();
        let next: String = db
            .query_row("SELECT date(?1,'+1 day')", [&date], |r| r.get(0))
            .unwrap();
        full.days.push(LocalDay {
            from: format!("{date}T00:00:00.000Z"),
            to: format!("{next}T00:00:00.000Z"),
            date,
        });
    }
    assert_eq!(
        load(&mut db, &cache, full.clone()).unwrap().per_day.len(),
        366
    );
    full.days.push(LocalDay {
        date: "2025-01-01".into(),
        from: "2025-01-01T00:00:00.000Z".into(),
        to: "2025-01-02T00:00:00.000Z".into(),
    });
    invalid.push(full);
    for request in invalid {
        assert_eq!(load(&mut db, &cache, request).unwrap_err(), "DATA_INVALID");
    }
}
#[test]
fn historical_practitioner_lookup_still_requires_a_session() {
    let (db, cache) = setup();
    assert_eq!(
        crate::data::practitioners::list_for_history(&db, &cache, true)
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        crate::data::practitioners::list(&db, &cache).unwrap().len(),
        1
    );
    db.execute("DELETE FROM auth_sessions", []).unwrap();
    assert!(crate::data::practitioners::list_for_history(&db, &cache, true).is_err());
}
