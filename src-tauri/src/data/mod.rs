//! Narrow native clinic operations. Cores accept a connection and resolve the saved caller.
pub mod appointments;
pub mod attachments;
pub mod billing;
pub mod appointment_reads;
pub mod patients;
pub mod practitioners;
pub mod private_notes;
pub mod reports;
pub mod series;
pub mod settings;
pub mod staff;
pub mod time_off;
pub mod visits;
pub mod queue;
pub mod medical;
pub mod specialties;
pub mod clinical;

use crate::SafeUser;
use rusqlite::{Connection, Params, Row};
use std::sync::Mutex;

type Cache = Mutex<Option<SafeUser>>;
type Result<T> = std::result::Result<T, String>;
fn unavailable(_: rusqlite::Error) -> String {
    "DATA_UNAVAILABLE".into()
}
fn signed_in(db: &Connection, cache: &Cache) -> Result<SafeUser> {
    crate::resolve_session_user(db, cache)?.ok_or("DATA_UNAUTHENTICATED".into())
}
fn admin(db: &Connection, cache: &Cache) -> Result<SafeUser> {
    let user = signed_in(db, cache)?;
    if user.role != "admin" {
        return Err("DATA_FORBIDDEN".into());
    }
    Ok(user)
}
fn text(value: &str, max: usize, required: bool) -> Result<String> {
    let value = value.trim();
    if (required && value.is_empty()) || value.chars().count() > max || value.contains('\0') {
        return Err("DATA_INVALID".into());
    }
    Ok(value.into())
}
fn optional(value: Option<&str>, max: usize) -> Result<Option<String>> {
    Ok(value
        .map(|v| text(v, max, false))
        .transpose()?
        .filter(|v| !v.is_empty()))
}
fn id(db: &Connection) -> Result<String> {
    db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))
        .map_err(unavailable)
}
fn stamp(db: &Connection) -> Result<String> {
    db.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| {
        r.get(0)
    })
    .map_err(unavailable)
}
fn collect<T>(
    db: &Connection,
    query: &str,
    args: impl Params,
    map: fn(&Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>> {
    db.prepare(query)
        .map_err(unavailable)?
        .query_map(args, map)
        .map_err(unavailable)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(unavailable)
}
fn valid_date(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || b.iter()
            .enumerate()
            .any(|(i, c)| i != 4 && i != 7 && !c.is_ascii_digit())
    {
        return false;
    }
    let year: u32 = value[..4].parse().unwrap_or(0);
    let month: usize = value[5..7].parse().unwrap_or(0);
    let day: u32 = value[8..10].parse().unwrap_or(0);
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = [
        0,
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    year > 0 && month <= 12 && day > 0 && day <= days[month]
}
fn valid_time(value: &str) -> bool {
    let b = value.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && [b[0], b[1], b[3], b[4]].iter().all(u8::is_ascii_digit)
        && &value[..2] < "24"
        && &value[3..] < "60"
}
fn valid_instant(value: &str) -> bool {
    // JS Date.toISOString(), also used by the existing database. Canonical UTC makes
    // lexical ordering reliable for overlap checks, including old records.
    let b = value.as_bytes();
    b.len() == 24
        && b.is_ascii()
        && b[10] == b'T'
        && b[16] == b':'
        && b[19] == b'.'
        && b[23] == b'Z'
        && valid_date(&value[..10])
        && valid_time(&value[11..16])
        && &value[17..19] < "60"
        && b[17..19]
            .iter()
            .chain(b[20..23].iter())
            .all(u8::is_ascii_digit)
}

#[cfg(test)]
mod tests;
