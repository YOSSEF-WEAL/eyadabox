use super::tests::{course, entry, measurement, select, setup, valid_object};
use super::*;
use rusqlite::types::Value as SqlValue;
use sha2::{Digest, Sha384};

fn rows(db: &Connection, query: &str) -> Vec<Vec<SqlValue>> {
    let mut statement = db.prepare(query).unwrap();
    let count = statement.column_count();
    statement
        .query_map([], |r| (0..count).map(|i| r.get(i)).collect())
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}
fn clinical_snapshot(db: &Connection) -> Vec<Vec<Vec<SqlValue>>> {
    [
        "clinical_courses",
        "clinical_entries",
        "patient_measurements",
    ]
    .into_iter()
    .map(|table| rows(db, &format!("SELECT * FROM {table} ORDER BY id")))
    .collect()
}
fn populate(db: &mut Connection, cache: &Cache) {
    let mut courses = BTreeMap::new();
    for template in &specialties::catalogue().unwrap().forms {
        let specialty = specialties::catalogue()
            .unwrap()
            .specialties
            .iter()
            .find(|s| s.forms.contains(&template.id))
            .unwrap();
        select(db, cache, &specialty.id, &[]);
        let mut values = valid_object(&template.fields);
        if template.id == "pregnancy" {
            values["lmpDate"] = "2026-01-01".into();
        }
        if template.kind == "course" {
            let id = save_course(
                db,
                cache,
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
                    input.course_id = Some(courses[&link.forms[0]].clone());
                }
            }
            if !template.measurements.is_empty() {
                input.measurement = Some(measurement(&template.measurements));
            }
            save_entry(db, cache, None, None, input).unwrap();
        }
    }
    select(db, cache, "general", &["nutrition", "pediatrics"]);
    for f in &specialties::catalogue().unwrap().measurements {
        super::super::medical::save_measurement(
            db,
            cache,
            "p".into(),
            None,
            None,
            measurement(&[f.key.clone()]),
        )
        .unwrap();
    }
}
#[test]
fn all_240_ordered_switch_and_return_pairs_leave_every_clinical_byte_revision_and_time_unchanged_and_refuse_inactive_crud(
) {
    let (mut db, cache) = setup();
    populate(&mut db, &cache);
    let before = clinical_snapshot(&db);
    let stored = list(&mut db, &cache, "p", "all", 0, 100).unwrap().records;
    assert_eq!(stored.len(), 35);
    let catalogue = specialties::catalogue().unwrap();
    let mut pairs = 0;
    let mut refusals = 0;
    for a in &catalogue.specialties {
        for b in &catalogue.specialties {
            if a.id == b.id {
                continue;
            }
            select(&mut db, &cache, &a.id, &[]);
            assert_eq!(clinical_snapshot(&db), before);
            select(&mut db, &cache, &b.id, &[]);
            assert_eq!(clinical_snapshot(&db), before, "{} -> {}", a.id, b.id);
            let page = list(&mut db, &cache, "p", "all", 0, 100).unwrap();
            for r in &page.records {
                assert_eq!(
                    r.editable,
                    b.forms.contains(&r.template_id),
                    "{} -> {}: {}",
                    a.id,
                    b.id,
                    r.template_id
                );
            }
            for template in a.forms.iter().filter(|id| !b.forms.contains(id)) {
                let row = stored.iter().find(|r| &r.template_id == template).unwrap();
                let json = row.values.to_string();
                if row.kind == "course" {
                    let input = course(template, &json);
                    assert_eq!(
                        save_course(&mut db, &cache, None, None, input.clone()).unwrap_err(),
                        "CLINICAL_FORM_INACTIVE"
                    );
                    assert_eq!(
                        save_course(
                            &mut db,
                            &cache,
                            Some(row.id.clone()),
                            Some(row.revision),
                            input
                        )
                        .unwrap_err(),
                        "CLINICAL_FORM_INACTIVE"
                    );
                } else {
                    let mut input = entry(template, &json);
                    input.course_id = row.course_id.clone();
                    assert_eq!(
                        save_entry(&mut db, &cache, None, None, input.clone()).unwrap_err(),
                        "CLINICAL_FORM_INACTIVE"
                    );
                    assert_eq!(
                        save_entry(
                            &mut db,
                            &cache,
                            Some(row.id.clone()),
                            Some(row.revision),
                            input
                        )
                        .unwrap_err(),
                        "CLINICAL_FORM_INACTIVE"
                    );
                }
                assert_eq!(
                    delete(&mut db, &cache, &row.kind, &row.id, row.revision, "DELETE")
                        .unwrap_err(),
                    "CLINICAL_FORM_INACTIVE"
                );
                refusals += 3;
            }
            select(&mut db, &cache, &a.id, &[]);
            assert_eq!(
                clinical_snapshot(&db),
                before,
                "{} -> {} -> {}",
                a.id,
                b.id,
                a.id
            );
            pairs += 1;
        }
    }
    assert_eq!(pairs, 240);
    assert!(refusals > 1000);
}
struct Workspace(std::path::PathBuf);
impl Workspace {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "eyadabox-clinical-proof-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Workspace {
    fn drop(&mut self) {
        let p = self.0.canonicalize().unwrap();
        assert!(p.starts_with(std::env::temp_dir().canonicalize().unwrap()));
        assert!(p
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("eyadabox-clinical-proof-"));
        std::fs::remove_dir_all(p).unwrap();
    }
}
fn old_database(db: &Connection, version: usize) {
    crate::database::configure(db).unwrap();
    db.execute_batch(crate::database::HISTORY).unwrap();
    for (i, (description, sql)) in crate::database::MIGRATIONS.iter().take(version).enumerate() {
        db.execute_batch(sql).unwrap();
        db.execute("INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES (?1,?2,1,?3,0)",params![i+1,description,Sha384::digest(sql.replace("\r\n","\n").as_bytes()).to_vec()]).unwrap();
    }
    db.execute_batch("INSERT INTO clinic_settings(id,clinic_name,created_at,updated_at) VALUES ('default','Preserved clinic','original','unchanged');INSERT INTO staff_users(id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES ('admin','admin','hash','Admin','admin',1,'original','unchanged');INSERT INTO auth_sessions VALUES ('local','admin',9999999999,'0');INSERT INTO patients(id,full_name,notes,created_at,updated_at) VALUES ('p','Patient','PRESERVE_ALL_OLD_VALUES','original','unchanged');INSERT INTO practitioners(id,display_name,specialty,created_at,updated_at) VALUES ('doctor','Doctor','Do not infer dentistry','original','unchanged');INSERT INTO appointments(id,patient_id,practitioner_id,starts_at,ends_at,status,created_at,updated_at) VALUES ('a','p','doctor','2024-11-03T06:30:15.123Z','2024-11-03T07:00:15.123Z','arrived','original','unchanged');").unwrap();
    if version >= 5 {
        db.execute_batch("INSERT INTO patient_private_notes VALUES ('note','p','admin',x'0102',x'030405','original','unchanged')").unwrap();
    }
    if version >= 6 {
        db.execute_batch("INSERT INTO practitioner_time_off(id,practitioner_id,first_date,last_date,reason,revision,created_at,updated_at) VALUES ('off','doctor','2026-01-01','2026-01-02','Preserve',7,'original','unchanged')").unwrap();
    }
    if version >= 7 {
        db.execute_batch("INSERT INTO appointment_queue(appointment_id,arrived_at,position,revision) VALUES ('a','2024-11-03T06:30:15.123Z',1,7)").unwrap();
    }
    if version >= 8 {
        db.execute_batch("INSERT INTO patient_medical_profiles(patient_id,allergy_state,allergies_json,chronic_conditions,current_medications,revision,updated_by,updated_at) VALUES ('p','recorded','[\"ALLERGY\"]','CONDITION','MEDICATION',9,'admin','unchanged');INSERT INTO patient_measurements(id,patient_id,author_staff_user_id,measured_at,systolic,diastolic,weight_kg,height_cm,temperature_c,pulse,glucose_mg_dl,revision,created_at,updated_at) VALUES ('m','p','admin','2024-11-03T06:30:15.123Z',120.25,80.125,72.125,180.5,36.75,0,4321.125,19,'original','unchanged');").unwrap();
    }
    if version >= 9 {
        db.execute_batch("INSERT INTO appointment_series(id,patient_id,practitioner_id,created_by,created_at) VALUES ('s','p','doctor','admin','original');UPDATE appointments SET series_id='s'").unwrap();
    }
    if version >= 10 {
        db.execute_batch("INSERT INTO patient_attachments(id,patient_id,appointment_id,category,title,file_date,mime_type,size_bytes,revision,created_at) VALUES ('f','p','a','photo','OLD_TITLE','2024-11-03','image/png',3,7,'original');INSERT INTO patient_attachment_bytes VALUES ('f',x'010203')").unwrap();
    }
    if version >= 11 {
        db.execute_batch("UPDATE clinic_specialties SET specialty_id='nutrition';INSERT INTO clinic_specialties VALUES ('pediatrics',0,1);UPDATE clinic_settings SET specialties_revision=7").unwrap();
    }
    if version >= 12 {
        db.execute_batch("UPDATE patient_measurements SET extra_json='{ \"waistCm\": 91.125, \"hipCm\": 100.25 }';INSERT INTO patient_measurements(id,patient_id,measured_at,extra_json,revision,created_at,updated_at) VALUES ('extra','p','2024-11-03T06:30:15.124Z','{\"headCircumferenceCm\":40.125}',11,'original','unchanged')").unwrap();
    }
    if version >= 13 {
        db.execute_batch("INSERT INTO clinical_courses(id,patient_id,template_id,template_version,values_json,author_staff_user_id,revision,created_at,updated_at,status,started_on) VALUES ('c','p','therapy_course',1,'{ \"problem\": \"OLD_COURSE\", \"homeProgramme\": \"KEPT\" }','admin',9,'original','unchanged','open','2024-11-03');INSERT INTO clinical_entries(id,patient_id,template_id,template_version,values_json,author_staff_user_id,revision,created_at,updated_at,recorded_at,course_id,appointment_id) VALUES ('e','p','therapy_session',1,'{ \"details\": \"OLD_ENTRY\" }','admin',13,'original','unchanged','2024-11-03T06:30:15.123Z','c','a')").unwrap();
    }
    if version >= 14 {
        db.execute_batch("INSERT INTO billing_services(id,name,price_minor,created_at,updated_at) VALUES ('sv','OLD_SERVICE',20005,'original','unchanged');INSERT INTO invoices(number,id,patient_id,appointment_id,practitioner_id,subtotal_minor,discount_minor,issued_by,issued_at,revision) VALUES (41,'inv','p','a','doctor',20005,5,'admin','original',3);INSERT INTO invoice_items VALUES ('inv',0,'sv','OLD_NAME',1,20005);INSERT INTO invoice_payments VALUES (77,'inv','payment',10001,'cash','admin','original')").unwrap();
    }
    if version >= 15 {
        db.execute_batch("INSERT INTO visits(id,patient_id,appointment_id,practitioner_id,practitioner_name,diagnosis,author_staff_user_id,visited_at,updated_at,revision) VALUES ('vi','p','a','doctor','OLD_DOCTOR','OLD_DIAGNOSIS','admin','original','unchanged',4);INSERT INTO prescription_items VALUES ('vi',0,'OLD_MEDICINE','d','f','u','i')").unwrap();
    }
}
fn old_snapshots(db: &Connection) -> Vec<(String, Vec<Vec<SqlValue>>)> {
    let tables:Vec<String>=db.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name").unwrap().query_map([],|r|r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
    tables
        .into_iter()
        .map(|table| {
            let columns: Vec<String> = db
                .prepare(&format!("PRAGMA table_info({table})"))
                .unwrap()
                .query_map([], |r| r.get(1))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            let query = format!(
                "SELECT {} FROM {table} ORDER BY rowid",
                columns
                    .iter()
                    .map(|c| format!("\"{c}\""))
                    .collect::<Vec<_>>()
                    .join(",")
            );
            let snapshot = rows(db, &query);
            (query, snapshot)
        })
        .collect()
}
#[test]
fn full_schema_four_through_current_open_snapshot_restore_matrix_preserves_every_old_column_and_selection(
) {
    let w = Workspace::new();
    let mut current = Connection::open_in_memory().unwrap();
    crate::database::initialize(&mut current).unwrap();
    let reference = crate::migration_checksums(&crate::read_migration_rows(&current).unwrap());
    for version in 4..=15 {
        let path = w.0.join(format!("source-{version}.db"));
        let mut db = Connection::open(&path).unwrap();
        old_database(&db, version);
        let before = old_snapshots(&db);
        crate::validate_restore_candidate(&path, Some(&reference)).unwrap();
        let backup = w.0.join(format!("backup-{version}.db"));
        crate::snapshot_sqlite_database(&path, &backup).unwrap();
        crate::validate_restore_candidate(&backup, Some(&reference)).unwrap();
        let restore = w.0.join(format!("restore-{version}.db"));
        crate::snapshot_sqlite_database(&backup, &restore).unwrap();
        crate::database::initialize(&mut db).unwrap();
        let restored = crate::database::initialize_path(&restore).unwrap();
        for candidate in [&db, &restored] {
            for (query, expected) in &before {
                let after = rows(candidate, query);
                if query.contains("FROM _sqlx_migrations") {
                    assert_eq!(&after[..version], expected);
                } else {
                    assert_eq!(&after, expected, "schema {version}: {query}");
                }
            }
            let selected = specialties::get(candidate, &Mutex::new(None)).unwrap();
            assert_eq!(
                selected.primary,
                if version <= 10 {
                    "general"
                } else {
                    "nutrition"
                }
            );
            assert_eq!(selected.revision, if version <= 10 { 1 } else { 7 });
            assert_eq!(
                rows(candidate, "SELECT * FROM pragma_foreign_key_check").len(),
                0
            );
        }
        crate::validate_restore_candidate(&restore, Some(&reference)).unwrap();
    }
}
#[test]
fn every_clinical_and_billing_required_table_and_column_is_checked_only_on_current_backups() {
    let w = Workspace::new();
    let source = w.0.join("source.db");
    let backup = w.0.join("backup.db");
    let db = crate::database::initialize_path(&source).unwrap();
    for (table, column) in [
        ("clinical_courses", "template_id"),
        ("clinical_courses", "ended_on"),
        ("clinical_entries", "values_json"),
        ("clinical_entries", "appointment_id"),
        ("billing_services", "price_minor"),
        ("invoices", "discount_minor"),
        ("invoice_items", "quantity"),
        ("invoice_payments", "method"),
        ("visits", "practitioner_name"),
        ("prescription_items", "medicine"),
    ] {
        crate::snapshot_sqlite_database(&source, &backup).unwrap();
        let bad = Connection::open(&backup).unwrap();
        bad.execute_batch(&format!(
            "ALTER TABLE {table} RENAME COLUMN {column} TO missing_column"
        ))
        .unwrap();
        drop(bad);
        assert_eq!(
            crate::validate_restore_candidate(&backup, None).unwrap_err(),
            "RESTORE_INCOMPATIBLE_SCHEMA"
        );
        std::fs::remove_file(&backup).unwrap();
    }
    for table in ["clinical_entries", "clinical_courses", "invoice_payments", "invoice_items", "prescription_items"] {
        crate::snapshot_sqlite_database(&source, &backup).unwrap();
        let bad = Connection::open(&backup).unwrap();
        bad.execute_batch(&format!("DROP TABLE {table}")).unwrap();
        drop(bad);
        assert!(crate::validate_restore_candidate(&backup, None).is_err());
        std::fs::remove_file(&backup).unwrap();
    }
    drop(db);
}
fn fill_operational(db: &Connection) {
    db.execute_batch("INSERT INTO practitioner_time_off(id,practitioner_id,first_date,last_date,created_at,updated_at) VALUES ('off','doctor','2028-01-01','2028-01-01','0','0');INSERT INTO appointment_queue(appointment_id,arrived_at,position,closed_at,revision) VALUES ('visit','2026-01-01T00:00:00.000Z',1,'2026-01-01T00:30:00.000Z',3);INSERT INTO patient_medical_profiles(patient_id,allergy_state,allergies_json,chronic_conditions,current_medications,revision,updated_by,updated_at) VALUES ('p','recorded','[\"ALLERGY\"]','CONDITION','MEDICATION',7,'admin','unchanged');INSERT INTO appointment_series(id,patient_id,practitioner_id,created_by,created_at) VALUES ('s','p','doctor','admin','original');UPDATE appointments SET series_id='s' WHERE id='visit';INSERT INTO patient_attachments(id,patient_id,appointment_id,category,title,file_date,mime_type,size_bytes,created_at) VALUES ('f','p','visit','photo','TITLE','2026-01-01','image/png',3,'original');INSERT INTO patient_attachment_bytes VALUES ('f',x'010203');").unwrap();
}
#[test]
fn all_cleanup_actions_with_all_new_tables_populated_keep_selection_and_rollback_is_atomic() {
    for action in ["appointments", "patients", "practitioners", "operational"] {
        let (mut db, cache) = setup();
        populate(&mut db, &cache);
        fill_operational(&db);
        let selected = serde_json::to_string(&specialties::get(&db, &cache).unwrap()).unwrap();
        crate::delete_clinic_data_core(&mut db, &cache, action).unwrap();
        for table in [
            "clinical_courses",
            "clinical_entries",
            "patient_measurements",
        ] {
            assert_eq!(
                rows(&db, &format!("SELECT * FROM {table}")).is_empty(),
                matches!(action, "patients" | "operational")
            );
        }
        assert_eq!(
            serde_json::to_string(&specialties::get(&db, &cache).unwrap()).unwrap(),
            selected
        );
        assert!(rows(&db, "SELECT * FROM pragma_foreign_key_check").is_empty());
    }
    let (mut db, cache) = setup();
    populate(&mut db, &cache);
    fill_operational(&db);
    let before = old_snapshots(&db);
    db.execute_batch("CREATE TRIGGER stop_clinical_cleanup BEFORE DELETE ON clinical_entries BEGIN SELECT RAISE(ABORT,'forced'); END").unwrap();
    assert!(crate::delete_clinic_data_core(&mut db, &cache, "patients").is_err());
    for (query, values) in before {
        assert_eq!(rows(&db, &query), values);
    }
}
#[test]
fn factory_safety_copy_contains_all_records_then_fresh_setup_is_required() {
    let w = Workspace::new();
    let live = w.0.join("clinic.db");
    let source = w.0.join("source.db");
    {
        let (mut db, cache) = setup();
        populate(&mut db, &cache);
        fill_operational(&db);
        db.execute("VACUUM INTO ?1", [source.to_string_lossy().as_ref()])
            .unwrap();
    }
    crate::snapshot_sqlite_database(&source, &live).unwrap();
    let before = {
        let db = Connection::open(&live).unwrap();
        old_snapshots(&db)
    };
    crate::stage_database_recovery(&live, &w.0, "factory-safety.db").unwrap();
    let safety = w.0.join("factory-safety.db");
    crate::validate_restore_candidate(&safety, None).unwrap();
    let saved = crate::database::initialize_path(&safety).unwrap();
    for (query, values) in before {
        assert_eq!(rows(&saved, &query), values);
    }
    let fresh = crate::database::initialize_path(&live).unwrap();
    assert!(crate::required(&fresh).unwrap());
    assert!(rows(&fresh, "SELECT * FROM clinical_courses").is_empty());
    assert!(rows(&fresh, "SELECT * FROM clinical_entries").is_empty());
    assert_eq!(
        rows(&fresh, "SELECT specialty_id FROM clinic_specialties"),
        vec![vec![SqlValue::Text("general".into())]]
    );
}
