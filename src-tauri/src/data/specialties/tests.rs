use super::*;
use rusqlite::types::Value;
use sha2::{Digest, Sha384};

fn setup() -> (Connection, Cache) {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::initialize(&mut db).unwrap();
    seed(&db);
    (db, Mutex::new(None))
}
fn seed(db: &Connection) {
    db.execute_batch("INSERT INTO staff_users(id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES ('admin','admin','hash','Admin','admin',1,'0','0'),('second','second','hash','Second','admin',1,'0','0');
      INSERT INTO auth_sessions VALUES ('local','admin',9999999999,'0');
      INSERT INTO patients(id,full_name,notes,created_at,updated_at) VALUES ('patient','Preserved','PRIVATE_PATIENT_VALUE','original','original');
      INSERT INTO practitioners(id,display_name,specialty,created_at,updated_at) VALUES ('p','Doctor','Dental free text must not infer selection','original','original');").unwrap();
}
fn input(primary: &str, additional: &[&str]) -> SelectionInput {
    SelectionInput {
        primary: primary.into(),
        additional: additional.iter().map(|s| s.to_string()).collect(),
    }
}
fn rows(db: &Connection, query: &str) -> Vec<Vec<Value>> {
    let mut statement = db.prepare(query).unwrap();
    let count = statement.column_count();
    statement
        .query_map([], |r| (0..count).map(|i| r.get(i)).collect())
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}
fn selection_rows(db: &Connection) -> Vec<Vec<Value>> {
    rows(db, "SELECT * FROM clinic_specialties ORDER BY position")
}
fn label_exists(root: &serde_json::Value, path: &str) {
    let mut current = root;
    for key in path.split('.') {
        current = &current[key];
    }
    assert!(
        current
            .as_str()
            .is_some_and(|value| !value.trim().is_empty()),
        "Missing {path}"
    );
}
#[test]
fn shared_catalogue_has_all_specialties_forms_typed_fields_and_bilingual_labels() {
    let c = catalogue().unwrap();
    assert_eq!(c.version, 1);
    assert_eq!(c.specialties.len(), 16);
    assert_eq!(c.forms.len(), 35);
    assert_eq!(c.measurements.len(), 20);
    let en: serde_json::Value =
        serde_json::from_str(include_str!("../../../../src/locales/en/common.json")).unwrap();
    let ar: serde_json::Value =
        serde_json::from_str(include_str!("../../../../src/locales/ar/common.json")).unwrap();
    let forms: BTreeSet<_> = c.forms.iter().map(|f| &f.id).collect();
    assert_eq!(forms.len(), c.forms.len());
    let measurements: BTreeSet<_> = c.measurements.iter().map(|m| &m.key).collect();
    assert_eq!(measurements.len(), c.measurements.len());
    let mut ids = BTreeSet::new();
    fn fields(fields: &[Field], depth: usize) {
        let mut keys = BTreeSet::new();
        for f in fields {
            assert!(keys.insert(&f.key));
            assert!(!f.retired);
            match f.r#type.as_str() {
                "text" => assert_eq!(f.max_length, Some(200)),
                "long" => assert_eq!(f.max_length, Some(4000)),
                "number" | "int" => assert!(f.min.unwrap() <= f.max.unwrap()),
                "choice" | "multi" => {
                    let opts = f.choices.as_ref().unwrap();
                    assert!(!opts.is_empty());
                    assert_eq!(
                        opts.iter().map(|o| &o.value).collect::<BTreeSet<_>>().len(),
                        opts.len()
                    );
                }
                "rows" => {
                    assert_eq!(depth, 0);
                    assert!((1..=40).contains(&f.max_rows.unwrap()));
                    fields_check(f.fields.as_ref().unwrap(), depth + 1);
                }
                "date" => {}
                _ => panic!("Unknown field type"),
            }
        }
    }
    fn fields_check(f: &[Field], depth: usize) {
        fields(f, depth);
    }
    for s in &c.specialties {
        assert!(ids.insert(&s.id));
        assert!(s.forms.iter().all(|id| forms.contains(id)));
        assert!(s.measurements.iter().all(|id| measurements.contains(id)));
    }
    for f in &c.forms {
        assert_eq!(f.version, 1);
        assert!(["course", "entry"].contains(&f.kind.as_str()));
        assert!(f.fields.iter().any(|f| f.key == "notes"));
        fields(&f.fields, 0);
        if let Some(link) = &f.course {
            assert!(link.forms.iter().all(|id| forms.contains(id)));
        }
    }
    // Traverse the exact shared bytes: every label/unit/suggestion/override key is translated.
    fn labels(value: &serde_json::Value, en: &serde_json::Value, ar: &serde_json::Value) {
        match value {
            serde_json::Value::String(v) if v.starts_with("clinic.specialties.") => {
                label_exists(en, v);
                label_exists(ar, v);
            }
            serde_json::Value::Array(a) => {
                for v in a {
                    labels(v, en, ar);
                }
            }
            serde_json::Value::Object(o) => {
                for v in o.values() {
                    labels(v, en, ar);
                }
            }
            _ => {}
        }
    }
    labels(&serde_json::from_str(CATALOGUE_JSON).unwrap(), &en, &ar);
    assert_eq!(
        union(&input("ophthalmology", &[]), true).unwrap(),
        vec!["systolic", "diastolic", "glucoseMgDl"]
    );
    assert_eq!(
        union(&input("psychiatry", &["physiotherapy"]), false).unwrap(),
        vec![
            "scale_score",
            "therapy_course",
            "joint_assessment",
            "therapy_session"
        ]
    );
}
#[test]
fn selection_get_all_roles_but_preview_counts_and_save_only_admin_with_fresh_sessions() {
    let (mut db, cache) = setup();
    for role in ["admin", "doctor", "receptionist"] {
        db.execute("UPDATE staff_users SET role=?1 WHERE id='admin'", [role])
            .unwrap();
        assert_eq!(get(&db, &cache).unwrap().primary, "general");
        if role != "admin" {
            assert_eq!(
                preview(&mut db, &cache, input("dental", &[]), 1).unwrap_err(),
                "DATA_FORBIDDEN"
            );
            assert_eq!(
                save(&mut db, &cache, input("dental", &[]), 1).unwrap_err(),
                "DATA_FORBIDDEN"
            );
        }
    }
    db.execute("UPDATE staff_users SET role='admin' WHERE id='admin'", [])
        .unwrap();
    get(&db, &cache).unwrap();
    for change in [
        "UPDATE auth_sessions SET expires_at=0",
        "DELETE FROM auth_sessions",
        "UPDATE staff_users SET is_active=0 WHERE id='admin'",
        "UPDATE staff_users SET password_hash='' WHERE id='admin'",
    ] {
        db.execute_batch(change).unwrap();
        assert_eq!(get(&db, &cache).unwrap_err(), "DATA_UNAUTHENTICATED");
        assert_eq!(
            preview(&mut db, &cache, input("dental", &[]), 1).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        assert_eq!(
            save(&mut db, &cache, input("dental", &[]), 1).unwrap_err(),
            "DATA_UNAUTHENTICATED"
        );
        db.execute_batch("UPDATE staff_users SET is_active=1,password_hash='hash' WHERE id='admin'; INSERT OR REPLACE INTO auth_sessions VALUES ('local','admin',9999999999,'0');").unwrap();
    }
    assert_eq!(get(&db, &cache).unwrap().revision, 1);
}
#[test]
fn selection_validation_is_native_bounded_unique_and_has_one_primary() {
    let (mut db, cache) = setup();
    let before = selection_rows(&db);
    for value in [
        input("", &[]),
        input("oncology", &[]),
        input("general", &["general"]),
        input("general", &["internal", "internal"]),
        input(
            "general",
            &["dental", "obgyn", "nutrition", "ent", "internal", "urology"],
        ),
        input("general", &["missing"]),
    ] {
        assert_eq!(
            save(&mut db, &cache, value, 1).unwrap_err(),
            "SPECIALTY_INVALID"
        );
        assert_eq!(selection_rows(&db), before);
    }
    assert!(serde_json::from_str::<SelectionInput>(
        r#"{"primary":"general","additional":[],"values":"SECRET"}"#
    )
    .is_err());
    assert!(db
        .execute("INSERT INTO clinic_specialties VALUES ('dental',1,1)", [])
        .is_err());
    let saved = save(
        &mut db,
        &cache,
        input(
            "dental",
            &["obgyn", "nutrition", "ent", "internal", "urology"],
        ),
        1,
    )
    .unwrap();
    assert_eq!(saved.revision, 2);
    assert_eq!(saved.additional.len(), 5);
    let audit: String = db
        .query_row(
            "SELECT details_json FROM audit_log WHERE action='specialties.save'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<SelectionInput>(&audit).unwrap(),
        input(
            "dental",
            &["obgyn", "nutrition", "ent", "internal", "urology"]
        )
    );
}
#[test]
fn preview_uses_union_counts_only_hidden_forms_and_never_writes_patient_data() {
    let (mut db, cache) = setup();
    // Count metadata on real schema-13 tables, without returning clinical values.
    db.execute_batch("INSERT INTO clinical_entries(id,patient_id,template_id,template_version,values_json,author_staff_user_id,created_at,updated_at,recorded_at)
      VALUES ('e1','patient','examination',1,'{\"complaint\":\"PRIVATE_CLINICAL_VALUE\"}','admin','0','0','2026-01-01T00:00:00.000Z'),('e2','patient','examination',1,'{}','admin','0','0','2026-01-01T00:00:00.000Z'),('e3','patient','examination',1,'{}','admin','0','0','2026-01-01T00:00:00.000Z'),('e4','patient','lab_results',1,'{}','admin','0','0','2026-01-01T00:00:00.000Z');").unwrap();
    let before = rows(&db, "SELECT * FROM patients");
    let selected_before = selection_rows(&db);
    let p = preview(&mut db, &cache, input("dental", &[]), 1).unwrap();
    assert_eq!(
        p.added,
        vec!["tooth_record", "dental_plan", "dental_session"]
    );
    assert_eq!(
        p.hidden
            .iter()
            .map(|f| (&*f.form_id, f.record_count))
            .collect::<Vec<_>>(),
        vec![("examination", 3), ("lab_results", 1)]
    );
    assert_eq!(rows(&db, "SELECT * FROM patients"), before);
    assert_eq!(selection_rows(&db), selected_before);
    assert!(!serde_json::to_string(&p)
        .unwrap()
        .contains("PRIVATE_PATIENT_VALUE"));
    assert!(!serde_json::to_string(&p)
        .unwrap()
        .contains("PRIVATE_CLINICAL_VALUE"));
    let p = preview(&mut db, &cache, input("dental", &["general"]), 1).unwrap();
    assert!(p.hidden.is_empty());
    assert_eq!(get(&db, &cache).unwrap().revision, 1);
}
#[test]
fn selection_and_revision_roll_back_on_mid_insert_or_audit_failure() {
    let (mut db, cache) = setup();
    let before = selection_rows(&db);
    let patient = rows(&db, "SELECT * FROM patients");
    for (name,sql) in [("fail_insert","CREATE TRIGGER fail_insert BEFORE INSERT ON clinic_specialties WHEN NEW.specialty_id='nutrition' BEGIN SELECT RAISE(ABORT,'forced'); END"),("fail_audit","CREATE TRIGGER fail_audit BEFORE INSERT ON audit_log BEGIN SELECT RAISE(ABORT,'forced'); END")] {
        db.execute_batch(sql).unwrap();assert!(save(&mut db,&cache,input("dental",&["nutrition"]),1).is_err());
        assert_eq!(selection_rows(&db),before);assert_eq!(get(&db,&cache).unwrap().revision,1);assert_eq!(rows(&db,"SELECT * FROM patients"),patient);
        db.execute_batch(&format!("DROP TRIGGER {name}")).unwrap();
    }
}

struct Workspace(std::path::PathBuf);
impl Workspace {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "eyadabox-specialties-{}-{}",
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
        let path = self.0.canonicalize().unwrap();
        let temp = std::env::temp_dir().canonicalize().unwrap();
        assert!(path.starts_with(temp));
        assert!(path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("eyadabox-specialties-"));
        std::fs::remove_dir_all(path).unwrap();
    }
}
fn old_database(db: &Connection, version: usize) {
    crate::database::configure(db).unwrap();
    db.execute_batch(crate::database::HISTORY).unwrap();
    for (i, (description, sql)) in crate::database::MIGRATIONS.iter().take(version).enumerate() {
        db.execute_batch(sql).unwrap();
        db.execute("INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES (?1,?2,1,?3,0)",params![i as i64+1,description,Sha384::digest(sql.replace("\r\n","\n").as_bytes()).to_vec()]).unwrap();
    }
    db.execute_batch("INSERT INTO clinic_settings(id,clinic_name,created_at,updated_at) VALUES ('default','Old clinic','original','original')").unwrap();
    seed(db);
    if version >= 8 {
        db.execute_batch("INSERT INTO patient_measurements(id,patient_id,measured_at,weight_kg,author_staff_user_id,revision,created_at,updated_at) VALUES ('m','patient','2026-01-01T00:00:00.001Z',80,'admin',7,'old','unchanged')").unwrap();
    }
}
#[test]
fn two_admins_on_separate_connections_cannot_overwrite_same_loaded_revision() {
    let workspace = Workspace::new();
    let path = workspace.0.join("clinic.db");
    let mut first = crate::database::initialize_path(&path).unwrap();
    seed(&first);
    let mut second = crate::database::open_existing(&path).unwrap();
    let a = Mutex::new(None);
    let b = Mutex::new(None);
    let loaded = get(&second, &b).unwrap();
    preview(&mut second, &b, input("dental", &[]), loaded.revision).unwrap();
    save(&mut first, &a, input("nutrition", &[]), 1).unwrap();
    first
        .execute("UPDATE auth_sessions SET staff_user_id='second'", [])
        .unwrap();
    assert_eq!(
        save(&mut second, &b, input("dental", &[]), loaded.revision).unwrap_err(),
        "SPECIALTY_STALE"
    );
    assert_eq!(
        preview(&mut second, &b, input("dental", &[]), loaded.revision).unwrap_err(),
        "SPECIALTY_STALE"
    );
    assert_eq!(get(&second, &b).unwrap().primary, "nutrition");
}
#[test]
fn schemas_four_through_ten_upgrade_restore_as_general_with_every_old_column_unchanged() {
    let workspace = Workspace::new();
    for version in 4..=10 {
        let source = workspace.0.join(format!("old-{version}.db"));
        let mut db = Connection::open(&source).unwrap();
        old_database(&db, version);
        assert!(crate::validate_restore_candidate(&source, None).is_ok());
        let tables:Vec<String>=db.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name<>'_sqlx_migrations'").unwrap().query_map([],|r|r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        let snapshots: Vec<_> = tables
            .iter()
            .map(|table| {
                let columns: Vec<String> = db
                    .prepare(&format!("PRAGMA table_info({table})"))
                    .unwrap()
                    .query_map([], |r| r.get(1))
                    .unwrap()
                    .collect::<rusqlite::Result<_>>()
                    .unwrap();
                let query = format!("SELECT {} FROM {table} ORDER BY rowid", columns.join(","));
                let data = rows(&db, &query);
                (query, data)
            })
            .collect();
        let restore = workspace.0.join(format!("restore-{version}.db"));
        crate::snapshot_sqlite_database(&source, &restore).unwrap();
        crate::database::initialize(&mut db).unwrap();
        let mut restored = crate::database::initialize_path(&restore).unwrap();
        for current in [&mut db, &mut restored] {
            for (query, before) in &snapshots {
                assert_eq!(rows(current, query), *before, "schema {version}: {query}");
            }
            assert_eq!(get(current, &Mutex::new(None)).unwrap().primary, "general");
            assert_eq!(get(current, &Mutex::new(None)).unwrap().revision, 1);
        }
        assert!(crate::validate_restore_candidate(&restore, None).is_ok());
    }
}
#[test]
fn current_backup_restores_own_selection_and_requires_only_versioned_table_and_column() {
    let workspace = Workspace::new();
    let source = workspace.0.join("source.db");
    let backup = workspace.0.join("backup.db");
    let mut db = crate::database::initialize_path(&source).unwrap();
    seed(&db);
    let cache = Mutex::new(None);
    save(&mut db, &cache, input("dental", &["nutrition"]), 1).unwrap();
    crate::snapshot_sqlite_database(&source, &backup).unwrap();
    save(&mut db, &cache, input("general", &[]), 2).unwrap();
    assert!(crate::validate_restore_candidate(&backup, None).is_ok());
    let restored = crate::database::open_existing(&backup).unwrap();
    let s = get(&restored, &cache).unwrap();
    assert_eq!(s.primary, "dental");
    assert_eq!(s.additional, vec!["nutrition"]);
    assert_eq!(s.revision, 2);
    restored
        .execute("DROP TABLE clinic_specialties", [])
        .unwrap();
    assert_eq!(
        crate::validate_restore_candidate(&backup, None).unwrap_err(),
        "RESTORE_INCOMPATIBLE_SCHEMA"
    );
    restored
        .execute_batch(
            crate::database::MIGRATIONS[10]
                .1
                .split("ALTER TABLE")
                .next()
                .unwrap(),
        )
        .unwrap();
    restored
        .execute(
            "ALTER TABLE clinic_specialties RENAME COLUMN position TO missing_position",
            [],
        )
        .unwrap();
    assert_eq!(
        crate::validate_restore_candidate(&backup, None).unwrap_err(),
        "RESTORE_INCOMPATIBLE_SCHEMA"
    );
    restored
        .execute(
            "ALTER TABLE clinic_specialties RENAME COLUMN missing_position TO position",
            [],
        )
        .unwrap();
    restored
        .execute(
            "ALTER TABLE clinic_settings DROP COLUMN specialties_revision",
            [],
        )
        .unwrap();
    assert_eq!(
        crate::validate_restore_candidate(&backup, None).unwrap_err(),
        "RESTORE_INCOMPATIBLE_SCHEMA"
    );
}
#[test]
fn migration_eleven_rolls_back_table_column_seed_and_history_then_retries() {
    let mut db = Connection::open_in_memory().unwrap();
    old_database(&db, 10);
    {
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        tx.execute_batch(crate::database::MIGRATIONS[10].1).unwrap();
        assert!(tx
            .execute_batch("INSERT INTO missing_table VALUES (1)")
            .is_err());
    }
    assert!(!crate::sqlite_table_exists(&db, "clinic_specialties").unwrap());
    assert!(!crate::sqlite_column_exists(&db, "clinic_settings", "specialties_revision").unwrap());
    assert_eq!(crate::database::check_history(&db).unwrap(), 10);
    crate::database::initialize(&mut db).unwrap();
    assert_eq!(get(&db, &Mutex::new(None)).unwrap().primary, "general");
}
#[test]
fn bootstrap_requires_choice_and_atomically_saves_user_choice_audit_and_session() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::initialize(&mut db).unwrap();
    for id in ["", "unknown"] {
        assert_eq!(
            crate::bootstrap_first_admin_core(&mut db, "Doctor", "doctor", "password123", id)
                .err()
                .unwrap(),
            "SPECIALTY_INVALID"
        );
    }
    db.execute_batch("CREATE TRIGGER fail_audit BEFORE INSERT ON audit_log BEGIN SELECT RAISE(ABORT,'forced'); END").unwrap();
    assert!(
        crate::bootstrap_first_admin_core(&mut db, "Doctor", "doctor", "password123", "obgyn")
            .is_err()
    );
    assert!(rows(&db, "SELECT * FROM staff_users").is_empty());
    assert!(rows(&db, "SELECT * FROM auth_sessions").is_empty());
    assert_eq!(selected(&db).unwrap().primary, "general");
    db.execute_batch("DROP TRIGGER fail_audit; CREATE TRIGGER fail_session BEFORE INSERT ON auth_sessions BEGIN SELECT RAISE(ABORT,'forced'); END").unwrap();
    assert!(
        crate::bootstrap_first_admin_core(&mut db, "Doctor", "doctor", "password123", "obgyn")
            .is_err()
    );
    assert!(rows(&db, "SELECT * FROM staff_users").is_empty());
    assert!(rows(&db, "SELECT * FROM audit_log").is_empty());
    assert_eq!(selected(&db).unwrap().primary, "general");
    db.execute_batch("DROP TRIGGER fail_session").unwrap();
    let user =
        crate::bootstrap_first_admin_core(&mut db, "Doctor", "doctor", "password123", "obgyn")
            .unwrap();
    assert_eq!(get(&db, &Mutex::new(None)).unwrap().primary, "obgyn");
    assert_eq!(crate::saved_session(&db).unwrap().unwrap().id, user.id);
    assert_eq!(
        crate::bootstrap_first_admin_core(&mut db, "Second", "second", "password123", "dental")
            .err()
            .unwrap(),
        "AUTH_SETUP_COMPLETE"
    );
}

#[test]
fn selection_changes_preserve_clinical_rows_and_cleanup_keeps_the_saved_selection() {
    let (mut db, cache) = setup();
    db.execute_batch("INSERT INTO patient_measurements(id,patient_id,measured_at,weight_kg,author_staff_user_id,revision,created_at,updated_at) VALUES ('m','patient','2026-01-01T00:00:00.001Z',80,'admin',7,'old','unchanged');
      INSERT INTO patient_medical_profiles(patient_id,allergy_state,allergies_json,chronic_conditions,current_medications,revision,updated_by,updated_at) VALUES ('patient','recorded','[\"PRIVATE_ALLERGY\"]','PRIVATE_CONDITION','PRIVATE_MEDICATION',5,'admin','unchanged');").unwrap();
    let queries = [
        "SELECT * FROM patient_measurements",
        "SELECT * FROM patient_medical_profiles",
        "SELECT * FROM patients",
        "SELECT * FROM practitioners",
    ];
    let before: Vec<_> = queries.iter().map(|query| rows(&db, query)).collect();
    save(&mut db, &cache, input("dental", &[]), 1).unwrap();
    save(&mut db, &cache, input("general", &[]), 2).unwrap();
    for (query, expected) in queries.iter().zip(before) {
        assert_eq!(rows(&db, query), expected);
    }
    for action in ["appointments", "patients", "practitioners", "operational"] {
        let (mut db, cache) = setup();
        save(&mut db, &cache, input("dental", &["nutrition"]), 1).unwrap();
        let before = selection_rows(&db);
        crate::delete_clinic_data_core(&mut db, &cache, action).unwrap();
        assert_eq!(selection_rows(&db), before);
        assert_eq!(get(&db, &cache).unwrap().revision, 2);
    }
}
