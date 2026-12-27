//! Native initialization, compatible with the migration history shipped in v0.1.5.
use rusqlite::{params, Connection, OpenFlags};
use sha2::{Digest, Sha384};
use std::{path::Path, sync::Mutex};
use tauri::{AppHandle, Manager};

pub struct Startup(pub Result<(), String>);
pub struct Ready(pub Mutex<bool>);

pub const MIGRATIONS: [(&str, &str); 15] = [
    (
        "create_clinic_core_schema",
        include_str!("../migrations/0001_clinic_core_schema.sql"),
    ),
    (
        "add_auth_security_fields",
        include_str!("../migrations/0002_auth_security.sql"),
    ),
    (
        "add_staff_profile_fields",
        include_str!("../migrations/0003_staff_profile.sql"),
    ),
    (
        "add_local_sessions",
        include_str!("../migrations/0004_sessions_and_settings.sql"),
    ),
    (
        "add_private_notes",
        include_str!("../migrations/0005_private_notes.sql"),
    ),
    (
        "add_practitioner_time_off",
        include_str!("../migrations/0006_practitioner_time_off.sql"),
    ),
    (
        "add_waiting_queue",
        include_str!("../migrations/0007_waiting_queue.sql"),
    ),
    (
        "add_medical_profile",
        include_str!("../migrations/0008_medical_profile.sql"),
    ),
    (
        "add_appointment_series",
        include_str!("../migrations/0009_appointment_series.sql"),
    ),
    ("add_patient_attachments", include_str!("../migrations/0010_patient_attachments.sql")),
    ("add_clinic_specialties", include_str!("../migrations/0011_clinic_specialties.sql")),
    ("extend_patient_measurements", include_str!("../migrations/0012_extended_measurements.sql")),
    ("add_clinical_records", include_str!("../migrations/0013_clinical_records.sql")),
    ("add_billing", include_str!("../migrations/0014_billing.sql")),
    ("add_visits", include_str!("../migrations/0015_visits.sql")),
];
pub const HISTORY: &str = "CREATE TABLE IF NOT EXISTS _sqlx_migrations (
    version BIGINT PRIMARY KEY,
    description TEXT NOT NULL,
    installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    success BOOLEAN NOT NULL,
    checksum BLOB NOT NULL,
    execution_time BIGINT NOT NULL
);";

/// SHA-384 of a migration as checked out with LF and with CRLF line endings, LF first.
/// Git on Windows may convert line endings, so CI installers and local builds can record
/// different checksums for the same migration. Only these two exact forms are equivalent.
fn migration_checksums(migration: &str) -> [Vec<u8>; 2] {
    let lf = migration.replace("\r\n", "\n");
    let crlf = lf.replace('\n', "\r\n");
    [
        Sha384::digest(lf.as_bytes()).to_vec(),
        Sha384::digest(crlf.as_bytes()).to_vec(),
    ]
}

/// True when two recorded checksums identify the same migration content.
pub fn same_migration(version: i64, first: &[u8], second: &[u8]) -> bool {
    if first == second {
        return true;
    }
    let Some((_, migration)) = usize::try_from(version - 1)
        .ok()
        .and_then(|index| MIGRATIONS.get(index))
    else {
        return false;
    };
    let known = migration_checksums(migration);
    known.iter().any(|c| c == first) && known.iter().any(|c| c == second)
}

pub fn configure(db: &Connection) -> Result<(), String> {
    db.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|_| "DATABASE_UNAVAILABLE")?;
    db.pragma_update(None, "foreign_keys", true)
        .map_err(|_| "DATABASE_UNAVAILABLE")?;
    Ok(())
}

pub fn refuse_marker(path: &Path) -> Result<(), String> {
    if path
        .parent()
        .ok_or("DATABASE_UNAVAILABLE")?
        .join(crate::RECOVERY_MARKER)
        .exists()
    {
        return Err("DATABASE_RECOVERY_ROLLBACK_INCOMPLETE".into());
    }
    Ok(())
}

pub fn check_history(db: &Connection) -> Result<usize, String> {
    if !crate::sqlite_table_exists(db, "_sqlx_migrations")? {
        return Ok(0);
    }
    let mut statement = db
        .prepare(
            "SELECT version, description, success, checksum FROM _sqlx_migrations ORDER BY version",
        )
        .map_err(history_error)?;
    let mut rows = statement.query([]).map_err(|_| "DATABASE_UNAVAILABLE")?;
    let mut count = 0;
    while let Some(row) = rows.next().map_err(|_| "DATABASE_UNAVAILABLE")? {
        let version: i64 = row.get(0).map_err(|_| "DATABASE_MIGRATION_INVALID")?;
        if version > MIGRATIONS.len() as i64 {
            return Err("DATABASE_SCHEMA_TOO_NEW".into());
        }
        if version != count as i64 + 1 {
            return Err("DATABASE_MIGRATION_INVALID".into());
        }
        let description: String = row.get(1).map_err(|_| "DATABASE_MIGRATION_INVALID")?;
        let success: i64 = row.get(2).map_err(|_| "DATABASE_MIGRATION_INVALID")?;
        if success != 1 {
            return Err("DATABASE_MIGRATION_FAILED".into());
        }
        let checksum: Vec<u8> = row.get(3).map_err(|_| "DATABASE_CHECKSUM_MISMATCH")?;
        let (expected_description, migration) = MIGRATIONS[count];
        if !migration_checksums(migration).contains(&checksum)
            || description != expected_description
        {
            return Err("DATABASE_CHECKSUM_MISMATCH".into());
        }
        count += 1;
    }
    Ok(count)
}

fn history_error(error: rusqlite::Error) -> String {
    // SQLITE_ERROR (1) denotes a malformed history schema, for example a missing column.
    // A lock, permission failure or I/O error is not proof that recovery is safe.
    match error {
        rusqlite::Error::SqliteFailure(error, _) if error.extended_code == 1 => {
            "DATABASE_MIGRATION_INVALID".into()
        }
        _ => "DATABASE_UNAVAILABLE".into(),
    }
}

pub fn initialize(db: &mut Connection) -> Result<(), String> {
    configure(db)?;
    let mode: String = db
        .query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))
        .map_err(|_| "DATABASE_UNAVAILABLE")?;
    if mode != "wal" && mode != "memory" {
        return Err("DATABASE_UNAVAILABLE".into());
    }
    // Lock before reading history: concurrent initializers cannot both apply a migration.
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|_| "DATABASE_UNAVAILABLE")?;
    let applied = check_history(&tx)?;
    tx.execute_batch(HISTORY)
        .map_err(|_| "DATABASE_UNAVAILABLE")?;
    tx.commit().map_err(|_| "DATABASE_UNAVAILABLE")?;
    for index in applied..MIGRATIONS.len() {
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|_| "DATABASE_UNAVAILABLE")?;
        if check_history(&tx)? > index {
            tx.commit().map_err(|_| "DATABASE_UNAVAILABLE")?;
            continue;
        }
        let (description, migration) = MIGRATIONS[index];
        let started = std::time::Instant::now();
        tx.execute_batch(migration)
            .map_err(|_| "DATABASE_MIGRATION_FAILED")?;
        tx.execute("INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES (?1, ?2, 1, ?3, ?4)", params![index as i64 + 1, description, migration_checksums(migration)[0], started.elapsed().as_nanos().min(i64::MAX as u128) as i64]).map_err(|_| "DATABASE_MIGRATION_FAILED")?;
        tx.commit().map_err(|_| "DATABASE_MIGRATION_FAILED")?;
    }
    db.execute("INSERT OR IGNORE INTO clinic_settings (id, clinic_name, default_locale, default_appointment_minutes, created_at, updated_at) VALUES ('default', '', 'en', 30, strftime('%Y-%m-%dT%H:%M:%fZ','now'), strftime('%Y-%m-%dT%H:%M:%fZ','now'))", []).map_err(|_| "DATABASE_UNAVAILABLE")?;
    Ok(())
}

pub fn initialize_path(path: &Path) -> Result<Connection, String> {
    refuse_marker(path)?;
    let mut db = Connection::open(path).map_err(|_| "DATABASE_UNAVAILABLE")?;
    initialize(&mut db)?;
    Ok(db)
}

pub fn open_existing(path: &Path) -> Result<Connection, String> {
    refuse_marker(path)?;
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|_| "DATABASE_UNAVAILABLE")?;
    configure(&db)?;
    Ok(db)
}

#[tauri::command]
pub async fn initialize_database(app: AppHandle, seed_demo: bool) -> Result<(), String> {
    // The copy made before an upgrade can take seconds with large attachments.
    tauri::async_runtime::spawn_blocking(move || initialize_database_worker(&app, seed_demo))
        .await
        .map_err(|_| "DATABASE_UNAVAILABLE".to_string())?
}
fn initialize_database_worker(app: &AppHandle, seed_demo: bool) -> Result<(), String> {
    app.state::<Startup>().0.clone()?;
    let ready = app.state::<Ready>();
    let mut initialized = ready.0.lock().map_err(|_| "DATABASE_UNAVAILABLE")?;
    if *initialized {
        return Ok(());
    }
    let path = crate::local_db_path(app)?;
    refuse_marker(&path)?;
    // Each migration is atomic, so a failed copy is reported to the administrator rather than
    // blocking the clinic behind the recovery screen.
    let copied = crate::auto_backup::before_upgrade(&path, crate::timestamp_millis());
    crate::auto_backup::record_upgrade(app, copied.is_err());
    let mut db = initialize_path(&path)?;
    seed_demo_data(&mut db, seed_demo)?;
    *initialized = true;
    Ok(())
}

pub fn seed_demo_data(db: &mut Connection, requested: bool) -> Result<(), String> {
    // The request is opt-in in Vite as well; this native gate cannot be bypassed by release IPC.
    if !cfg!(debug_assertions) || !requested {
        return Ok(());
    }
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|_| "DATABASE_UNAVAILABLE")?;
    let count: i64 = tx
        .query_row("SELECT count(*) FROM practitioners", [], |r| r.get(0))
        .map_err(|_| "DATABASE_UNAVAILABLE")?;
    if count == 0 {
        tx.execute_batch(include_str!("demo.sql"))
            .map_err(|_| "DATABASE_UNAVAILABLE")?;
    }
    tx.commit().map_err(|_| "DATABASE_UNAVAILABLE".into())
}

/// A healthy workspace always needs a saved admin session. Operational failures (locks,
/// permissions, I/O) are refused rather than being mistaken for database corruption.
pub fn authorize_reset(path: &Path, cache: &Mutex<Option<crate::SafeUser>>) -> Result<(), String> {
    refuse_marker(path)?;
    if !path.exists() {
        return Ok(());
    }
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|_| "DATABASE_RECOVERY_UNAVAILABLE")?;
    configure(&db)?;
    let integrity = db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0));
    match integrity {
        Ok(value) if value != "ok" => return Ok(()),
        Err(rusqlite::Error::SqliteFailure(error, _))
            if matches!(
                error.code,
                rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase
            ) =>
        {
            return Ok(());
        }
        Err(_) => return Err("DATABASE_RECOVERY_UNAVAILABLE".into()),
        _ => {}
    }
    match check_history(&db) {
        // A previous release is healthy data awaiting an upgrade, not a damaged workspace.
        Ok(count) if (count as i64) < crate::MIN_RESTORABLE_SCHEMA_VERSION => return Ok(()),
        Err(code)
            if matches!(
                code.as_str(),
                "DATABASE_SCHEMA_TOO_NEW"
                    | "DATABASE_MIGRATION_INVALID"
                    | "DATABASE_MIGRATION_FAILED"
                    | "DATABASE_CHECKSUM_MISMATCH"
            ) =>
        {
            return Ok(());
        }
        Err(code) => return Err(code),
        _ => {}
    }
    for table in crate::REQUIRED_TABLES {
        if !crate::sqlite_table_exists(&db, table)? {
            return Ok(());
        }
    }
    for (table, column) in crate::REQUIRED_COLUMNS {
        if !crate::sqlite_column_exists(&db, table, column)? {
            return Ok(());
        }
    }
    crate::require_admin_session(&db, cache)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct Workspace(PathBuf);
    impl Workspace {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "clinic-native-init-{}-{}",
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

    fn v015(db: &Connection, count: usize) {
        db.execute_batch(HISTORY).unwrap();
        for (index, (description, migration)) in MIGRATIONS.iter().take(count).enumerate() {
            db.execute_batch(migration).unwrap();
            db.execute("INSERT INTO _sqlx_migrations (version,description,success,checksum,execution_time) VALUES (?1,?2,1,?3,0)",params![index as i64+1,description,Sha384::digest(migration.as_bytes()).to_vec()]).unwrap();
        }
    }

    #[test]
    fn fresh_database_is_native_and_idempotent() {
        let workspace = Workspace::new();
        let mut db = initialize_path(&workspace.path()).unwrap();
        assert_eq!(check_history(&db).unwrap(), MIGRATIONS.len());
        let description: String = db
            .query_row(
                "SELECT description FROM _sqlx_migrations WHERE version=4",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(description, "add_local_sessions");
        let settings:(String,i64,i64)=db.query_row("SELECT clinic_name,default_appointment_minutes,session_expiry_days FROM clinic_settings",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap();
        assert_eq!(settings, (String::new(), 30, 30));
        initialize(&mut db).unwrap();
        assert_eq!(
            db.query_row("SELECT count(*) FROM clinic_settings", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            db.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "wal"
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM practitioners", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        drop(db);
        assert!(crate::validate_restore_candidate(&workspace.path(), None).is_ok());
    }

    #[test]
    fn existing_v015_database_and_backup_stay_compatible_without_reapplying() {
        let workspace = Workspace::new();
        let mut db = Connection::open(workspace.path()).unwrap();
        v015(&db, 4);
        db.execute("INSERT INTO clinic_settings (id,clinic_name,created_at,updated_at) VALUES ('default','Preserved Clinic','original','original')",[]).unwrap();
        db.execute("INSERT INTO patients (id,full_name,created_at,updated_at) VALUES ('old','Preserved Patient','original','original')",[]).unwrap();
        let original: Vec<(String, Vec<u8>)> = db
            .prepare("SELECT installed_on,checksum FROM _sqlx_migrations ORDER BY version")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(
            authorize_reset(&workspace.path(), &Mutex::new(None)).unwrap_err(),
            "DANGER_ZONE_FORBIDDEN"
        );
        initialize(&mut db).unwrap();
        assert_eq!(
            db.query_row("SELECT full_name FROM patients WHERE id='old'", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
            "Preserved Patient"
        );
        assert_eq!(
            db.query_row("SELECT clinic_name FROM clinic_settings", [], |r| r
                .get::<_, String>(0))
                .unwrap(),
            "Preserved Clinic"
        );
        let after: Vec<(String, Vec<u8>)> = db
            .prepare("SELECT installed_on,checksum FROM _sqlx_migrations ORDER BY version")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(original, after[..4]);
        assert_eq!(after.len(), MIGRATIONS.len());
        let reference = crate::migration_checksums(&crate::read_migration_rows(&db).unwrap());
        let backup = workspace.0.join("backup.db");
        db.execute("VACUUM INTO ?1", [backup.to_string_lossy().as_ref()])
            .unwrap();
        assert!(crate::validate_restore_candidate(&backup, Some(&reference)).is_ok());
    }

    #[test]
    fn line_ending_variants_of_a_migration_are_the_same_history() {
        for (recorded, other) in [(0, 1), (1, 0)] {
            let workspace = Workspace::new();
            let mut db = initialize_path(&workspace.path()).unwrap();
            let mut reference = std::collections::BTreeMap::new();
            for (index, (_, migration)) in MIGRATIONS.iter().enumerate() {
                let known = migration_checksums(migration);
                assert_ne!(known[0], known[1]);
                db.execute(
                    "UPDATE _sqlx_migrations SET checksum=?1 WHERE version=?2",
                    params![known[recorded], index as i64 + 1],
                )
                .unwrap();
                reference.insert(index as i64 + 1, known[other].clone());
            }
            initialize(&mut db).unwrap();
            assert_eq!(check_history(&db).unwrap(), MIGRATIONS.len());
            // A healthy database with either form must not fall into unauthenticated recovery.
            assert_eq!(
                authorize_reset(&workspace.path(), &Mutex::new(None)).unwrap_err(),
                "DANGER_ZONE_FORBIDDEN"
            );
            drop(db);
            crate::validate_restore_candidate(&workspace.path(), Some(&reference)).unwrap();
            reference.insert(2, vec![0; 48]);
            assert_eq!(
                crate::validate_restore_candidate(&workspace.path(), Some(&reference)).unwrap_err(),
                "RESTORE_CHECKSUM_MISMATCH"
            );
        }
    }

    #[test]
    fn pending_migrations_upgrade_existing_data() {
        let workspace = Workspace::new();
        let mut db = Connection::open(workspace.path()).unwrap();
        v015(&db, 1);
        db.execute("INSERT INTO patients (id,full_name,created_at,updated_at) VALUES ('old','Patient','original','original')",[]).unwrap();
        initialize(&mut db).unwrap();
        assert_eq!(check_history(&db).unwrap(), MIGRATIONS.len());
        assert_eq!(
            db.query_row("SELECT count(*) FROM patients WHERE id='old'", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
    }

    #[test]
    fn invalid_migration_history_fails_closed() {
        let future=format!("INSERT INTO _sqlx_migrations (version,description,success,checksum,execution_time) VALUES ({},'future',1,x'00',0)",crate::CURRENT_SCHEMA_VERSION+1);
        for (mutation, code) in [
            (
                "UPDATE _sqlx_migrations SET checksum=x'00' WHERE version=2",
                "DATABASE_CHECKSUM_MISMATCH",
            ),
            (
                "UPDATE _sqlx_migrations SET success=0 WHERE version=2",
                "DATABASE_MIGRATION_FAILED",
            ),
            (future.as_str(), "DATABASE_SCHEMA_TOO_NEW"),
            (
                "DELETE FROM _sqlx_migrations WHERE version=2",
                "DATABASE_MIGRATION_INVALID",
            ),
            (
                "UPDATE _sqlx_migrations SET description='other' WHERE version=2",
                "DATABASE_CHECKSUM_MISMATCH",
            ),
        ] {
            let workspace = Workspace::new();
            let mut db = initialize_path(&workspace.path()).unwrap();
            db.execute_batch(mutation).unwrap();
            assert_eq!(initialize(&mut db).unwrap_err(), code);
        }
    }

    #[test]
    fn migration_and_history_row_are_atomic() {
        let workspace = Workspace::new();
        let mut db = Connection::open(workspace.path()).unwrap();
        v015(&db, 1);
        db.execute_batch("CREATE TRIGGER reject_history BEFORE INSERT ON _sqlx_migrations BEGIN SELECT RAISE(ABORT,'test failure'); END;").unwrap();
        assert_eq!(
            initialize(&mut db).unwrap_err(),
            "DATABASE_MIGRATION_FAILED"
        );
        assert!(!crate::sqlite_column_exists(&db, "staff_users", "failed_login_count").unwrap());
        assert_eq!(check_history(&db).unwrap(), 1);
    }

    #[test]
    fn marker_never_creates_or_opens_a_database() {
        let workspace = Workspace::new();
        std::fs::write(workspace.0.join(crate::RECOVERY_MARKER), b"1").unwrap();
        assert_eq!(
            initialize_path(&workspace.path()).err().unwrap(),
            "DATABASE_RECOVERY_ROLLBACK_INCOMPLETE"
        );
        assert!(open_existing(&workspace.path()).is_err());
        assert!(authorize_reset(&workspace.path(), &Mutex::new(None)).is_err());
        assert!(!workspace.path().exists());
    }

    #[test]
    fn healthy_reset_requires_saved_admin_and_corrupt_reset_preserves_recovery_access() {
        let workspace = Workspace::new();
        let db = initialize_path(&workspace.path()).unwrap();
        let cache = Mutex::new(None);
        assert_eq!(
            authorize_reset(&workspace.path(), &cache).unwrap_err(),
            "DANGER_ZONE_FORBIDDEN"
        );
        db.execute("INSERT INTO staff_users (id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES ('admin','admin','hash','Admin','admin',1,'0','0')",[]).unwrap();
        db.execute(
            "INSERT INTO auth_sessions VALUES ('local','admin',9999999999,'0')",
            [],
        )
        .unwrap();
        authorize_reset(&workspace.path(), &cache).unwrap();
        db.execute("UPDATE auth_sessions SET expires_at=1", [])
            .unwrap();
        assert_eq!(
            authorize_reset(&workspace.path(), &cache).unwrap_err(),
            "DANGER_ZONE_FORBIDDEN"
        );
        db.execute("UPDATE auth_sessions SET expires_at=9999999999", [])
            .unwrap();
        db.execute("UPDATE staff_users SET is_active=0", [])
            .unwrap();
        assert_eq!(
            authorize_reset(&workspace.path(), &cache).unwrap_err(),
            "DANGER_ZONE_FORBIDDEN"
        );
        drop(db);
        let broken = workspace.0.join("broken.db");
        std::fs::write(&broken, b"not a database").unwrap();
        authorize_reset(&broken, &Mutex::new(None)).unwrap();
        assert_eq!(std::fs::read(&broken).unwrap(), b"not a database");
    }

    #[test]
    fn operational_failures_do_not_authorize_recovery() {
        for code in [5, 6, 8, 10, 13, 14, 21] {
            let error = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(code), None);
            assert_eq!(history_error(error), "DATABASE_UNAVAILABLE");
        }
        assert_eq!(
            history_error(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(1),
                None
            )),
            "DATABASE_MIGRATION_INVALID"
        );
        let workspace = Workspace::new();
        let mut db = initialize_path(&workspace.path()).unwrap();
        let cache = Mutex::new(None);
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Exclusive)
            .unwrap();
        // WAL permits reads during a writer. The attempted session cleanup must still fail
        // closed when another connection owns the write lock; it cannot become a reset grant.
        assert!(authorize_reset(&workspace.path(), &cache).is_err());
        drop(tx);
    }

    #[test]
    fn demo_seed_is_opt_in_idempotent_and_atomic() {
        let workspace = Workspace::new();
        let mut db = initialize_path(&workspace.path()).unwrap();
        seed_demo_data(&mut db, false).unwrap();
        assert_eq!(
            db.query_row("SELECT count(*) FROM patients", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        db.execute_batch("CREATE TRIGGER reject_demo BEFORE INSERT ON patients BEGIN SELECT RAISE(ABORT,'test failure'); END;").unwrap();
        if cfg!(debug_assertions) {
            assert!(seed_demo_data(&mut db, true).is_err());
            assert_eq!(
                db.query_row("SELECT count(*) FROM practitioners", [], |r| r
                    .get::<_, i64>(0))
                    .unwrap(),
                0
            );
        }
        db.execute_batch("DROP TRIGGER reject_demo").unwrap();
        seed_demo_data(&mut db, true).unwrap();
        seed_demo_data(&mut db, true).unwrap();
        let expected = if cfg!(debug_assertions) {
            (2, 14, 3, 2)
        } else {
            (0, 0, 0, 0)
        };
        let counts=db.query_row("SELECT (SELECT count(*) FROM practitioners),(SELECT count(*) FROM working_hours),(SELECT count(*) FROM patients),(SELECT count(*) FROM appointments)",[],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?,r.get::<_,i64>(3)?))).unwrap();
        assert_eq!(counts, expected);
        db.execute("UPDATE clinic_settings SET clinic_name='Existing'", [])
            .unwrap();
        initialize(&mut db).unwrap();
        assert_eq!(
            db.query_row("SELECT clinic_name FROM clinic_settings", [], |r| r
                .get::<_, String>(0))
                .unwrap(),
            "Existing"
        );
    }
}
