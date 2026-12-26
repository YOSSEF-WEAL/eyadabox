use super::*;
use rusqlite::params;
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Workspace(PathBuf);
impl Workspace {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "clinic-native-data-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn path(&self) -> PathBuf {
        self.0.join("clinic-desk.db")
    }
}
impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn setup() -> (Workspace, Connection, Cache) {
    let workspace = Workspace::new();
    let db = crate::database::initialize_path(&workspace.path()).unwrap();
    db.execute("INSERT INTO staff_users (id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES ('admin','admin','test-hash','Admin','admin',1,'0','0')",[]).unwrap();
    db.execute("INSERT INTO patients (id,full_name,phone,created_at,updated_at) VALUES ('patient','Patient','01001234567','2020-01-01T00:00:00.000Z','2020-01-01T00:00:00.000Z')",[]).unwrap();
    db.execute("INSERT INTO practitioners (id,display_name,specialty,created_at,updated_at) VALUES ('doctor','Doctor','General','0','0')",[]).unwrap();
    session(&db, "admin");
    (workspace, db, Mutex::new(None))
}
fn session(db: &Connection, user: &str) {
    db.execute("INSERT OR REPLACE INTO auth_sessions (id,staff_user_id,expires_at,created_at) VALUES ('local',?1,?2,'0')",params![user,crate::epoch()+3600]).unwrap();
}
fn patient_input() -> patients::PatientInput {
    patients::PatientInput {
        full_name: " New Patient ".into(),
        phone: Some("٠١٠٠١٢٣٤٥٦٧".into()),
        date_of_birth: Some("2000-02-29".into()),
        sex: Some("female".into()),
        address: None,
        notes: None,
    }
}
fn practitioner_input() -> practitioners::PractitionerInput {
    practitioners::PractitionerInput {
        display_name: "New Doctor".into(),
        specialty: "General".into(),
        phone: None,
        working_hours: vec![practitioners::WorkingDay {
            day: 1,
            starts_at: "09:00".into(),
            ends_at: "17:00".into(),
            is_working: true,
        }],
    }
}
fn appointment_input(start: &str, end: &str, status: &str) -> appointments::AppointmentInput {
    appointments::AppointmentInput {
        patient_id: "patient".into(),
        practitioner_id: "doctor".into(),
        starts_at: format!("2026-10-14T{start}:00.000Z"),
        ends_at: format!("2026-10-14T{end}:00.000Z"),
        status: status.into(),
        reason: Some("Review".into()),
        notes: None,
        time_off_acknowledgement: None,
    }
}
fn settings_input() -> settings::Settings {
    settings::Settings {
        clinic_name: "Clinic".into(),
        phone: "".into(),
        address: "".into(),
        default_appointment_minutes: 30,
        session_expiry_days: 30,
    }
}
fn record_id(value: impl Serialize) -> String {
    serde_json::to_value(value).unwrap()["id"]
        .as_str()
        .unwrap()
        .into()
}
fn error<T>(value: Result<T>) -> String {
    value.err().expect("must be refused")
}

fn assert_admin_operations_refused(
    db: &mut Connection,
    cache: &Cache,
    staff_code: &str,
    data_code: &str,
) {
    assert_eq!(
        error(settings::save(db, cache, settings_input())),
        data_code
    );
    assert_eq!(error(staff::list(db, cache)), staff_code);
    assert_eq!(error(staff::find(db, cache, "admin".into())), staff_code);
    assert_eq!(
        error(staff::admin_create_staff_core(
            db,
            cache,
            "Staff".into(),
            "new.staff".into(),
            "doctor".into(),
            true,
            None
        )),
        staff_code
    );
    assert_eq!(
        error(staff::admin_update_staff_core(
            db,
            cache,
            "admin".into(),
            "Admin".into(),
            "admin".into(),
            "admin".into(),
            true
        )),
        staff_code
    );
    assert_eq!(
        error(staff::admin_set_staff_access_core(
            db,
            cache,
            "admin".into(),
            "admin".into(),
            true
        )),
        staff_code
    );
    assert_eq!(
        error(staff::admin_create_staff_credentials_core(
            db,
            cache,
            "admin".into(),
            "long-password".into()
        )),
        staff_code
    );
    assert_eq!(
        error(staff::admin_reset_staff_password_core(
            db,
            cache,
            "admin".into(),
            "long-password".into()
        )),
        staff_code
    );
}
fn assert_all_refused(db: &mut Connection, cache: &Cache) {
    for result in [
        patients::find(db, cache, "patient".into()).map(|_| ()),
        patients::search(db, cache, "".into(), "name".into()).map(|_| ()),
        patients::duplicates(db, cache, "+201001234567".into(), None).map(|_| ()),
        patients::recent(db, cache, 10).map(|_| ()),
        patients::save(db, cache, None, patient_input()).map(|_| ()),
        patients::save(db, cache, Some("patient".into()), patient_input()).map(|_| ()),
        patients::archive(db, cache, "patient".into()),
        appointments::find(db, cache, "missing".into()).map(|_| ()),
        appointments::search(db, cache, "".into()).map(|_| ()),
        appointments::by_patient(db, cache, "patient".into()).map(|_| ()),
        appointments::save(
            db,
            cache,
            None,
            appointment_input("09:00", "09:30", "scheduled"),
        )
        .map(|_| ()),
        appointments::save(
            db,
            cache,
            Some("existing".into()),
            appointment_input("09:00", "09:30", "scheduled"),
        )
        .map(|_| ()),
        practitioners::list(db, cache).map(|_| ()),
        practitioners::find(db, cache, "doctor".into()).map(|_| ()),
        practitioners::save(db, cache, None, practitioner_input()).map(|_| ()),
        practitioners::save(db, cache, Some("doctor".into()), practitioner_input()).map(|_| ()),
        settings::get(db, cache).map(|_| ()),
    ] {
        assert_eq!(error(result), "DATA_UNAUTHENTICATED");
    }
    assert_admin_operations_refused(db, cache, "DANGER_ZONE_FORBIDDEN", "DATA_UNAUTHENTICATED");
    assert!(cache.lock().unwrap().is_none());
}

#[test]
fn every_operation_refuses_missing_expired_and_deactivated_sessions() {
    for condition in ["missing", "expired", "deactivated", "uncredentialed"] {
        let (_workspace, mut db, cache) = setup();
        // Prime a cached admin, then invalidate the persisted authority.
        signed_in(&db, &cache).unwrap();
        match condition {
            "missing" => db.execute("DELETE FROM auth_sessions", []).unwrap(),
            "expired" => db
                .execute("UPDATE auth_sessions SET expires_at=1", [])
                .unwrap(),
            "deactivated" => db
                .execute("UPDATE staff_users SET is_active=0", [])
                .unwrap(),
            _ => db
                .execute("UPDATE staff_users SET password_hash=''", [])
                .unwrap(),
        };
        assert_all_refused(&mut db, &cache);
    }
}

#[test]
fn receptionist_and_doctor_can_use_clinic_data_but_no_admin_operations() {
    for role in ["receptionist", "doctor"] {
        let (workspace, mut db, cache) = setup();
        db.execute("UPDATE staff_users SET role=?1 WHERE id='admin'", [role])
            .unwrap();
        assert_admin_operations_refused(&mut db, &cache, "DANGER_ZONE_FORBIDDEN", "DATA_FORBIDDEN");
        assert_eq!(
            error(crate::database::authorize_reset(&workspace.path(), &cache)),
            "DANGER_ZONE_FORBIDDEN"
        );
        let id = record_id(patients::save(&db, &cache, None, patient_input()).unwrap());
        patients::save(&db, &cache, Some(id.clone()), patient_input()).unwrap();
        assert!(patients::find(&db, &cache, id.clone()).unwrap().is_some());
        assert!(!patients::recent(&db, &cache, 10).unwrap().is_empty());
        patients::search(&db, &cache, "New".into(), "name".into()).unwrap();
        patients::duplicates(&db, &cache, "+201001234567".into(), None).unwrap();
        patients::archive(&db, &cache, id).unwrap();
        let practitioner_id =
            record_id(practitioners::save(&mut db, &cache, None, practitioner_input()).unwrap());
        practitioners::save(
            &mut db,
            &cache,
            Some(practitioner_id.clone()),
            practitioner_input(),
        )
        .unwrap();
        assert!(
            practitioners::find(&db, &cache, practitioner_id)
                .unwrap()
                .is_some()
        );
        practitioners::list(&db, &cache).unwrap();
        settings::get(&db, &cache).unwrap();
        let input = appointment_input("09:00", "09:30", "scheduled");
        let id = record_id(appointments::save(&mut db, &cache, None, input.clone()).unwrap());
        appointments::save(&mut db, &cache, Some(id), input).unwrap();
        appointments::find(&db, &cache, "missing".into()).unwrap();
        appointments::search(&db, &cache, "Review".into()).unwrap();
        appointments::by_patient(&db, &cache, "patient".into()).unwrap();
    }
}

#[test]
fn overlap_boundaries_cancelled_and_self_update() {
    let (_workspace, mut db, cache) = setup();
    let input = appointment_input("09:00", "09:30", "scheduled");
    let id = record_id(appointments::save(&mut db, &cache, None, input.clone()).unwrap());
    appointments::save(&mut db, &cache, Some(id.clone()), input).unwrap();
    for (start, end) in [
        ("08:45", "09:15"),
        ("09:15", "09:45"),
        ("09:00", "09:30"),
        ("08:00", "10:00"),
    ] {
        assert_eq!(
            error(appointments::save(
                &mut db,
                &cache,
                None,
                appointment_input(start, end, "scheduled")
            )),
            "APPOINTMENT_CONFLICT"
        );
    }
    appointments::save(
        &mut db,
        &cache,
        None,
        appointment_input("08:30", "09:00", "scheduled"),
    )
    .unwrap();
    appointments::save(
        &mut db,
        &cache,
        None,
        appointment_input("09:30", "10:00", "scheduled"),
    )
    .unwrap();
    appointments::save(
        &mut db,
        &cache,
        None,
        appointment_input("09:00", "09:30", "cancelled"),
    )
    .unwrap();
    appointments::save(
        &mut db,
        &cache,
        Some(id),
        appointment_input("09:00", "09:30", "cancelled"),
    )
    .unwrap();
    appointments::save(
        &mut db,
        &cache,
        None,
        appointment_input("09:00", "09:30", "confirmed"),
    )
    .unwrap();
    patients::archive(&db, &cache, "patient".into()).unwrap();
    assert_eq!(
        error(appointments::save(
            &mut db,
            &cache,
            None,
            appointment_input("12:00", "12:30", "scheduled")
        )),
        "PATIENT_ARCHIVED"
    );
}

#[test]
fn concurrent_appointment_writers_cannot_double_book() {
    let (workspace, db, _cache) = setup();
    drop(db);
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let path = workspace.path();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let mut db = crate::database::open_existing(&path).unwrap();
                barrier.wait();
                appointments::save(
                    &mut db,
                    &Mutex::new(None),
                    None,
                    appointment_input("09:00", "09:30", "scheduled"),
                )
                .map(|_| ())
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| r
                .as_ref()
                .err()
                .is_some_and(|e| e == "APPOINTMENT_CONFLICT"))
            .count(),
        1
    );
}

#[test]
fn practitioner_and_hours_roll_back_on_mid_write_failure() {
    let (_workspace, mut db, cache) = setup();
    let id = record_id(practitioners::save(&mut db, &cache, None, practitioner_input()).unwrap());
    db.execute_batch("CREATE TRIGGER fail_hours BEFORE INSERT ON working_hours WHEN NEW.weekday=2 BEGIN SELECT RAISE(ABORT,'test failure'); END;").unwrap();
    let mut input = practitioner_input();
    input.display_name = "Changed".into();
    input.working_hours.push(practitioners::WorkingDay {
        day: 2,
        starts_at: "10:00".into(),
        ends_at: "18:00".into(),
        is_working: true,
    });
    assert_eq!(
        error(practitioners::save(
            &mut db,
            &cache,
            Some(id.clone()),
            input.clone()
        )),
        "DATA_UNAVAILABLE"
    );
    let value =
        serde_json::to_value(practitioners::find(&db, &cache, id).unwrap().unwrap()).unwrap();
    assert_eq!(value["displayName"], "New Doctor");
    assert_eq!(value["workingHours"].as_array().unwrap().len(), 1);
    let before: i64 = db
        .query_row("SELECT count(*) FROM practitioners", [], |r| r.get(0))
        .unwrap();
    assert!(practitioners::save(&mut db, &cache, None, input).is_err());
    assert_eq!(
        db.query_row("SELECT count(*) FROM practitioners", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        before
    );
}

#[test]
fn patient_search_phone_duplicates_archive_limits_and_timestamps() {
    let (_workspace, db, cache) = setup();
    let id = record_id(patients::save(&db, &cache, None, patient_input()).unwrap());
    let patient = serde_json::to_value(patients::find(&db, &cache, id.clone()).unwrap()).unwrap();
    assert_eq!(patient["phone"], "+201001234567");
    assert_eq!(patient["fullName"], "New Patient");
    assert!(valid_instant(patient["createdAt"].as_str().unwrap()));
    assert_eq!(
        patients::search(&db, &cache, "nEw".into(), "name".into())
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        patients::search(&db, &cache, id.clone(), "id".into())
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        patients::search(&db, &cache, "٠١٠٠١٢٣٤٥٦٧".into(), "phone".into())
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        patients::duplicates(&db, &cache, "+201001234567".into(), None)
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        patients::duplicates(&db, &cache, "+201001234567".into(), Some(id.clone()))
            .unwrap()
            .len(),
        1
    );
    assert_eq!(patients::recent(&db, &cache, 0).unwrap().len(), 1);
    assert_eq!(patients::recent(&db, &cache, 10000).unwrap().len(), 2);
    patients::archive(&db, &cache, id.clone()).unwrap();
    assert_eq!(
        patients::search(&db, &cache, "New".into(), "name".into())
            .unwrap()
            .len(),
        0
    );
    assert_eq!(patients::recent(&db, &cache, 10).unwrap().len(), 1);
    assert_eq!(
        patients::duplicates(&db, &cache, "+201001234567".into(), None)
            .unwrap()
            .len(),
        1
    );
    assert!(patients::find(&db, &cache, id.clone()).unwrap().is_some());
    assert_eq!(
        error(patients::save(&db, &cache, Some(id), patient_input())),
        "DATA_NOT_FOUND"
    );
    for n in 0..110 {
        let mut p = patient_input();
        p.full_name = format!("Sorted {n:03}");
        patients::save(&db, &cache, None, p).unwrap();
    }
    let values = serde_json::to_value(
        patients::search(&db, &cache, "Sorted".into(), "name".into()).unwrap(),
    )
    .unwrap();
    assert_eq!(values.as_array().unwrap().len(), 100);
    assert_eq!(values[0]["fullName"], "Sorted 000");
    assert_eq!(values[99]["fullName"], "Sorted 099");
    assert_eq!(patients::recent(&db, &cache, 10000).unwrap().len(), 100);
}

#[test]
fn blank_optional_patient_fields_are_stored_as_null() {
    let (_workspace, db, cache) = setup();
    // The patient form submits empty strings for optional fields left blank.
    let input: patients::PatientInput = serde_json::from_value(serde_json::json!({
        "fullName": "No Details", "phone": "", "dateOfBirth": "", "address": "", "notes": ""
    }))
    .unwrap();
    let saved = patients::save(&db, &cache, None, input).unwrap();
    let value = serde_json::to_value(saved).unwrap();
    for field in ["phone", "dateOfBirth", "sex", "address", "notes"] {
        assert!(value[field].is_null(), "{field}");
    }
}

#[test]
fn native_input_validation_and_foreign_keys() {
    let (workspace, mut db, cache) = setup();
    for value in ["bad", "2025-02-29", "9999-01-01"] {
        let mut input = patient_input();
        input.date_of_birth = Some(value.into());
        assert_eq!(
            error(patients::save(&db, &cache, None, input)),
            "DATA_INVALID"
        );
    }
    for value in ["x", "++201001234567", "+0000000"] {
        let mut input = patient_input();
        input.phone = Some(value.into());
        assert_eq!(
            error(patients::save(&db, &cache, None, input)),
            "PATIENT_PHONE_INVALID"
        );
    }
    let mut input = patient_input();
    input.full_name = " ".into();
    assert!(patients::save(&db, &cache, None, input).is_err());
    let mut input = patient_input();
    input.notes = Some("x".repeat(10001));
    assert!(patients::save(&db, &cache, None, input).is_err());
    let mut input = patient_input();
    input.sex = Some("invalid".into());
    assert!(patients::save(&db, &cache, None, input).is_err());
    let mut input = practitioner_input();
    input.working_hours.push(input.working_hours[0].clone());
    assert!(practitioners::save(&mut db, &cache, None, input).is_err());
    let mut input = practitioner_input();
    input.working_hours[0].day = 7;
    assert!(practitioners::save(&mut db, &cache, None, input).is_err());
    for (start, end, status) in [
        ("10:00", "09:00", "scheduled"),
        ("09:00", "09:30", "bad"),
        ("25:00", "26:00", "scheduled"),
    ] {
        assert_eq!(
            error(appointments::save(
                &mut db,
                &cache,
                None,
                appointment_input(start, end, status)
            )),
            "DATA_INVALID"
        );
    }
    for (minutes, days) in [(4, 30), (481, 30), (30, 0), (30, 366)] {
        let mut input = settings_input();
        input.default_appointment_minutes = minutes;
        input.session_expiry_days = days;
        assert_eq!(error(settings::save(&db, &cache, input)), "DATA_INVALID");
    }
    for db in [
        &db,
        &crate::database::open_existing(&workspace.path()).unwrap(),
    ] {
        assert_eq!(
            db.query_row("PRAGMA foreign_keys", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            db.query_row("PRAGMA busy_timeout", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            5000
        );
        assert!(
            db.execute(
                "INSERT INTO working_hours VALUES ('bad','missing',1,'09:00','17:00',1,'0','0')",
                []
            )
            .is_err()
        );
        assert!(
            db.execute(
                "INSERT INTO auth_sessions VALUES ('bad','missing',9999999999,'0')",
                []
            )
            .is_err()
        );
    }
}

#[test]
fn staff_commands_keep_last_admin_and_return_only_safe_fields() {
    let (_workspace, mut db, cache) = setup();
    let created = staff::admin_create_staff_core(
        &mut db,
        &cache,
        "Staff".into(),
        "staff".into(),
        "doctor".into(),
        true,
        None,
    )
    .unwrap();
    let value = serde_json::to_value(created).unwrap();
    let id = value["id"].as_str().unwrap().to_owned();
    assert_eq!(value["hasCredentials"], false);
    assert!(value.get("passwordHash").is_none());
    assert!(value.get("password_hash").is_none());
    staff::admin_create_staff_credentials_core(
        &mut db,
        &cache,
        id.clone(),
        "secure-password".into(),
    )
    .unwrap();
    assert_eq!(
        error(staff::admin_create_staff_credentials_core(
            &mut db,
            &cache,
            id.clone(),
            "secure-password".into()
        )),
        "STAFF_CREDENTIALS_ALREADY_SET"
    );
    staff::admin_reset_staff_password_core(
        &mut db,
        &cache,
        id.clone(),
        "new-secure-password".into(),
    )
    .unwrap();
    staff::admin_update_staff_core(
        &mut db,
        &cache,
        id.clone(),
        "Updated".into(),
        "staff".into(),
        "receptionist".into(),
        true,
    )
    .unwrap();
    staff::admin_set_staff_access_core(&mut db, &cache, id.clone(), "doctor".into(), false)
        .unwrap();
    assert!(staff::find(&db, &cache, id).unwrap().is_some());
    assert_eq!(staff::list(&db, &cache).unwrap().len(), 2);
    assert_eq!(
        error(staff::admin_update_staff_core(
            &mut db,
            &cache,
            "admin".into(),
            "Admin".into(),
            "admin".into(),
            "doctor".into(),
            true
        )),
        "STAFF_LAST_ADMIN_REQUIRED"
    );
    assert_eq!(
        error(staff::admin_set_staff_access_core(
            &mut db,
            &cache,
            "admin".into(),
            "admin".into(),
            false
        )),
        "STAFF_LAST_ADMIN_REQUIRED"
    );
    assert_eq!(
        error(staff::admin_create_staff_core(
            &mut db,
            &cache,
            "Staff".into(),
            "staff".into(),
            "doctor".into(),
            true,
            None
        )),
        "STAFF_USERNAME_TAKEN"
    );
    settings::save(&db, &cache, settings_input()).unwrap();
}
