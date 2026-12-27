use super::*;
pub(super) fn setup() -> (Connection, Cache) {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::initialize(&mut db).unwrap();
    db.execute_batch("INSERT INTO staff_users(id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES ('admin','admin','hash','Admin','admin',1,'0','0'),('a','a','hash','A','doctor',1,'0','0'),('b','b','hash','B','doctor',1,'0','0');INSERT INTO auth_sessions VALUES ('local','admin',9999999999,'0');INSERT INTO patients(id,full_name,created_at,updated_at) VALUES ('p','P','0','0'),('other','Other','0','0');INSERT INTO practitioners(id,display_name,created_at,updated_at) VALUES ('doctor','Doctor','0','0');INSERT INTO appointments(id,patient_id,practitioner_id,starts_at,ends_at,status,created_at,updated_at) VALUES ('visit','p','doctor','2026-01-01T00:00:00.000Z','2026-01-01T00:30:00.000Z','completed','0','0'),('other-visit','other','doctor','2026-01-02T00:00:00.000Z','2026-01-02T00:30:00.000Z','completed','0','0');").unwrap();
    (db, Mutex::new(None))
}
pub(super) fn select(db: &mut Connection, cache: &Cache, primary: &str, additional: &[&str]) {
    let revision = specialties::get(db, cache).unwrap().revision;
    specialties::save(
        db,
        cache,
        specialties::SelectionInput {
            primary: primary.into(),
            additional: additional.iter().map(|s| s.to_string()).collect(),
        },
        revision,
    )
    .unwrap();
}
pub(super) fn entry(template: &str, json: &str) -> EntryInput {
    EntryInput {
        patient_id: "p".into(),
        template_id: template.into(),
        values_json: json.into(),
        recorded_at: "2026-01-01T00:00:00.123Z".into(),
        course_id: None,
        appointment_id: Some("visit".into()),
        measurement: None,
    }
}
pub(super) fn course(template: &str, json: &str) -> CourseInput {
    CourseInput {
        patient_id: "p".into(),
        template_id: template.into(),
        values_json: json.into(),
        status: "open".into(),
        started_on: "2026-01-01".into(),
        ended_on: None,
    }
}
fn count(db: &Connection, table: &str) -> i64 {
    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
pub(super) fn measurement(keys: &[String]) -> super::super::medical::MeasurementInput {
    let mut json = serde_json::json!({"measuredAt":"2026-01-01T00:00:00.123Z","systolic":null,"diastolic":null,"weightKg":null,"heightCm":null,"temperatureC":null,"pulse":null,"glucoseMgDl":null,"extra":{}});
    let first = keys.first().unwrap();
    if first == "systolic" || first == "diastolic" {
        json["systolic"] = 120.into();
        json["diastolic"] = 80.into();
    } else if json.get(first).is_some() {
        json[first] = if first == "weightKg" {
            72.into()
        } else {
            1.into()
        };
    } else {
        json["extra"][first] = 1.into();
    }
    serde_json::from_value(json).unwrap()
}
fn valid_field(f: &Field) -> Value {
    match f.r#type.as_str() {
        "number" | "int" => serde_json::json!(
            f.min.unwrap_or(0.0)
                + if f.exclusive_min.unwrap_or(false) {
                    1.0
                } else {
                    0.0
                }
        ),
        "date" => "2026-01-01".into(),
        "choice" => f.choices.as_ref().unwrap()[0].value.clone().into(),
        "multi" => serde_json::json!([f.choices.as_ref().unwrap()[0].value]),
        "rows" => serde_json::json!([valid_object(f.fields.as_ref().unwrap())]),
        _ => "CLINICAL_SECRET".into(),
    }
}
pub(super) fn valid_object(fields: &[Field]) -> Value {
    let mut values = Map::new();
    for f in fields.iter().filter(|f| f.required) {
        values.insert(f.key.clone(), valid_field(f));
    }
    if values.is_empty() {
        let f = fields
            .iter()
            .find(|f| f.key != "notes" && !f.when_closed.unwrap_or(false))
            .unwrap();
        values.insert(f.key.clone(), valid_field(f));
    }
    Value::Object(values)
}
#[test]
fn all_thirty_five_catalogue_forms_save_through_native_validation_with_their_required_links() {
    let (mut db, cache) = setup();
    let mut courses = BTreeMap::new();
    for template in &specialties::catalogue().unwrap().forms {
        let specialty = specialties::catalogue()
            .unwrap()
            .specialties
            .iter()
            .find(|s| s.forms.contains(&template.id))
            .unwrap();
        select(&mut db, &cache, &specialty.id, &[]);
        let mut values = valid_object(&template.fields);
        if template.id == "pregnancy" {
            values["lmpDate"] = "2026-01-01".into();
        }
        if template.kind == "course" {
            let id = save_course(
                &mut db,
                &cache,
                None,
                None,
                course(&template.id, &values.to_string()),
            )
            .unwrap();
            courses.insert(template.id.clone(), id);
        } else {
            let mut input = entry(&template.id, &values.to_string());
            if let Some(link) = &template.course {
                if link.required {
                    let parent = &link.forms[0];
                    let id = if let Some(id) = courses.get(parent) {
                        id.clone()
                    } else {
                        let mut v = valid_object(&form(parent).unwrap().fields);
                        if parent == "pregnancy" {
                            v["lmpDate"] = "2026-01-01".into();
                        }
                        let id = save_course(
                            &mut db,
                            &cache,
                            None,
                            None,
                            course(parent, &v.to_string()),
                        )
                        .unwrap();
                        courses.insert(parent.clone(), id.clone());
                        id
                    };
                    input.course_id = Some(id);
                }
            }
            if !template.measurements.is_empty() {
                input.measurement = Some(measurement(&template.measurements));
            }
            save_entry(&mut db, &cache, None, None, input)
                .unwrap_or_else(|e| panic!("{}: {e}", template.id));
        }
    }
    assert!(count(&db, "clinical_entries") >= 28);
    assert!(count(&db, "clinical_courses") >= 6);
}
#[test]
fn inactive_forms_refuse_create_update_and_delete_even_after_an_open_dialog() {
    let (mut db, cache) = setup();
    select(&mut db, &cache, "nutrition", &[]);
    let c = course("nutrition_plan", r#"{"goal":"CLINICAL_SECRET"}"#);
    let id = save_course(&mut db, &cache, None, None, c.clone()).unwrap();
    let mut e = entry("nutrition_followup", r#"{"adherence":0}"#);
    e.measurement = Some(measurement(
        &form("nutrition_followup").unwrap().measurements,
    ));
    let eid = save_entry(&mut db, &cache, None, None, e.clone()).unwrap();
    select(&mut db, &cache, "dental", &[]);
    for id_value in [None, Some(id.clone())] {
        let revision = id_value.as_ref().map(|_| 1);
        assert_eq!(
            save_course(&mut db, &cache, id_value, revision, c.clone()).unwrap_err(),
            "CLINICAL_FORM_INACTIVE"
        );
    }
    e.measurement = None;
    for id_value in [None, Some(eid.clone())] {
        let revision = id_value.as_ref().map(|_| 1);
        assert_eq!(
            save_entry(&mut db, &cache, id_value, revision, e.clone()).unwrap_err(),
            "CLINICAL_FORM_INACTIVE"
        );
    }
    assert_eq!(
        delete(&mut db, &cache, "course", &id, 1, "DELETE").unwrap_err(),
        "CLINICAL_FORM_INACTIVE"
    );
    assert_eq!(
        delete(&mut db, &cache, "entry", &eid, 1, "DELETE").unwrap_err(),
        "CLINICAL_FORM_INACTIVE"
    );
    let page = list(&mut db, &cache, "p", "earlier", 0, 25).unwrap();
    assert_eq!(page.records.len(), 2);
    assert!(page.records.iter().all(|r| !r.editable));
}
#[test]
fn shared_course_stays_editable_and_omitted_other_specialty_field_is_preserved() {
    let (mut db, cache) = setup();
    select(&mut db, &cache, "physiotherapy", &["psychiatry"]);
    let id = save_course(
        &mut db,
        &cache,
        None,
        None,
        course(
            "therapy_course",
            r#"{"problem":"A","homeProgramme":"CLINICAL_SECRET"}"#,
        ),
    )
    .unwrap();
    let before = record(&db, "course", &id).unwrap();
    select(&mut db, &cache, "psychiatry", &[]);
    let input = course("therapy_course", r#"{"problem":"B"}"#);
    save_course(&mut db, &cache, Some(id.clone()), Some(1), input).unwrap();
    let after = record(&db, "course", &id).unwrap();
    assert_eq!(
        after.values["homeProgramme"],
        before.values["homeProgramme"]
    );
    assert_eq!(after.template_version, before.template_version);
    assert_eq!(after.author_staff_user_id, before.author_staff_user_id);
    assert!(list(&mut db, &cache, "p", "active", 0, 25).unwrap().records[0].editable);
    assert_eq!(
        save_course(
            &mut db,
            &cache,
            Some(id),
            Some(2),
            course(
                "therapy_course",
                r#"{"problem":"B","homeProgramme":"changed"}"#
            )
        )
        .unwrap_err(),
        "CLINICAL_INVALID"
    );
}
#[test]
fn clinical_roles_sessions_authorship_revisions_and_confirmed_deletion_are_native() {
    let (mut db, cache) = setup();
    db.execute("UPDATE auth_sessions SET staff_user_id='a'", [])
        .unwrap();
    let input = entry("examination", r#"{"complaint":"CLINICAL_SECRET"}"#);
    let id = save_entry(&mut db, &cache, None, None, input.clone()).unwrap();
    db.execute("UPDATE auth_sessions SET staff_user_id='b'", [])
        .unwrap();
    assert!(!list(&mut db, &cache, "p", "all", 0, 25).unwrap().records[0].editable);
    assert_eq!(
        save_entry(&mut db, &cache, Some(id.clone()), Some(1), input.clone()).unwrap_err(),
        "DATA_FORBIDDEN"
    );
    assert_eq!(
        delete(&mut db, &cache, "entry", &id, 1, "DELETE").unwrap_err(),
        "DATA_FORBIDDEN"
    );
    db.execute("UPDATE auth_sessions SET staff_user_id='admin'", [])
        .unwrap();
    save_entry(&mut db, &cache, Some(id.clone()), Some(1), input.clone()).unwrap();
    assert_eq!(
        record(&db, "entry", &id)
            .unwrap()
            .author_staff_user_id
            .as_deref(),
        Some("a")
    );
    assert_eq!(
        save_entry(&mut db, &cache, Some(id.clone()), Some(1), input.clone()).unwrap_err(),
        "CLINICAL_STALE"
    );
    assert_eq!(
        delete(&mut db, &cache, "entry", &id, 2, "no").unwrap_err(),
        "CLINICAL_CONFIRMATION"
    );
    db.execute(
        "UPDATE staff_users SET role='receptionist' WHERE id='admin'",
        [],
    )
    .unwrap();
    assert_eq!(
        list(&mut db, &cache, "p", "all", 0, 25).unwrap_err(),
        "DATA_FORBIDDEN"
    );
    assert_eq!(
        save_entry(&mut db, &cache, None, None, input.clone()).unwrap_err(),
        "DATA_FORBIDDEN"
    );
    assert_eq!(
        save_course(&mut db, &cache, None, None, course("therapy_course", "{}")).unwrap_err(),
        "DATA_FORBIDDEN"
    );
    assert_eq!(
        delete(&mut db, &cache, "entry", &id, 2, "DELETE").unwrap_err(),
        "DATA_FORBIDDEN"
    );
    assert_eq!(
        delete(&mut db, &cache, "course", &id, 2, "DELETE").unwrap_err(),
        "DATA_FORBIDDEN"
    );
    db.execute_batch(
        "UPDATE staff_users SET role='admin' WHERE id='admin';DELETE FROM auth_sessions",
    )
    .unwrap();
    assert_eq!(
        list(&mut db, &cache, "p", "all", 0, 25).unwrap_err(),
        "DATA_UNAUTHENTICATED"
    );
    assert_eq!(
        save_entry(&mut db, &cache, None, None, input).unwrap_err(),
        "DATA_UNAUTHENTICATED"
    );
}
#[test]
fn native_values_reject_unknown_wrong_types_extra_keys_rows_limits_and_malformed_json() {
    let (mut db, cache) = setup();
    for json in [
        "not json",
        "[]",
        "null",
        r#"{"unknown":"x"}"#,
        r#"{"complaint":12}"#,
        r#"{"notes":"alone"}"#,
        r#"{"complaint":"\u0000"}"#,
    ] {
        assert!(
            save_entry(&mut db, &cache, None, None, entry("examination", json)).is_err(),
            "{json}"
        );
    }
    let long = serde_json::json!({"complaint":"x".repeat(4001)}).to_string();
    assert!(save_entry(&mut db, &cache, None, None, entry("examination", &long)).is_err());
    assert!(save_entry(
        &mut db,
        &cache,
        None,
        None,
        entry("examination", &" ".repeat(65537))
    )
    .is_err());
    for json in [
        r#"{"results":[]}"#,
        r#"{"results":[{"test":"A"}]}"#,
        r#"{"results":[{"test":"A","value":"B","extra":"X"}]}"#,
        r#"{"results":[{"test":"A","value":5}]}"#,
        r#"{"sampleDate":"2025-02-29","results":[{"test":"A","value":"B"}]}"#,
    ] {
        assert!(save_entry(&mut db, &cache, None, None, entry("lab_results", json)).is_err());
    }
    let rows = serde_json::json!({"results":vec![serde_json::json!({"test":"A","value":"B"});41]})
        .to_string();
    assert!(save_entry(&mut db, &cache, None, None, entry("lab_results", &rows)).is_err());
    select(&mut db, &cache, "neurology", &[]);
    for json in [
        r#"{"type":"unknown"}"#,
        r#"{"type":"seizure","attacks":1.5}"#,
        r#"{"type":"seizure","attacks":10001}"#,
    ] {
        assert!(save_entry(&mut db, &cache, None, None, entry("attack_log", json)).is_err());
    }
    let mut template: Form =
        serde_json::from_value(serde_json::to_value(form("examination").unwrap()).unwrap())
            .unwrap();
    template.fields[0].retired = true;
    assert!(validate_values(
        &template,
        r#"{"complaint":"x"}"#,
        None,
        &specialties::current_selection(&db).unwrap(),
        None,
        false
    )
    .is_err());
    assert_eq!(count(&db, "clinical_entries"), 0);
}
#[test]
fn ownership_closed_courses_and_course_with_entries_are_refused_with_composite_fk() {
    let (mut db, cache) = setup();
    select(&mut db, &cache, "physiotherapy", &[]);
    let id = save_course(
        &mut db,
        &cache,
        None,
        None,
        course("therapy_course", r#"{"problem":"A"}"#),
    )
    .unwrap();
    let mut input = entry("therapy_session", r#"{"painBefore":0}"#);
    input.course_id = Some(id.clone());
    input.patient_id = "other".into();
    input.appointment_id = Some("other-visit".into());
    assert_eq!(
        save_entry(&mut db, &cache, None, None, input.clone()).unwrap_err(),
        "CLINICAL_INVALID"
    );
    input.patient_id = "p".into();
    assert_eq!(
        save_entry(&mut db, &cache, None, None, input.clone()).unwrap_err(),
        "CLINICAL_INVALID"
    );
    input.appointment_id = Some("visit".into());
    let eid = save_entry(&mut db, &cache, None, None, input.clone()).unwrap();
    assert_eq!(
        delete(&mut db, &cache, "course", &id, 1, "DELETE").unwrap_err(),
        "CLINICAL_COURSE_HAS_ENTRIES"
    );
    let mut closed = course("therapy_course", r#"{"problem":"A"}"#);
    closed.status = "closed".into();
    save_course(&mut db, &cache, Some(id.clone()), Some(1), closed).unwrap();
    assert_eq!(
        save_entry(&mut db, &cache, None, None, input.clone()).unwrap_err(),
        "CLINICAL_COURSE_CLOSED"
    );
    assert_eq!(
        save_entry(&mut db, &cache, Some(eid.clone()), Some(1), input).unwrap_err(),
        "CLINICAL_COURSE_CLOSED"
    );
    assert_eq!(
        delete(&mut db, &cache, "entry", &eid, 1, "DELETE").unwrap_err(),
        "CLINICAL_COURSE_CLOSED"
    );
    assert!(db
        .execute(
            "UPDATE clinical_entries SET patient_id='other' WHERE id=?1",
            [&eid]
        )
        .is_err());
    let saved_selection = serde_json::to_string(&specialties::get(&db, &cache).unwrap()).unwrap();
    crate::delete_clinic_data_core(&mut db, &cache, "patients").unwrap();
    assert_eq!(count(&db, "clinical_courses"), 0);
    assert_eq!(count(&db, "clinical_entries"), 0);
    assert_eq!(
        serde_json::to_string(&specialties::get(&db, &cache).unwrap()).unwrap(),
        saved_selection
    );
}
#[test]
fn entry_measurement_and_both_audits_roll_back_on_either_side_and_final_audit_failure() {
    let (mut db, cache) = setup();
    select(&mut db, &cache, "cardiology", &[]);
    let mut input = entry("cardiac_investigation", r#"{"type":"ecg"}"#);
    input.measurement = Some(measurement(
        &form("cardiac_investigation").unwrap().measurements,
    ));
    let mut bad = input.clone();
    bad.measurement.as_mut().unwrap().systolic = Some(1.0);
    assert!(save_entry(&mut db, &cache, None, None, bad).is_err());
    assert_eq!(count(&db, "clinical_entries"), 0);
    assert_eq!(count(&db, "patient_measurements"), 0);
    for trigger in ["CREATE TRIGGER fail BEFORE INSERT ON clinical_entries BEGIN SELECT RAISE(ABORT,'forced'); END", "CREATE TRIGGER fail BEFORE INSERT ON patient_measurements BEGIN SELECT RAISE(ABORT,'forced'); END", "CREATE TRIGGER fail BEFORE INSERT ON audit_log WHEN NEW.action='clinical.entry.create' BEGIN SELECT RAISE(ABORT,'forced'); END"] {
        db.execute_batch(trigger).unwrap();assert!(save_entry(&mut db,&cache,None,None,input.clone()).is_err());assert_eq!(count(&db,"clinical_entries"),0);assert_eq!(count(&db,"patient_measurements"),0);db.execute_batch("DROP TRIGGER fail").unwrap();
    }
    save_entry(&mut db, &cache, None, None, input).unwrap();
    assert_eq!(count(&db, "clinical_entries"), 1);
    assert_eq!(count(&db, "patient_measurements"), 1);
    let audits: Vec<String> = collect(
        &db,
        "SELECT details_json FROM audit_log WHERE action LIKE 'clinical.%'",
        [],
        |r| r.get(0),
    )
    .unwrap();
    assert_eq!(audits.len(), 1);
    let details: Value = serde_json::from_str(&audits[0]).unwrap();
    assert_eq!(
        details
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>(),
        ["patientId".to_string(), "formId".to_string()]
            .into_iter()
            .collect()
    );
    assert!(!audits[0].contains("ecg"));
}
#[test]
fn paging_earlier_records_and_json_corruption_fail_without_reception_disclosure() {
    let (mut db, cache) = setup();
    for _ in 0..30 {
        save_entry(
            &mut db,
            &cache,
            None,
            None,
            entry("examination", r#"{"complaint":"CLINICAL_SECRET"}"#),
        )
        .unwrap();
    }
    let p = list(&mut db, &cache, "p", "active", 0, 25).unwrap();
    assert_eq!(p.records.len(), 25);
    assert_eq!(p.next_offset, Some(25));
    assert_eq!(
        list(&mut db, &cache, "p", "active", 25, 25)
            .unwrap()
            .records
            .len(),
        5
    );
    select(&mut db, &cache, "dental", &[]);
    let p = list(&mut db, &cache, "p", "earlier", 0, 25).unwrap();
    assert_eq!(p.records.len(), 25);
    assert!(p.records.iter().all(|r| !r.editable));
    assert!(list(&mut db, &cache, "p", "active", 0, 25)
        .unwrap()
        .records
        .is_empty());
    db.execute_batch("PRAGMA ignore_check_constraints=ON;UPDATE clinical_entries SET values_json='[]';PRAGMA ignore_check_constraints=OFF").unwrap();
    assert!(list(&mut db, &cache, "p", "earlier", 0, 25).is_err());
    db.execute(
        "UPDATE staff_users SET role='receptionist' WHERE id='admin'",
        [],
    )
    .unwrap();
    assert_eq!(
        list(&mut db, &cache, "p", "earlier", 0, 25).unwrap_err(),
        "DATA_FORBIDDEN"
    );
}

#[test]
fn clinical_values_never_enter_csv_global_search_or_notifications() {
    let (mut db, cache) = setup();
    save_entry(
        &mut db,
        &cache,
        None,
        None,
        entry("examination", r#"{"complaint":"DISTINCT_CLINICAL_SECRET"}"#),
    )
    .unwrap();
    for kind in ["patients", "appointments"] {
        assert!(!crate::clinic_csv(&db, &cache, kind)
            .unwrap()
            .contains("DISTINCT_CLINICAL_SECRET"));
    }
    assert!(super::super::patients::search(
        &db,
        &cache,
        "DISTINCT_CLINICAL_SECRET".into(),
        "name".into()
    )
    .unwrap()
    .is_empty());
    let rows = super::super::appointment_reads::notifications(
        &db,
        &cache,
        "2026-01-02T00:00:00.000Z".into(),
    )
    .unwrap();
    assert!(!serde_json::to_string(&rows)
        .unwrap()
        .contains("DISTINCT_CLINICAL_SECRET"));
}
#[test]
fn thirteenth_migration_is_atomic_retryable_and_keeps_real_schema_twelve_rows() {
    use sha2::{Digest, Sha384};
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::configure(&db).unwrap();
    db.execute_batch(crate::database::HISTORY).unwrap();
    for (i, (description, sql)) in crate::database::MIGRATIONS.iter().take(12).enumerate() {
        db.execute_batch(sql).unwrap();
        db.execute("INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES (?1,?2,1,?3,0)",params![i+1,description,Sha384::digest(sql.replace("\r\n","\n").as_bytes()).to_vec()]).unwrap();
    }
    db.execute_batch("INSERT INTO clinic_settings(id,clinic_name,created_at,updated_at) VALUES ('default','Real old clinic','original','unchanged');UPDATE clinic_specialties SET specialty_id='nutrition';INSERT INTO patients(id,full_name,created_at,updated_at) VALUES ('p','P','original','unchanged');INSERT INTO patient_measurements(id,patient_id,measured_at,extra_json,revision,created_at,updated_at) VALUES ('m','p','2026-01-01T00:00:00.123Z','{\"waistCm\":90.125}',9,'original','unchanged');CREATE TRIGGER fail_thirteen BEFORE INSERT ON _sqlx_migrations WHEN NEW.version=13 BEGIN SELECT RAISE(ABORT,'forced'); END").unwrap();
    let before:String=db.query_row("SELECT extra_json||measured_at||revision||created_at||updated_at FROM patient_measurements",[],|r|r.get(0)).unwrap();
    assert!(crate::database::initialize(&mut db).is_err());
    assert!(!crate::sqlite_table_exists(&db, "clinical_courses").unwrap());
    assert!(!crate::sqlite_table_exists(&db, "clinical_entries").unwrap());
    assert_eq!(crate::database::check_history(&db).unwrap(), 12);
    db.execute_batch("DROP TRIGGER fail_thirteen").unwrap();
    crate::database::initialize(&mut db).unwrap();
    assert_eq!(db.query_row("SELECT extra_json||measured_at||revision||created_at||updated_at FROM patient_measurements",[],|r|r.get::<_,String>(0)).unwrap(),before);
    assert_eq!(
        specialties::current_selection(&db).unwrap().primary,
        "nutrition"
    );
    assert_eq!(count(&db, "clinical_courses"), 0);
    assert_eq!(count(&db, "clinical_entries"), 0);
}

#[test]
fn pregnancy_rules_dates_and_linked_summary_read_values_without_patient_sex_or_rewriting_course() {
    let (mut db, cache) = setup();
    select(&mut db, &cache, "obgyn", &[]);
    for json in [
        r#"{"riskNotes":"only"}"#,
        r#"{"lmpDate":"2025-02-29"}"#,
        r#"{"lmpDate":"2024-01-01","cycleDays":19}"#,
    ] {
        assert_eq!(
            save_course(&mut db, &cache, None, None, course("pregnancy", json)).unwrap_err(),
            "CLINICAL_INVALID"
        );
    }
    let id = save_course(
        &mut db,
        &cache,
        None,
        None,
        course("pregnancy", r#"{"lmpDate":"2024-02-29","cycleDays":28}"#),
    )
    .unwrap();
    let before = record(&db, "course", &id).unwrap();
    let mut visit = entry("antenatal_visit", r#"{"fetalHeartRate":140}"#);
    visit.course_id = Some(id.clone());
    visit.measurement = Some(measurement(&form("antenatal_visit").unwrap().measurements));
    save_entry(&mut db, &cache, None, None, visit).unwrap();
    let page = list(&mut db, &cache, "p", "active", 0, 25).unwrap();
    assert_eq!(page.related_courses.len(), 1);
    assert_eq!(page.related_courses[0].values["lmpDate"], "2024-02-29");
    let after = record(&db, "course", &id).unwrap();
    assert_eq!(before.values, after.values);
    assert_eq!(before.revision, after.revision);
    assert_eq!(before.updated_at, after.updated_at);
}
#[test]
fn eye_axis_limits_and_full_patient_iop_trend_keep_right_and_left_separate_after_switch() {
    let (mut db, cache) = setup();
    select(&mut db, &cache, "ophthalmology", &[]);
    for json in [
        r#"{"cylinderRight":-0.5}"#,
        r#"{"cylinderRight":0,"axisRight":30}"#,
        r#"{"sphereLeft":-41}"#,
        r#"{"cylinderLeft":-0.5,"axisLeft":181}"#,
    ] {
        assert_eq!(
            save_entry(&mut db, &cache, None, None, entry("eye_examination", json)).unwrap_err(),
            "CLINICAL_INVALID"
        );
    }
    save_entry(&mut db,&cache,None,None,entry("eye_examination",r#"{"sphereRight":1.25,"cylinderRight":-0.5,"axisRight":90,"iopMmHgRight":0,"iopMmHgLeft":15}"#)).unwrap();
    let mut second = entry("eye_examination", r#"{"iopMmHgRight":12,"iopMmHgLeft":16}"#);
    second.recorded_at = "2026-01-02T00:00:00.123Z".into();
    save_entry(&mut db, &cache, None, None, second).unwrap();
    select(&mut db, &cache, "general", &[]);
    let page = list(&mut db, &cache, "p", "earlier", 0, 1).unwrap();
    assert_eq!(page.records.len(), 1);
    assert_eq!(page.eye_trend.len(), 2);
    assert_eq!(page.eye_trend[0].right, Some(0.0));
    assert_eq!(page.eye_trend[0].left, Some(15.0));
    assert_eq!(page.eye_trend[1].right, Some(12.0));
    assert!(!page.records[0].editable);
}

#[test]
fn same_tooth_finding_planned_done_retains_three_rows_and_latest_by_record_date_then_creation() {
    let (mut db, cache) = setup();
    select(&mut db, &cache, "dental", &[]);
    for (index, status) in ["finding", "planned", "done"].iter().enumerate() {
        let mut e = entry(
            "tooth_record",
            &serde_json::json!({"tooth":"11","status":status,"condition":"caries"}).to_string(),
        );
        e.recorded_at = format!("2026-01-0{}T00:00:00.000Z", index + 1);
        save_entry(&mut db, &cache, None, None, e).unwrap();
    }
    let page = list_filtered(
        &mut db,
        &cache,
        "p",
        "all",
        0,
        25,
        Some("tooth_record"),
        Some("11"),
    )
    .unwrap();
    assert_eq!(page.records.len(), 3);
    assert_eq!(page.tooth_latest.len(), 1);
    assert_eq!(page.tooth_latest[0].values["status"], "done");
    assert_eq!(page.records[0].values["status"], "done");
    let mut same_date = entry(
        "tooth_record",
        r#"{"tooth":"11","status":"finding","condition":"filling"}"#,
    );
    same_date.recorded_at = "2026-01-03T00:00:00.000Z".into();
    let newest = save_entry(&mut db, &cache, None, None, same_date).unwrap();
    db.execute(
        "UPDATE clinical_entries SET created_at='9999' WHERE id=?1",
        [&newest],
    )
    .unwrap();
    assert_eq!(
        list(&mut db, &cache, "p", "all", 0, 25)
            .unwrap()
            .tooth_latest[0]
            .id,
        newest
    );
    let choices = &form("tooth_record")
        .unwrap()
        .fields
        .iter()
        .find(|f| f.key == "tooth")
        .unwrap()
        .choices;
    for choice in choices.as_ref().unwrap().iter().filter(|c| c.value != "11") {
        save_entry(
            &mut db,
            &cache,
            None,
            None,
            entry(
                "tooth_record",
                &serde_json::json!({"tooth":choice.value,"status":"finding","condition":"caries"})
                    .to_string(),
            ),
        )
        .unwrap();
    }
    assert_eq!(
        list(&mut db, &cache, "p", "all", 0, 25)
            .unwrap()
            .tooth_latest
            .len(),
        52
    );
    assert_eq!(
        list_filtered(
            &mut db,
            &cache,
            "p",
            "all",
            0,
            2,
            Some("tooth_record"),
            Some("11")
        )
        .unwrap()
        .next_offset,
        Some(2)
    );
    assert!(list_filtered(
        &mut db,
        &cache,
        "p",
        "all",
        0,
        25,
        Some("tooth_record"),
        Some("19")
    )
    .is_err());
    assert!(save_entry(
        &mut db,
        &cache,
        None,
        None,
        entry(
            "tooth_record",
            r#"{"tooth":"91","status":"finding","condition":"caries"}"#
        )
    )
    .is_err());
}
#[test]
fn dental_stages_sessions_lab_rows_and_real_counts_are_preserved_and_validate_links() {
    let (mut db, cache) = setup();
    select(&mut db, &cache, "dental", &[]);
    let id=save_course(&mut db,&cache,None,None,course("dental_plan",r#"{"type":"general","stages":[{"stage":"A","plannedDate":"2026-01-01","done":"no"}],"plannedSessions":1}"#)).unwrap();
    for _ in 0..2 {
        let mut e = entry(
            "dental_session",
            r#"{"teeth":["11","51"],"labWork":[{"item":"A","laboratory":"B","shade":"C","sentDate":"2026-01-01","receivedDate":"2026-01-03"}]}"#,
        );
        e.course_id = Some(id.clone());
        save_entry(&mut db, &cache, None, None, e).unwrap();
    }
    let page = list(&mut db, &cache, "p", "active", 0, 25).unwrap();
    assert_eq!(page.open_courses[0].entry_counts["dental_session"], 2);
    assert_eq!(page.open_courses[0].values["plannedSessions"], 1);
    let mut bad = entry("dental_session", r#"{"workDone":"A"}"#);
    bad.course_id = Some(id);
    bad.patient_id = "other".into();
    bad.appointment_id = None;
    assert_eq!(
        save_entry(&mut db, &cache, None, None, bad).unwrap_err(),
        "CLINICAL_INVALID"
    );
    assert!(save_entry(
        &mut db,
        &cache,
        None,
        None,
        entry(
            "dental_session",
            r#"{"labWork":[{"item":"A","sentDate":"2025-02-29"}]}"#
        )
    )
    .is_err());
}
#[test]
fn measurements_are_optional_and_a_measurement_only_visit_is_saved_and_correctable() {
    let (mut db, cache) = setup();
    select(&mut db, &cache, "cardiology", &["nutrition"]);
    save_entry(
        &mut db,
        &cache,
        None,
        None,
        entry("cardiac_investigation", r#"{"type":"echocardiogram"}"#),
    )
    .unwrap();
    assert_eq!(count(&db, "patient_measurements"), 0);
    let empty = entry("nutrition_followup", "{}");
    assert_eq!(
        save_entry(&mut db, &cache, None, None, empty.clone()).unwrap_err(),
        "CLINICAL_INVALID"
    );
    let mut weighed = empty.clone();
    weighed.measurement = Some(measurement(&["weightKg".into()]));
    let id = save_entry(&mut db, &cache, None, None, weighed).unwrap();
    assert_eq!(count(&db, "patient_measurements"), 1);
    save_entry(&mut db, &cache, Some(id.clone()), Some(1), empty.clone()).unwrap();
    let filled = entry("nutrition_followup", r#"{"adherence":5}"#);
    save_entry(&mut db, &cache, Some(id.clone()), Some(2), filled).unwrap();
    assert_eq!(
        save_entry(&mut db, &cache, Some(id), Some(3), empty).unwrap_err(),
        "CLINICAL_INVALID"
    );
    let mut required = entry("cardiac_investigation", "{}");
    required.measurement = Some(measurement(&["pulse".into()]));
    assert_eq!(
        save_entry(&mut db, &cache, None, None, required).unwrap_err(),
        "CLINICAL_INVALID"
    );
    assert_eq!(count(&db, "patient_measurements"), 1);
}
#[test]
fn mistyped_future_record_time_is_refused_but_an_unchanged_stored_time_stays_correctable() {
    let (mut db, cache) = setup();
    select(&mut db, &cache, "dental", &[]);
    let json = r#"{"tooth":"11","status":"finding","condition":"caries"}"#;
    let mut future = entry("tooth_record", json);
    future.recorded_at = "2999-01-01T00:00:00.000Z".into();
    assert_eq!(
        save_entry(&mut db, &cache, None, None, future.clone()).unwrap_err(),
        "CLINICAL_INVALID"
    );
    let id = save_entry(&mut db, &cache, None, None, entry("tooth_record", json)).unwrap();
    assert_eq!(
        save_entry(&mut db, &cache, Some(id.clone()), Some(1), future.clone()).unwrap_err(),
        "CLINICAL_INVALID"
    );
    db.execute(
        "UPDATE clinical_entries SET recorded_at=?1",
        [&future.recorded_at],
    )
    .unwrap();
    save_entry(&mut db, &cache, Some(id.clone()), Some(1), future).unwrap();
    save_entry(&mut db, &cache, Some(id), Some(2), entry("tooth_record", json)).unwrap();
}
