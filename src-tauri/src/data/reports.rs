use super::*;
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocalDay {
    pub date: String,
    pub from: String,
    pub to: String,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportInput {
    pub days: Vec<LocalDay>,
    pub practitioner_id: Option<String>,
}
#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Counts {
    pub total: i64,
    pub scheduled: i64,
    pub confirmed: i64,
    pub arrived: i64,
    pub completed: i64,
    pub no_show: i64,
    pub cancelled: i64,
}
#[derive(Debug, Serialize)]
pub struct DayResult {
    pub date: String,
    pub counts: Counts,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PractitionerResult {
    pub id: String,
    pub display_name: String,
    pub is_active: bool,
    pub counts: Counts,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PractitionerOption {
    pub id: String,
    pub display_name: String,
    pub is_active: bool,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub from: String,
    pub to: String,
    pub counts: Counts,
    pub per_day: Vec<DayResult>,
    pub per_practitioner: Vec<PractitionerResult>,
    pub registered_patients: i64,
    pub practitioners: Vec<PractitionerOption>,
    pub practitioner_id: Option<String>,
}

impl Counts {
    fn add(&mut self, status: &str) -> Result<()> {
        let count = match status {
            "scheduled" => &mut self.scheduled,
            "confirmed" => &mut self.confirmed,
            "arrived" => &mut self.arrived,
            "completed" => &mut self.completed,
            "no_show" => &mut self.no_show,
            "cancelled" => &mut self.cancelled,
            _ => return Err("DATA_UNAVAILABLE".into()),
        };
        *count += 1;
        self.total += 1;
        Ok(())
    }
}

// Fixed SQL fragments only; every filter and boundary is bound separately.
const AGGREGATES: &str = "count(a.id), coalesce(sum(a.status='scheduled'),0), coalesce(sum(a.status='confirmed'),0), coalesce(sum(a.status='arrived'),0), coalesce(sum(a.status='completed'),0), coalesce(sum(a.status='no_show'),0), coalesce(sum(a.status='cancelled'),0)";
fn counts(row: &Row<'_>, start: usize) -> rusqlite::Result<Counts> {
    Ok(Counts {
        total: row.get(start)?,
        scheduled: row.get(start + 1)?,
        confirmed: row.get(start + 2)?,
        arrived: row.get(start + 3)?,
        completed: row.get(start + 4)?,
        no_show: row.get(start + 5)?,
        cancelled: row.get(start + 6)?,
    })
}
fn validate(db: &Connection, input: &ReportInput) -> Result<()> {
    if input.days.is_empty() || input.days.len() > 366 {
        return Err("DATA_INVALID".into());
    }
    if let Some(id) = &input.practitioner_id {
        text(id, 200, true)?;
    }
    for (i, day) in input.days.iter().enumerate() {
        if !valid_date(&day.date)
            || !valid_instant(&day.from)
            || !valid_instant(&day.to)
            || day.from >= day.to
        {
            return Err("DATA_INVALID".into());
        }
        // Accept DST and non-hour offset changes without treating a civil day as 24 hours.
        let hours: f64 = db
            .query_row(
                "SELECT (julianday(?2)-julianday(?1))*24",
                params![day.from, day.to],
                |r| r.get(0),
            )
            .map_err(unavailable)?;
        if hours > 48.0 {
            return Err("DATA_INVALID".into());
        }
        if i > 0 {
            let previous = &input.days[i - 1];
            let next: String = db
                .query_row("SELECT date(?1,'+1 day')", [&previous.date], |r| r.get(0))
                .map_err(unavailable)?;
            if previous.to != day.from || next != day.date {
                return Err("DATA_INVALID".into());
            }
        }
    }
    let elapsed: f64 = db
        .query_row(
            "SELECT julianday(?2)-julianday(?1)",
            params![input.days[0].from, input.days.last().unwrap().to],
            |r| r.get(0),
        )
        .map_err(unavailable)?;
    if elapsed > 367.0 {
        return Err("DATA_INVALID".into());
    }
    Ok(())
}

pub fn load(db: &mut Connection, cache: &Cache, input: ReportInput) -> Result<Report> {
    // Resolve the persisted session before validation or queries. Session cleanup happens
    // outside the read transaction so the reporting snapshot itself performs no writes.
    admin(db, cache)?;
    validate(db, &input)?;
    let tx = db.transaction().map_err(unavailable)?;
    if let Some(practitioner_id) = &input.practitioner_id {
        let exists: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM practitioners WHERE id=?1)",
                [practitioner_id],
                |r| r.get(0),
            )
            .map_err(unavailable)?;
        if !exists {
            return Err("DATA_NOT_FOUND".into());
        }
    }
    let from = input.days[0].from.clone();
    let to = input.days.last().unwrap().to.clone();
    let filter = input.practitioner_id.clone();
    let totals=tx.query_row(&format!("SELECT {AGGREGATES} FROM appointments a WHERE a.starts_at>=?1 AND a.starts_at<?2 AND (?3 IS NULL OR a.practitioner_id=?3)"),params![from,to,filter],|r|counts(r,0)).map_err(unavailable)?;
    // One pass over the range: joining every day to the table would scan it once per day.
    let mut per_day: Vec<DayResult> = input
        .days
        .iter()
        .map(|day| DayResult {
            date: day.date.clone(),
            counts: Counts::default(),
        })
        .collect();
    let rows: Vec<(String, String)> = collect(
        &tx,
        "SELECT starts_at,status FROM appointments WHERE starts_at>=?1 AND starts_at<?2 AND (?3 IS NULL OR practitioner_id=?3)",
        params![from, to, filter],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    for (starts_at, status) in rows {
        // Days are contiguous, so the first one ending after the start contains it.
        let day = input.days.partition_point(|day| day.to <= starts_at);
        per_day[day].counts.add(&status)?;
    }
    let per_practitioner = collect(
        &tx,
        &format!(
            "SELECT p.id,p.display_name,p.is_active,{AGGREGATES} FROM appointments a JOIN practitioners p ON p.id=a.practitioner_id WHERE a.starts_at>=?1 AND a.starts_at<?2 AND (?3 IS NULL OR a.practitioner_id=?3) GROUP BY p.id ORDER BY p.display_name COLLATE NOCASE,p.id"
        ),
        params![from, to, filter],
        |r| {
            Ok(PractitionerResult {
                id: r.get(0)?,
                display_name: r.get(1)?,
                is_active: r.get(2)?,
                counts: counts(r, 3)?,
            })
        },
    )?;
    let registered_patients = tx
        .query_row(
            "SELECT count(*) FROM patients WHERE created_at>=?1 AND created_at<?2",
            params![from, to],
            |r| r.get(0),
        )
        .map_err(unavailable)?;
    let practitioners = collect(
        &tx,
        "SELECT id,display_name,is_active FROM practitioners ORDER BY display_name COLLATE NOCASE,id",
        [],
        |r| {
            Ok(PractitionerOption {
                id: r.get(0)?,
                display_name: r.get(1)?,
                is_active: r.get(2)?,
            })
        },
    )?;
    tx.commit().map_err(unavailable)?;
    Ok(Report {
        from,
        to,
        counts: totals,
        per_day,
        per_practitioner,
        registered_patients,
        practitioners,
        practitioner_id: filter,
    })
}

#[tauri::command]
pub fn reports_load(
    app: tauri::AppHandle,
    state: tauri::State<crate::AuthState>,
    input: ReportInput,
) -> Result<Report> {
    load(&mut crate::open_db(&app)?, &state.0, input)
}

#[cfg(test)]
mod tests;
