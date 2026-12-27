use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
static NEXT: AtomicU64 = AtomicU64::new(0);
const HOUR: u128 = 3_600_000;
const DAY: u128 = 24 * HOUR;
const NOW: u128 = 1_800_000_000_000;
struct Workspace(PathBuf);
impl Workspace {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "eyadabox-auto-backup-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(path.join("backups")).unwrap();
        Self(path)
    }
    fn db(&self) -> PathBuf {
        self.0.join("clinic-desk.db")
    }
    fn dir(&self) -> PathBuf {
        self.0.join("backups")
    }
    fn touch(&self, name: &str) {
        std::fs::write(self.dir().join(name), name).unwrap();
    }
    fn names(&self) -> BTreeSet<String> {
        std::fs::read_dir(self.dir())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect()
    }
}
impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn clinic(path: &Path) -> Connection {
    let db = database::initialize_path(path).unwrap();
    db.execute_batch("INSERT INTO staff_users(id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES ('admin','admin','hash','Admin','admin',1,'0','0');INSERT INTO patients(id,full_name,created_at,updated_at) VALUES ('p','KEPT','0','0');").unwrap();
    db
}
fn auto(stamp: u128) -> String {
    format!("{AUTO_PREFIX}{stamp}.db")
}
#[test]
fn only_exact_automatic_names_are_recognized() {
    assert_eq!(stamp_of("clinic-desk-auto-12.db", AUTO_PREFIX), Some(12));
    assert_eq!(stamp_of("clinic-desk-auto-12-3.db", AUTO_PREFIX), Some(12));
    for name in [
        "clinic-desk-auto-.db",
        "clinic-desk-auto-12-.db",
        "clinic-desk-auto-12x.db",
        "clinic-desk-auto-12.db-wal",
        "clinic-desk-auto-1-2-3.db",
        "clinic-desk-backup-12.db",
        "clinic-desk-12.db",
    ] {
        assert_eq!(stamp_of(name, AUTO_PREFIX), None, "{name}");
    }
}
#[test]
fn a_copy_is_made_after_setup_only_when_due_and_can_be_restored() {
    let w = Workspace::new();
    let empty = database::initialize_path(&w.db()).unwrap();
    assert_eq!(run_if_due(&w.db(), &w.dir(), NOW).unwrap(), None);
    drop(empty);
    // The live connection stays open: committed rows still in the WAL must be included.
    let live = clinic(&w.db());
    let name = run_if_due(&w.db(), &w.dir(), NOW).unwrap().unwrap();
    assert_eq!(w.names(), [name.clone()].into());
    assert!(crate::is_backup_name(&name));
    let copy = w.dir().join(&name);
    validate_restore_candidate(&copy, migration_reference_from_path(&w.db()).as_ref()).unwrap();
    let saved: String = Connection::open(&copy)
        .unwrap()
        .query_row("SELECT full_name FROM patients", [], |r| r.get(0))
        .unwrap();
    assert_eq!(saved, "KEPT");
    assert_eq!(
        run_if_due(&w.db(), &w.dir(), NOW + 4 * HOUR - 1).unwrap(),
        None
    );
    assert!(run_if_due(&w.db(), &w.dir(), NOW + 4 * HOUR)
        .unwrap()
        .is_some());
    let audits: i64 = live
        .query_row(
            "SELECT count(*) FROM audit_log WHERE action='backup.auto' AND actor_staff_user_id IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(audits, 2);
}
#[test]
fn retention_keeps_newest_per_day_for_seven_days_and_never_touches_other_files() {
    let w = Workspace::new();
    let others = [
        "clinic-desk-backup-1.db",
        "clinic-desk-safety-1.db",
        "clinic-desk-1.db",
        "clinic-desk-before-restore-1.db",
        "clinic-desk-before-upgrade-1.db",
        "notes.txt",
    ];
    others.iter().for_each(|name| w.touch(name));
    let future = auto(NOW + 30 * DAY);
    w.touch(&future);
    for day in 0..10 {
        // One minute apart, so both copies always share a local day.
        w.touch(&auto(NOW - day * DAY));
        w.touch(&auto(NOW - day * DAY - 60_000));
    }
    prune_days(&w.dir(), NOW);
    let mut expected: BTreeSet<String> = (0..7).map(|day| auto(NOW - day * DAY)).collect();
    expected.extend(others.map(String::from));
    expected.insert(future);
    assert_eq!(w.names(), expected);
}
#[test]
fn future_dated_copy_does_not_stop_backups_or_become_the_reported_time() {
    let w = Workspace::new();
    w.touch(&auto(NOW + DAY));
    assert!(is_due(&w.dir(), NOW));
    let failures = Failures {
        regular: true,
        upgrade: false,
    };
    assert_eq!(status(&w.dir(), &failures, NOW).last_backup_at, None);
    w.touch(&auto(NOW - HOUR));
    assert!(!is_due(&w.dir(), NOW));
    let status = status(&w.dir(), &failures, NOW);
    assert_eq!(status.last_backup_at, Some((NOW - HOUR) as u64));
    assert!(status.failed && !status.upgrade_failed);
}
#[test]
fn a_damaged_source_publishes_nothing_and_removes_nothing() {
    let w = Workspace::new();
    let db = clinic(&w.db());
    db.execute_batch("PRAGMA foreign_keys=OFF;INSERT INTO appointments(id,patient_id,practitioner_id,starts_at,ends_at,status,created_at,updated_at) VALUES ('a','missing','missing','2026-01-01T00:00:00.000Z','2026-01-01T00:30:00.000Z','scheduled','0','0');").unwrap();
    for day in 1..10 {
        w.touch(&auto(NOW - day * DAY));
    }
    let before = w.names();
    assert_eq!(
        run_if_due(&w.db(), &w.dir(), NOW).unwrap_err(),
        "RESTORE_FOREIGN_KEY_FAILED"
    );
    assert_eq!(w.names(), before);
}
#[test]
fn an_older_database_is_copied_at_its_old_schema_before_upgrade_and_a_current_one_is_not() {
    let w = Workspace::new();
    assert_eq!(before_upgrade(&w.db(), NOW).unwrap(), None);
    assert!(!w.db().exists());
    {
        let db = Connection::open(w.db()).unwrap();
        db.pragma_update(None, "journal_mode", "WAL").unwrap();
        db.execute_batch(database::HISTORY).unwrap();
        for (index, (description, sql)) in database::MIGRATIONS.iter().take(5).enumerate() {
            use sha2::{Digest, Sha384};
            db.execute_batch(sql).unwrap();
            db.execute("INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES (?1,?2,1,?3,0)",rusqlite::params![index as i64+1,description,Sha384::digest(sql.replace("\r\n","\n").as_bytes()).to_vec()]).unwrap();
        }
        db.execute_batch("INSERT INTO patients(id,full_name,created_at,updated_at) VALUES ('p','OLD','0','0')").unwrap();
    }
    for old in 1..=4 {
        w.touch(&format!("{UPGRADE_PREFIX}{old}.db"));
    }
    let name = before_upgrade(&w.db(), NOW).unwrap().unwrap();
    assert_eq!(
        w.names(),
        [
            name.clone(),
            format!("{UPGRADE_PREFIX}4.db"),
            format!("{UPGRADE_PREFIX}3.db")
        ]
        .into()
    );
    database::initialize_path(&w.db()).unwrap();
    let copy = Connection::open(w.dir().join(&name)).unwrap();
    assert_eq!(database::check_history(&copy).unwrap(), 5);
    let kept: String = copy
        .query_row("SELECT full_name FROM patients", [], |r| r.get(0))
        .unwrap();
    assert_eq!(kept, "OLD");
    assert_eq!(before_upgrade(&w.db(), NOW + 1).unwrap(), None);
}
#[test]
fn abandoned_staging_cleanup_spares_recent_and_foreign_folders() {
    let w = Workspace::new();
    for folder in [".clinic-desk-auto-1", ".clinic-desk-import-1"] {
        std::fs::create_dir(w.dir().join(folder)).unwrap();
        std::fs::write(w.dir().join(folder).join("snapshot.db"), "x").unwrap();
    }
    let before = w.names();
    remove_abandoned_staging(&w.dir());
    assert_eq!(w.names(), before);
    remove_staging(&w.dir().join(".clinic-desk-auto-1"));
    assert_eq!(w.names(), [".clinic-desk-import-1".to_string()].into());
}
