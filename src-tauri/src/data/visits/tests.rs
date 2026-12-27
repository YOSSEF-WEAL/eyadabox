use super::*;
fn setup() -> (Connection, Cache) {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::initialize(&mut db).unwrap();
    db.execute_batch("INSERT INTO staff_users(id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES ('admin','admin','h','Admin','admin',1,'0','0'),('desk','desk','h','Desk','receptionist',1,'0','0'),('doc','doc','h','Doc','doctor',1,'0','0'),('doc2','doc2','h','Doc2','doctor',1,'0','0');
      INSERT INTO auth_sessions VALUES ('local','doc',9999999999,'0');
      INSERT INTO practitioners(id,display_name,specialty,created_at,updated_at) VALUES ('d','Doctor','باطنة','0','0');
      INSERT INTO patients(id,full_name,created_at,updated_at) VALUES ('p','Patient','0','0'),('q','Other','0','0');
      INSERT INTO appointments(id,patient_id,practitioner_id,starts_at,ends_at,status,created_at,updated_at) VALUES ('a','p','d','2026-01-01T10:00:00.000Z','2026-01-01T10:30:00.000Z','arrived','0','0');").unwrap();
    (db, Mutex::new(None))
}
fn act_as(db: &Connection, cache: &Cache, user: &str) {
    db.execute("UPDATE auth_sessions SET staff_user_id=?1", [user])
        .unwrap();
    *cache.lock().unwrap() = None;
}
fn medicine(name: &str, dose: &str) -> Medicine {
    Medicine {
        medicine: name.into(),
        dose: dose.into(),
        frequency: "كل 8 ساعات".into(),
        duration: "5 أيام".into(),
        instructions: "بعد الأكل".into(),
    }
}
fn input() -> VisitInput {
    VisitInput {
        patient_id: "p".into(),
        appointment_id: Some("a".into()),
        practitioner_id: Some("d".into()),
        complaint: "صداع".into(),
        diagnosis: "SECRET_DIAGNOSIS".into(),
        advice: "راحة".into(),
        notes: "".into(),
        follow_up_on: None,
        medicines: vec![medicine("Panadol", "500 mg"), medicine("Augmentin", "1 g")],
    }
}
fn count(db: &Connection, table: &str) -> i64 {
    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
#[test]
fn visit_and_medicines_save_edit_and_delete_together_in_order() {
    let (mut db, cache) = setup();
    let v = save(&mut db, &cache, None, None, input()).unwrap();
    assert_eq!(v.practitioner_specialty.as_deref(), Some("باطنة"));
    assert_eq!(v.medicines, input().medicines);
    let mut i = input();
    i.medicines = vec![medicine("New", ""), medicine("Panadol", "1 g")];
    let edited = save(&mut db, &cache, Some(v.id.clone()), Some(1), i.clone()).unwrap();
    assert_eq!((edited.revision, &edited.visited_at), (2, &v.visited_at));
    assert_eq!(edited.medicines, i.medicines);
    assert_eq!(
        list(&mut db, &cache, "p".into(), 0).unwrap().visits,
        [edited]
    );
    assert_eq!(
        delete(&mut db, &cache, v.id.clone(), 2, "no".into()).unwrap_err(),
        "DATA_INVALID"
    );
    delete(&mut db, &cache, v.id, 2, "DELETE".into()).unwrap();
    assert_eq!(
        (count(&db, "visits"), count(&db, "prescription_items")),
        (0, 0)
    );
    let audit: String = db
        .query_row(
            "SELECT group_concat(details_json) FROM audit_log",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!audit.contains("SECRET") && !audit.contains("Panadol"));
}
#[test]
fn stale_duplicate_and_other_doctors_changes_are_refused() {
    let (mut db, cache) = setup();
    let v = save(&mut db, &cache, None, None, input()).unwrap();
    assert_eq!(
        save(&mut db, &cache, None, None, input()).unwrap_err(),
        "VISIT_EXISTS"
    );
    assert_eq!(
        save(&mut db, &cache, Some(v.id.clone()), Some(9), input()).unwrap_err(),
        "VISIT_STALE"
    );
    assert_eq!(
        delete(&mut db, &cache, v.id.clone(), 9, "DELETE".into()).unwrap_err(),
        "VISIT_STALE"
    );
    act_as(&db, &cache, "doc2");
    assert!(!list(&mut db, &cache, "p".into(), 0).unwrap().visits[0].editable);
    assert_eq!(
        save(&mut db, &cache, Some(v.id.clone()), Some(1), input()).unwrap_err(),
        "DATA_FORBIDDEN"
    );
    assert_eq!(
        delete(&mut db, &cache, v.id.clone(), 1, "DELETE".into()).unwrap_err(),
        "DATA_FORBIDDEN"
    );
    act_as(&db, &cache, "admin");
    save(&mut db, &cache, Some(v.id), Some(1), input()).unwrap();
}
#[test]
fn reception_and_signed_out_users_have_no_access() {
    let (mut db, cache) = setup();
    let v = save(&mut db, &cache, None, None, input()).unwrap();
    act_as(&db, &cache, "desk");
    let denied = "DATA_FORBIDDEN";
    assert_eq!(list(&mut db, &cache, "p".into(), 0).unwrap_err(), denied);
    assert_eq!(suggestions(&db, &cache).unwrap_err(), denied);
    assert_eq!(
        save(&mut db, &cache, None, None, input()).unwrap_err(),
        denied
    );
    assert_eq!(
        delete(&mut db, &cache, v.id, 1, "DELETE".into()).unwrap_err(),
        denied
    );
    db.execute("DELETE FROM auth_sessions", []).unwrap();
    *cache.lock().unwrap() = None;
    assert_eq!(
        list(&mut db, &cache, "p".into(), 0).unwrap_err(),
        "DATA_UNAUTHENTICATED"
    );
}
#[test]
fn invalid_visits_leave_nothing_behind() {
    let (mut db, cache) = setup();
    let mut cases = vec![];
    let mut add = |change: &dyn Fn(&mut VisitInput), code: &'static str| {
        let mut i = input();
        change(&mut i);
        cases.push((i, code));
    };
    add(&|i| i.patient_id = "none".into(), "DATA_NOT_FOUND");
    add(&|i| i.patient_id = "q".into(), "DATA_NOT_FOUND");
    add(&|i| i.practitioner_id = None, "VISIT_DOCTOR_REQUIRED");
    add(
        &|i| i.practitioner_id = Some("none".into()),
        "DATA_NOT_FOUND",
    );
    add(&|i| i.medicines[1].medicine = " ".into(), "DATA_INVALID");
    add(
        &|i| i.medicines = vec![medicine("x", ""); 31],
        "DATA_INVALID",
    );
    add(&|i| i.advice = "x".repeat(4001), "DATA_INVALID");
    add(
        &|i| i.follow_up_on = Some("2001-01-01".into()),
        "VISIT_FOLLOW_UP",
    );
    add(
        &|i| i.follow_up_on = Some("tomorrow".into()),
        "VISIT_FOLLOW_UP",
    );
    add(
        &|i| {
            i.medicines.clear();
            i.complaint.clear();
            i.diagnosis.clear();
            i.advice = " ".into()
        },
        "VISIT_EMPTY",
    );
    for (i, code) in cases {
        assert_eq!(save(&mut db, &cache, None, None, i).unwrap_err(), code);
    }
    for table in ["visits", "prescription_items", "audit_log"] {
        assert_eq!(count(&db, table), 0, "{table}");
    }
}
#[test]
fn deleting_a_doctor_keeps_the_prescriber_name_and_the_visit_stays_editable() {
    let (mut db, cache) = setup();
    let v = save(&mut db, &cache, None, None, input()).unwrap();
    act_as(&db, &cache, "admin");
    crate::delete_clinic_data_core(&mut db, &cache, "practitioners").unwrap();
    let kept = list(&mut db, &cache, "p".into(), 0)
        .unwrap()
        .visits
        .remove(0);
    assert_eq!(
        (
            kept.practitioner_name.as_str(),
            kept.practitioner_id,
            kept.appointment_id
        ),
        ("Doctor", None, None)
    );
    let mut i = input();
    (i.practitioner_id, i.appointment_id) = (None, None);
    assert_eq!(
        save(&mut db, &cache, Some(v.id), Some(1), i)
            .unwrap()
            .practitioner_name,
        "Doctor"
    );
    crate::delete_clinic_data_core(&mut db, &cache, "patients").unwrap();
    assert_eq!(
        (count(&db, "visits"), count(&db, "prescription_items")),
        (0, 0)
    );
}
#[test]
fn suggestions_are_distinct_most_used_first_and_pages_are_complete() {
    let (mut db, cache) = setup();
    for n in 0..11 {
        let mut i = input();
        i.appointment_id = None;
        i.medicines = vec![medicine(
            if n % 3 == 0 { "PANADOL" } else { "Panadol" },
            "SECRET_DOSE",
        )];
        if n == 0 {
            i.medicines.push(medicine("Augmentin", ""));
        }
        save(&mut db, &cache, None, None, i).unwrap();
    }
    let s = suggestions(&db, &cache).unwrap();
    assert_eq!(s.medicines.len(), 2);
    assert!(s.medicines[0].eq_ignore_ascii_case("panadol"));
    assert!(!serde_json::to_string(&s).unwrap().contains("SECRET_DOSE"));
    let first = list(&mut db, &cache, "p".into(), 0).unwrap();
    assert_eq!((first.visits.len(), first.next_offset), (10, Some(10)));
    assert_eq!(
        list(&mut db, &cache, "p".into(), 10).unwrap().visits.len(),
        1
    );
}
