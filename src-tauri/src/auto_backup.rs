//! Automatic local copies. Timing comes from the file names, never from the database, so
//! restoring an old backup cannot change the schedule. See docs/tasks/15-automatic-backups.md.
use crate::{
    create_unique_staging_dir, database, migration_reference_from_path, publish_staged_backup_as,
    snapshot_sqlite_database, timestamp_millis, validate_restore_candidate,
};
use rusqlite::Connection;
use serde::Serialize;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};
use tauri::{AppHandle, Manager};

const AUTO_PREFIX: &str = "clinic-desk-auto-";
const UPGRADE_PREFIX: &str = "clinic-desk-before-upgrade-";
const STAGING_PREFIX: &str = ".clinic-desk-auto-";
const INTERVAL_HOURS: u64 = 4;
const KEEP_DAYS: usize = 7;
const KEEP_UPGRADES: usize = 3;
const FIRST_RUN: Duration = Duration::from_secs(60);
const CHECK_EVERY: Duration = Duration::from_secs(600);

#[derive(Default)]
pub struct Failures {
    regular: bool,
    upgrade: bool,
}
pub struct AutoBackup(pub Mutex<Failures>);

/// Milliseconds from `<prefix><digits>.db` or `<prefix><digits>-<n>.db`; anything else is not ours.
fn stamp_of(name: &str, prefix: &str) -> Option<u128> {
    let body = name.strip_prefix(prefix)?.strip_suffix(".db")?;
    let (stamp, attempt) = body.split_once('-').unwrap_or((body, "0"));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(stamp) || !digits(attempt) {
        return None;
    }
    stamp.parse().ok()
}
/// Newest first, without files dated after `now`: a wrong clock must neither count as a
/// recent copy nor push out real ones.
fn copies(directory: &Path, prefix: &str, now: u128) -> Vec<(u128, String)> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut found: Vec<_> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter_map(|name| stamp_of(&name, prefix).map(|stamp| (stamp, name)))
        .filter(|(stamp, _)| *stamp <= now)
        .collect();
    found.sort();
    found.reverse();
    found
}
fn is_due(directory: &Path, now: u128) -> bool {
    copies(directory, AUTO_PREFIX, now)
        .first()
        .is_none_or(|(stamp, _)| now - stamp >= u128::from(INTERVAL_HOURS) * 3_600_000)
}
fn local_day(clock: &Connection, stamp: u128) -> Option<String> {
    clock
        .query_row(
            "SELECT date(?1,'unixepoch','localtime')",
            [i64::try_from(stamp / 1000).ok()?],
            |r| r.get(0),
        )
        .ok()
}
/// Keeps the newest copy of each of the most recent days. A copy whose day is unknown is kept.
fn prune_days(directory: &Path, now: u128) {
    let Ok(clock) = Connection::open_in_memory() else {
        return;
    };
    let mut days = BTreeSet::new();
    for (stamp, name) in copies(directory, AUTO_PREFIX, now) {
        let Some(day) = local_day(&clock, stamp) else {
            continue;
        };
        if days.contains(&day) || days.len() >= KEEP_DAYS {
            let _ = std::fs::remove_file(directory.join(name));
        } else {
            days.insert(day);
        }
    }
}
fn prune_upgrades(directory: &Path, now: u128) {
    for (_, name) in copies(directory, UPGRADE_PREFIX, now)
        .into_iter()
        .skip(KEEP_UPGRADES)
    {
        let _ = std::fs::remove_file(directory.join(name));
    }
}
/// Staged, checked like a restore, then published without replacing any file.
fn publish(source: &Path, directory: &Path, prefix: &str, now: u128) -> Result<String, String> {
    std::fs::create_dir_all(directory).map_err(|_| "BACKUP_UNAVAILABLE")?;
    let staging = create_unique_staging_dir(directory, STAGING_PREFIX)?;
    let staged = staging.join("snapshot.db");
    let result = snapshot_sqlite_database(source, &staged)
        .and_then(|()| {
            validate_restore_candidate(&staged, migration_reference_from_path(source).as_ref())
        })
        .and_then(|()| publish_staged_backup_as(&staged, directory, prefix, now));
    remove_staging(&staging);
    result
}
fn remove_staging(staging: &Path) {
    for file in ["snapshot.db", "snapshot.db-journal"] {
        let _ = std::fs::remove_file(staging.join(file));
    }
    // Refuses a folder that holds anything else.
    let _ = std::fs::remove_dir(staging);
}
/// Closing the app mid-copy leaves a staging folder. Recent ones may still be in use.
fn remove_abandoned_staging(directory: &Path) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let ours = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(STAGING_PREFIX));
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|time| time.elapsed().ok())
            .is_some_and(|age| age > Duration::from_secs(24 * 3600));
        if ours && old && entry.path().is_dir() {
            remove_staging(&entry.path());
        }
    }
}
/// Returns the new copy, or `None` when nothing is due or the clinic is not set up yet.
fn run_if_due(source: &Path, directory: &Path, now: u128) -> Result<Option<String>, String> {
    if !is_due(directory, now) {
        return Ok(None);
    }
    let db = database::open_existing(source)?;
    if crate::required(&db)? {
        return Ok(None);
    }
    let name = publish(source, directory, AUTO_PREFIX, now)?;
    prune_days(directory, now);
    if let Err(code) = crate::audit_event(
        &db,
        None,
        "backup.auto",
        "local_backup",
        "local_database",
        Some("{\"backupCount\":1}"),
    ) {
        log::warn!("audit write failed for backup.auto: {code}");
    }
    Ok(Some(name))
}
/// Copies an existing database that this version is about to upgrade. Current, new, unknown and
/// no longer restorable databases are left to initialization.
pub fn before_upgrade(source: &Path, now: u128) -> Result<Option<String>, String> {
    if !source.is_file() {
        return Ok(None);
    }
    let applied = {
        let db = database::open_existing(source)?;
        match database::check_history(&db) {
            Ok(count) => count,
            Err(_) => return Ok(None),
        }
    };
    if applied >= database::MIGRATIONS.len()
        || (applied as i64) < crate::MIN_RESTORABLE_SCHEMA_VERSION
    {
        return Ok(None);
    }
    let directory = source.parent().ok_or("BACKUP_UNAVAILABLE")?.join("backups");
    let name = publish(source, &directory, UPGRADE_PREFIX, now)?;
    prune_upgrades(&directory, now);
    Ok(Some(name))
}
pub fn record_upgrade(app: &AppHandle, failed: bool) {
    if let Ok(mut state) = app.state::<AutoBackup>().0.lock() {
        state.upgrade = failed;
    }
}
fn tick(app: &AppHandle) -> Result<(), String> {
    let ready = app.state::<database::Startup>().0.is_ok()
        && *app
            .state::<database::Ready>()
            .0
            .lock()
            .map_err(|_| "DATABASE_UNAVAILABLE")?;
    if !ready {
        return Ok(());
    }
    let source = crate::local_db_path(app)?;
    let directory = crate::backup_directory(app)?;
    run_if_due(&source, &directory, timestamp_millis()).map(|_| ())
}
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_RUN);
        if let Ok(directory) = crate::backup_directory(&app) {
            remove_abandoned_staging(&directory);
        }
        loop {
            let result = tick(&app);
            if let Err(code) = &result {
                log::warn!("automatic backup failed: {code}");
            }
            if let Ok(mut state) = app.state::<AutoBackup>().0.lock() {
                state.regular = result.is_err();
            }
            std::thread::sleep(CHECK_EVERY);
        }
    });
}
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    last_backup_at: Option<u64>,
    failed: bool,
    upgrade_failed: bool,
    interval_hours: u64,
    keep_days: usize,
}
fn status(directory: &Path, failures: &Failures, now: u128) -> Status {
    Status {
        last_backup_at: copies(directory, AUTO_PREFIX, now)
            .first()
            .and_then(|(stamp, _)| u64::try_from(*stamp).ok()),
        failed: failures.regular,
        upgrade_failed: failures.upgrade,
        interval_hours: INTERVAL_HOURS,
        keep_days: KEEP_DAYS,
    }
}
#[tauri::command]
pub fn auto_backup_status(
    app: AppHandle,
    state: tauri::State<crate::AuthState>,
) -> Result<Status, String> {
    crate::require_admin(&app, &state)?;
    let directory: PathBuf = crate::backup_directory(&app)?;
    let failures = app.state::<AutoBackup>();
    let failures = failures.0.lock().map_err(|_| "BACKUP_UNAVAILABLE")?;
    Ok(status(&directory, &failures, timestamp_millis()))
}

#[cfg(test)]
mod tests;
