use super::*;
use sha2::{Digest, Sha384};
struct Workspace(std::path::PathBuf);
impl Workspace {
    fn new() -> Self {
        let name = format!(
            "clinic-attachments-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let path = std::env::temp_dir().join(name);
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn path(&self, name: &str) -> std::path::PathBuf {
        self.0.join(name)
    }
    fn file(&self, name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let path = self.path(name);
        fs::write(&path, bytes).unwrap();
        path
    }
}
impl Drop for Workspace {
    fn drop(&mut self) {
        let path = self.0.canonicalize().unwrap();
        assert_eq!(
            path.parent().unwrap(),
            std::env::temp_dir().canonicalize().unwrap()
        );
        assert!(path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("clinic-attachments-test-"));
        fs::remove_dir_all(&path).unwrap();
    }
}
fn png() -> Vec<u8> {
    let hex="89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000b49444154789c636000020000050001a5f645400000000049454e44ae426082";
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}
fn formats() -> Vec<(&'static str, Vec<u8>, file::Kind)> {
    vec![
        (
            "jpg",
            vec![255, 216, 255, 224, 0, 2, 255, 217],
            file::Kind::Jpeg,
        ),
        ("png", png(), file::Kind::Png),
        (
            "webp",
            b"RIFF\x10\0\0\0WEBPVP8L\x04\0\0\0\x2f\0\0\0".to_vec(),
            file::Kind::Webp,
        ),
        (
            "pdf",
            b"%PDF-1.7\n1 0 obj <<>> endobj\n%%EOF\n".to_vec(),
            file::Kind::Pdf,
        ),
    ]
}
fn seed(db: &Connection) {
    db.execute_batch("INSERT INTO staff_users(id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES ('admin','admin','hash','Admin','admin',1,'0','0'),('other','other','hash','Other','doctor',1,'0','0');INSERT INTO auth_sessions VALUES ('local','admin',9999999999,'0');INSERT INTO patients(id,full_name,created_at,updated_at) VALUES ('patient','Patient','0','0'),('other','Other','0','0');INSERT INTO practitioners(id,display_name,created_at,updated_at) VALUES ('p','Practitioner','0','0');INSERT INTO working_hours(id,practitioner_id,weekday,starts_at,ends_at,created_at,updated_at) VALUES ('hours','p',0,'00:00','23:59','0','0');INSERT INTO appointments(id,patient_id,practitioner_id,starts_at,ends_at,status,created_at,updated_at) VALUES ('visit','patient','p','2026-07-10T10:00:00.000Z','2026-07-10T10:30:00.000Z','arrived','0','0'),('other-visit','other','p','2026-07-10T11:00:00.000Z','2026-07-10T11:30:00.000Z','scheduled','0','0');INSERT INTO appointment_queue(appointment_id,arrived_at,position) VALUES ('visit','2026-07-10T10:00:00.000Z',1);INSERT INTO practitioner_time_off(id,practitioner_id,first_date,last_date,created_at,updated_at) VALUES ('off','p','2026-08-01','2026-08-01','0','0');INSERT INTO patient_medical_profiles(patient_id,allergy_state,allergies_json,updated_at) VALUES ('patient','not_recorded','[]','0');INSERT INTO patient_measurements(id,patient_id,measured_at,weight_kg,created_at,updated_at) VALUES ('measurement','patient','2026-07-10T10:00:00.000Z',70,'0','0');INSERT INTO appointment_series(id,patient_id,practitioner_id,created_at) VALUES ('series','patient','p','0');UPDATE appointments SET series_id='series' WHERE id='visit';").unwrap();
}
fn setup() -> (Connection, Cache) {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::initialize(&mut db).unwrap();
    seed(&db);
    (db, Mutex::new(None))
}
fn input() -> Input {
    Input {
        patient_id: "patient".into(),
        appointment_id: Some("visit".into()),
        category: "lab".into(),
        title: Some("ATTACHMENT_TITLE_SECRET".into()),
        file_date: "2026-07-10".into(),
    }
}
fn upload(db: &mut Connection, cache: &Cache, w: &Workspace) -> Metadata {
    let expected = proof(db, cache, false).unwrap();
    upload_path(
        db,
        cache,
        &expected,
        input(),
        &w.file("original-secret-name.png", &png()),
    )
    .unwrap()
}
fn count(db: &Connection, table: &str) -> i64 {
    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
#[test]
fn content_signatures_extensions_and_data_urls_are_native_and_bounded() {
    let w = Workspace::new();
    for (ext, bytes, kind) in formats() {
        let p = w.file(&format!("valid.{ext}"), &bytes);
        let loaded = file::read(&p).unwrap();
        assert_eq!(loaded.kind, kind);
        assert_eq!(loaded.bytes, bytes);
        assert_eq!(
            file::read(&w.file(&format!("upper.{}", ext.to_uppercase()), &bytes))
                .unwrap()
                .kind,
            kind
        );
        assert_eq!(
            file::read(&w.file("wrong.html", &bytes)).err().unwrap(),
            "ATTACHMENT_EXTENSION"
        );
    }
    assert!(file::read(&w.file("valid.jpeg", &formats()[0].1)).is_ok());
    assert_eq!(
        file::read(&w.file("disguised.pdf", &png())).err().unwrap(),
        "ATTACHMENT_EXTENSION"
    );
    assert_eq!(
        file::data_url(file::Kind::Png, b"Man"),
        "data:image/png;base64,TWFu"
    );
    assert_eq!(
        file::data_url(file::Kind::Png, b"M"),
        "data:image/png;base64,TQ=="
    );
    assert_eq!(
        file::data_url(file::Kind::Png, b"Ma"),
        "data:image/png;base64,TWE="
    );
}
#[test]
fn phone_files_with_trailing_metadata_are_accepted_but_truncated_images_are_not() {
    let w = Workspace::new();
    for (ext, mut bytes, kind) in formats() {
        bytes.extend_from_slice(b"\0\0SEFHphone metadataSEFT");
        let loaded = file::read(&w.file(&format!("phone.{ext}"), &bytes)).unwrap();
        assert_eq!(loaded.kind, kind);
        assert_eq!(loaded.bytes, bytes);
    }
    for (name, bytes) in [
        ("cut.jpg", vec![255, 216, 255, 224, 0, 2, 1, 1]),
        ("cut.png", png()[..50].to_vec()),
        ("cut.webp", formats()[2].1[..20].to_vec()),
    ] {
        assert_eq!(
            file::read(&w.file(name, &bytes)).err().unwrap(),
            "ATTACHMENT_TYPE"
        );
    }
}
#[test]
fn empty_disguised_truncated_and_oversized_files_are_refused_before_full_reads() {
    let w = Workspace::new();
    for bytes in [
        b"<html>not a PDF</html>".to_vec(),
        b"MZ executable".to_vec(),
        b"<svg/>".to_vec(),
        png()[..30].to_vec(),
    ] {
        assert_eq!(
            file::read(&w.file("disguised.pdf", &bytes)).err().unwrap(),
            "ATTACHMENT_TYPE"
        );
    }
    assert_eq!(
        file::read(&w.file("empty.png", b"")).err().unwrap(),
        "ATTACHMENT_EMPTY"
    );
    let p = w.file("large.png", b"not an image");
    fs::OpenOptions::new()
        .write(true)
        .open(&p)
        .unwrap()
        .set_len(file::MAX_BYTES + 1)
        .unwrap();
    assert_eq!(file::read(&p).err().unwrap(), "ATTACHMENT_TOO_LARGE");
    let mut bytes = b"%PDF-1.7\n".to_vec();
    bytes.resize(file::MAX_BYTES as usize - 6, b' ');
    bytes.extend_from_slice(b"%%EOF\n");
    assert_eq!(
        file::read(&w.file("boundary.pdf", &bytes))
            .unwrap()
            .bytes
            .len() as u64,
        file::MAX_BYTES
    );
}
#[test]
fn every_role_can_upload_list_but_only_clinicians_receive_bytes_or_delete_and_only_admin_totals() {
    let w = Workspace::new();
    let (mut db, cache) = setup();
    for role in ["admin", "doctor", "receptionist"] {
        db.execute("UPDATE staff_users SET role=?1 WHERE id='admin'", [role])
            .unwrap();
        let row = upload(&mut db, &cache, &w);
        let rows = list(&db, &cache, "patient".into()).unwrap();
        assert!(rows.iter().any(|v| v.id == row.id));
        let p = proof(&db, &cache, false).unwrap();
        if role == "receptionist" {
            assert!(rows
                .iter()
                .all(|r| r.mime_type.is_none() && r.size_bytes.is_none()));
            assert_eq!(
                image(&db, &cache, row.id.clone()).unwrap_err(),
                "DATA_FORBIDDEN"
            );
            assert_eq!(
                save_copy_path(
                    &db,
                    &cache,
                    &p,
                    &row.id,
                    &w.path("managed"),
                    &w.path("refused.png")
                )
                .unwrap_err(),
                "DATA_FORBIDDEN"
            );
            assert_eq!(
                delete(&mut db, &cache, row.id, 1, "DELETE".into()).unwrap_err(),
                "DATA_FORBIDDEN"
            );
            assert!(!w.path("refused.png").exists());
        } else {
            assert!(image(&db, &cache, row.id.clone())
                .unwrap()
                .starts_with("data:image/png;base64,"));
            save_copy_path(
                &db,
                &cache,
                &p,
                &row.id,
                &w.path("managed"),
                &w.path("copy.png"),
            )
            .unwrap();
            assert_eq!(fs::read(w.path("copy.png")).unwrap(), png());
            delete(&mut db, &cache, row.id, 1, "DELETE".into()).unwrap();
        }
        if role == "admin" {
            assert_eq!(total(&db, &cache).unwrap(), 0);
        } else {
            assert_eq!(total(&db, &cache).unwrap_err(), "DATA_FORBIDDEN");
        }
    }
}
#[test]
fn all_commands_refuse_signed_out_expired_deactivated_or_replaced_dialog_sessions() {
    let w = Workspace::new();
    let (mut db, cache) = setup();
    let row = upload(&mut db, &cache, &w);
    for mutation in [
        "DELETE FROM auth_sessions",
        "UPDATE auth_sessions SET expires_at=1",
        "UPDATE staff_users SET is_active=0 WHERE id='admin'",
        "UPDATE auth_sessions SET staff_user_id='other'",
        "UPDATE auth_sessions SET created_at='new-login'",
    ] {
        db.execute_batch("UPDATE staff_users SET is_active=1 WHERE id='admin';INSERT OR REPLACE INTO auth_sessions VALUES ('local','admin',9999999999,'0');").unwrap();
        let p = proof(&db, &cache, true).unwrap();
        db.execute_batch(mutation).unwrap();
        assert!(upload_path(&mut db, &cache, &p, input(), &w.path("missing.png")).is_err());
        assert!(save_copy_path(
            &db,
            &cache,
            &p,
            &row.id,
            &w.path("managed"),
            &w.path("copy.png")
        )
        .is_err());
        assert!(!w.path("copy.png").exists());
        if mutation.contains("DELETE")
            || mutation.contains("expires_at")
            || mutation.contains("is_active")
        {
            assert_eq!(
                list(&db, &cache, "patient".into()).unwrap_err(),
                "DATA_UNAUTHENTICATED"
            );
            assert_eq!(
                image(&db, &cache, row.id.clone()).unwrap_err(),
                "DATA_UNAUTHENTICATED"
            );
            assert_eq!(total(&db, &cache).unwrap_err(), "DATA_UNAUTHENTICATED");
            assert_eq!(
                delete(&mut db, &cache, row.id.clone(), 1, "DELETE".into()).unwrap_err(),
                "DATA_UNAUTHENTICATED"
            );
        }
    }
    db.execute_batch("UPDATE staff_users SET is_active=1,role='admin' WHERE id='admin';INSERT OR REPLACE INTO auth_sessions VALUES ('local','admin',9999999999,'0');").unwrap();
    let p = proof(&db, &cache, true).unwrap();
    db.execute(
        "UPDATE staff_users SET role='receptionist' WHERE id='admin'",
        [],
    )
    .unwrap();
    assert_eq!(
        save_copy_path(
            &db,
            &cache,
            &p,
            &row.id,
            &w.path("managed"),
            &w.path("copy.png")
        )
        .unwrap_err(),
        "DATA_FORBIDDEN"
    );
}
#[test]
fn invalid_metadata_and_cross_patient_appointment_links_never_write() {
    let w = Workspace::new();
    let (mut db, cache) = setup();
    let p = proof(&db, &cache, false).unwrap();
    let path = w.file("valid.png", &png());
    let mut cases = vec![];
    let mut v = input();
    v.category = "bad".into();
    cases.push(v);
    let mut v = input();
    v.file_date = "2026-02-30".into();
    cases.push(v);
    let mut v = input();
    v.title = Some("x".repeat(201));
    cases.push(v);
    let mut v = input();
    v.title = Some("bad\0value".into());
    cases.push(v);
    let mut v = input();
    v.patient_id = "missing".into();
    cases.push(v);
    let mut v = input();
    v.appointment_id = Some("other-visit".into());
    cases.push(v);
    for v in cases {
        assert!(upload_path(&mut db, &cache, &p, v, &path).is_err());
    }
    assert_eq!(count(&db, "patient_attachments"), 0);
    assert_eq!(count(&db, "patient_attachment_bytes"), 0);
    let mut v = input();
    v.appointment_id = None;
    v.title = Some("   ".into());
    assert!(upload_path(&mut db, &cache, &p, v, &path)
        .unwrap()
        .title
        .is_none());
}
#[test]
fn blob_insert_audit_and_delete_failures_roll_back_and_audits_contain_no_titles_names_or_bytes() {
    let w = Workspace::new();
    let (mut db, cache) = setup();
    let p = proof(&db, &cache, false).unwrap();
    let path = w.file("original-secret-name.png", &png());
    for trigger in ["CREATE TRIGGER fail BEFORE INSERT ON patient_attachment_bytes BEGIN SELECT RAISE(ABORT,'test');END;","CREATE TRIGGER fail BEFORE INSERT ON audit_log BEGIN SELECT RAISE(ABORT,'test');END;"]{db.execute_batch(trigger).unwrap();assert!(upload_path(&mut db,&cache,&p,input(),&path).is_err());assert_eq!(count(&db,"patient_attachments"),0);assert_eq!(count(&db,"patient_attachment_bytes"),0);assert_eq!(count(&db,"audit_log"),0);db.execute_batch("DROP TRIGGER fail").unwrap();}
    let row = upload(&mut db, &cache, &w);
    db.execute_batch(
        "CREATE TRIGGER fail BEFORE INSERT ON audit_log BEGIN SELECT RAISE(ABORT,'test');END;",
    )
    .unwrap();
    assert!(delete(&mut db, &cache, row.id.clone(), 1, "DELETE".into()).is_err());
    assert_eq!(count(&db, "patient_attachment_bytes"), 1);
    db.execute_batch("DROP TRIGGER fail").unwrap();
    assert_eq!(
        delete(&mut db, &cache, row.id.clone(), 2, "DELETE".into()).unwrap_err(),
        "ATTACHMENT_STALE"
    );
    assert_eq!(
        delete(&mut db, &cache, row.id.clone(), 1, "no".into()).unwrap_err(),
        "ATTACHMENT_CONFIRMATION"
    );
    delete(&mut db, &cache, row.id, 1, "DELETE".into()).unwrap();
    assert_eq!(count(&db, "patient_attachment_bytes"), 0);
    let audit: String = db
        .query_row(
            "SELECT group_concat(action||entity_id||COALESCE(details_json,''),'|') FROM audit_log",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(
        !audit.contains("SECRET")
            && !audit.contains("original-secret-name")
            && !audit.contains("data:image")
    );
}
#[test]
fn lists_and_totals_never_read_blobs_and_attachment_data_never_enters_csv_or_search() {
    let w = Workspace::new();
    let (mut db, cache) = setup();
    let row = upload(&mut db, &cache, &w);
    for kind in ["patients", "appointments"] {
        let csv = crate::clinic_csv(&db, &cache, kind).unwrap();
        assert!(!csv.contains("ATTACHMENT_TITLE_SECRET") && !csv.contains(&row.id));
    }
    assert!(super::super::patients::search(
        &db,
        &cache,
        "ATTACHMENT_TITLE_SECRET".into(),
        "name".into()
    )
    .unwrap()
    .is_empty());
    let results =
        super::super::appointments::search(&db, &cache, "ATTACHMENT_TITLE_SECRET".into()).unwrap();
    assert!(results.is_empty());
    db.execute_batch("DROP TABLE patient_attachment_bytes")
        .unwrap();
    assert_eq!(list(&db, &cache, "patient".into()).unwrap().len(), 1);
    assert_eq!(total(&db, &cache).unwrap(), png().len() as i64);
    db.execute(
        "UPDATE staff_users SET role='receptionist' WHERE id='admin'",
        [],
    )
    .unwrap();
    let encoded = serde_json::to_string(&list(&db, &cache, "patient".into()).unwrap()).unwrap();
    assert!(
        !encoded.contains("data:image")
            && !encoded.contains("base64")
            && !encoded.contains("original-secret-name")
            && !encoded.contains("image/png")
    );
}
#[test]
fn backup_and_restore_return_identical_bytes_for_all_formats_and_require_versioned_tables() {
    let w = Workspace::new();
    let live = w.path("live.db");
    let mut db = crate::database::initialize_path(&live).unwrap();
    seed(&db);
    let cache = Mutex::new(None);
    let p = proof(&db, &cache, false).unwrap();
    let mut expected = vec![];
    for (ext, bytes, _) in formats() {
        let row = upload_path(
            &mut db,
            &cache,
            &p,
            input(),
            &w.file(&format!("input.{ext}"), &bytes),
        )
        .unwrap();
        expected.push((row.id, bytes));
    }
    drop(db);
    let backup = w.path("backup.db");
    crate::snapshot_sqlite_database(&live, &backup).unwrap();
    crate::validate_restore_candidate(&backup, None).unwrap();
    let restored = w.path("restored.db");
    crate::snapshot_sqlite_database(&backup, &restored).unwrap();
    let copy = crate::database::initialize_path(&restored).unwrap();
    for (id, bytes) in expected {
        assert_eq!(content(&copy, &id).unwrap().1, bytes);
    }
    drop(copy);
    for table in ["patient_attachments", "patient_attachment_bytes"] {
        let candidate = w.path(&format!("missing-{table}.db"));
        crate::snapshot_sqlite_database(&backup, &candidate).unwrap();
        Connection::open(&candidate)
            .unwrap()
            .execute_batch(&format!("DROP TABLE {table}"))
            .unwrap();
        assert_eq!(
            crate::validate_restore_candidate(&candidate, None).unwrap_err(),
            "RESTORE_INCOMPATIBLE_SCHEMA"
        );
    }
}
#[test]
fn every_cleanup_with_all_new_tables_filled_has_no_orphans_and_midway_failure_is_atomic() {
    let w = Workspace::new();
    for action in ["appointments", "patients", "practitioners", "operational"] {
        let (mut db, cache) = setup();
        upload(&mut db, &cache, &w);
        crate::delete_clinic_data_core(&mut db, &cache, action).unwrap();
        let retained = matches!(action, "appointments" | "practitioners");
        for table in ["patient_attachments", "patient_attachment_bytes"] {
            assert_eq!(count(&db, table), if retained { 1 } else { 0 });
        }
        if retained {
            assert!(list(&db, &cache, "patient".into()).unwrap()[0]
                .appointment_id
                .is_none());
        }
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
    upload(&mut db, &cache, &w);
    db.execute_batch("CREATE TRIGGER fail BEFORE DELETE ON patient_attachment_bytes BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    assert!(crate::delete_clinic_data_core(&mut db, &cache, "patients").is_err());
    assert_eq!(count(&db, "appointments"), 2);
    assert_eq!(count(&db, "patient_attachment_bytes"), 1);
    assert!(list(&db, &cache, "patient".into()).unwrap()[0]
        .appointment_id
        .is_some());
}
#[test]
fn migration_ten_is_atomic_retryable_and_preserves_existing_linked_appointments() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::configure(&db).unwrap();
    db.execute_batch(crate::database::HISTORY).unwrap();
    for (index, (name, sql)) in crate::database::MIGRATIONS.iter().take(9).enumerate() {
        db.execute_batch(sql).unwrap();
        db.execute("INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES (?1,?2,1,?3,0)",params![index+1,name,Sha384::digest(sql.as_bytes()).to_vec()]).unwrap();
    }
    seed(&db);
    db.execute_batch("CREATE TRIGGER fail BEFORE INSERT ON _sqlx_migrations WHEN NEW.version=10 BEGIN SELECT RAISE(ABORT,'test'); END;").unwrap();
    assert_eq!(
        crate::database::initialize(&mut db).unwrap_err(),
        "DATABASE_MIGRATION_FAILED"
    );
    for table in ["patient_attachments", "patient_attachment_bytes"] {
        assert!(!crate::sqlite_table_exists(&db, table).unwrap());
    }
    assert_eq!(crate::database::check_history(&db).unwrap(), 9);
    db.execute_batch("DROP TRIGGER fail").unwrap();
    crate::database::initialize(&mut db).unwrap();
    assert_eq!(count(&db, "appointments"), 2);
    assert_eq!(
        db.query_row(
            "SELECT series_id FROM appointments WHERE id='visit'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "series"
    );
}
#[test]
fn save_copy_refuses_managed_destinations_mismatches_and_pdfs_never_have_an_image_response() {
    let w = Workspace::new();
    let (mut db, cache) = setup();
    let row = upload(&mut db, &cache, &w);
    let p = proof(&db, &cache, true).unwrap();
    let root = w.path("managed");
    fs::create_dir(&root).unwrap();
    let protected = root.join("existing.png");
    fs::write(&protected, b"untouched").unwrap();
    assert_eq!(
        save_copy_path(&db, &cache, &p, &row.id, &root, &protected).unwrap_err(),
        "ATTACHMENT_DESTINATION_PROTECTED"
    );
    assert_eq!(fs::read(&protected).unwrap(), b"untouched");
    assert_eq!(
        save_copy_path(&db, &cache, &p, &row.id, &root, &w.path("wrong.pdf")).unwrap_err(),
        "ATTACHMENT_EXTENSION"
    );
    assert!(!w.path("wrong.pdf").exists());
    let pdf = upload_path(
        &mut db,
        &cache,
        &p,
        input(),
        &w.file("document.pdf", &formats()[3].1),
    )
    .unwrap();
    assert_eq!(
        image(&db, &cache, pdf.id.clone()).unwrap_err(),
        "ATTACHMENT_PDF_SAVE_ONLY"
    );
    save_copy_path(&db, &cache, &p, &pdf.id, &root, &w.path("saved.pdf")).unwrap();
    assert_eq!(fs::read(w.path("saved.pdf")).unwrap(), formats()[3].1);
}
#[test]
#[ignore = "500 MB temporary attachment benchmark; run explicitly with --ignored --nocapture"]
fn measure_500_mb_attachment_backup_and_metadata_list() {
    let w = Workspace::new();
    let live = w.path("live.db");
    let mut db = crate::database::initialize_path(&live).unwrap();
    seed(&db);
    let mut bytes = b"%PDF-1.7\n".to_vec();
    bytes.resize(1_000_000 - 6, b' ');
    bytes.extend_from_slice(b"%%EOF\n");
    let tx = db.transaction().unwrap();
    for i in 0..500 {
        let id = format!("synthetic-{i}");
        tx.execute("INSERT INTO patient_attachments(id,patient_id,category,file_date,mime_type,size_bytes,created_at) VALUES (?1,'patient','other','2026-07-10','application/pdf',?2,'0')",params![id,bytes.len()as i64]).unwrap();
        tx.execute(
            "INSERT INTO patient_attachment_bytes VALUES (?1,?2)",
            params![id, bytes],
        )
        .unwrap();
    }
    tx.commit().unwrap();
    assert_eq!(total(&db, &Mutex::new(None)).unwrap(), 500 * 1_000_000);
    drop(db);
    let started = std::time::Instant::now();
    crate::snapshot_sqlite_database(&live, &w.path("snapshot.db")).unwrap();
    let backup_ms = started.elapsed().as_secs_f64() * 1000.;
    let db = crate::database::open_existing(&live).unwrap();
    let cache = Mutex::new(None);
    let mut timings = vec![];
    for _ in 0..10 {
        let start = std::time::Instant::now();
        let rows = list(&db, &cache, "patient".into()).unwrap();
        assert_eq!(rows.len(), 500);
        timings.push(start.elapsed().as_secs_f64() * 1000.);
    }
    let encoded = serde_json::to_vec(&list(&db, &cache, "patient".into()).unwrap()).unwrap();
    println!("ATTACHMENT_BENCH bytes={} rows=500 backup_ms={backup_ms:.3} list_ms={timings:?} metadata_json_bytes={} snapshot_bytes={}",500*1_000_000,encoded.len(),fs::metadata(w.path("snapshot.db")).unwrap().len());
    drop(db);
}
