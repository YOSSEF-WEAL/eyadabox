//! Patient files: metadata-only lists, native dialogs, bounded reads and transactional SQLite BLOBs.
use super::*;
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
mod file;
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Input {
    pub patient_id: String,
    pub appointment_id: Option<String>,
    pub category: String,
    pub title: Option<String>,
    pub file_date: String,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metadata {
    id: String,
    patient_id: String,
    appointment_id: Option<String>,
    category: String,
    title: Option<String>,
    file_date: String,
    mime_type: Option<String>,
    size_bytes: Option<i64>,
    revision: i64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct SessionProof {
    actor_id: String,
    created_at: String,
    expires_at: i64,
}
fn clinician(db: &Connection, cache: &Cache) -> Result<SafeUser> {
    let user = signed_in(db, cache)?;
    if !matches!(user.role.as_str(), "admin" | "doctor") {
        return Err("DATA_FORBIDDEN".into());
    }
    Ok(user)
}
pub fn proof(db: &Connection, cache: &Cache, clinical: bool) -> Result<SessionProof> {
    let user = if clinical {
        clinician(db, cache)?
    } else {
        signed_in(db, cache)?
    };
    db.query_row(
        "SELECT created_at,expires_at FROM auth_sessions WHERE id='local' AND staff_user_id=?1",
        [&user.id],
        |r| {
            Ok(SessionProof {
                actor_id: user.id.clone(),
                created_at: r.get(0)?,
                expires_at: r.get(1)?,
            })
        },
    )
    .map_err(unavailable)
}
fn reassert(db: &Connection, cache: &Cache, expected: &SessionProof, clinical: bool) -> Result<()> {
    if proof(db, cache, clinical)? != *expected {
        return Err("ATTACHMENT_SESSION_CHANGED".into());
    }
    Ok(())
}
fn validate(db: &Connection, mut input: Input) -> Result<Input> {
    text(&input.patient_id, 200, true)?;
    if !matches!(
        input.category.as_str(),
        "lab" | "imaging" | "photo" | "other"
    ) || !valid_date(&input.file_date)
    {
        return Err("DATA_INVALID".into());
    }
    input.title = optional(input.title.as_deref(), 200)?;
    let exists: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM patients WHERE id=?1)",
            [&input.patient_id],
            |r| r.get(0),
        )
        .map_err(unavailable)?;
    if !exists {
        return Err("DATA_NOT_FOUND".into());
    }
    if let Some(appointment) = &input.appointment_id {
        text(appointment, 200, true)?;
        let belongs: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM appointments WHERE id=?1 AND patient_id=?2)",
                params![appointment, input.patient_id],
                |r| r.get(0),
            )
            .map_err(unavailable)?;
        if !belongs {
            return Err("ATTACHMENT_APPOINTMENT".into());
        }
    }
    Ok(input)
}
fn map(r: &Row<'_>) -> rusqlite::Result<Metadata> {
    Ok(Metadata {
        id: r.get(0)?,
        patient_id: r.get(1)?,
        appointment_id: r.get(2)?,
        category: r.get(3)?,
        title: r.get(4)?,
        file_date: r.get(5)?,
        mime_type: r.get(6)?,
        size_bytes: r.get(7)?,
        revision: r.get(8)?,
    })
}
// Intentionally never joins or names the bytes column/table. Receptionists receive only safe metadata.
const LIST:&str="SELECT id,patient_id,appointment_id,category,title,file_date,CASE WHEN ?2 THEN mime_type END,CASE WHEN ?2 THEN size_bytes END,revision FROM patient_attachments WHERE patient_id=?1 ORDER BY file_date DESC,created_at DESC,id";
pub fn list(db: &Connection, cache: &Cache, patient_id: String) -> Result<Vec<Metadata>> {
    let user = signed_in(db, cache)?;
    text(&patient_id, 200, true)?;
    collect(
        db,
        LIST,
        params![patient_id, user.role != "receptionist"],
        map,
    )
}
pub fn total(db: &Connection, cache: &Cache) -> Result<i64> {
    admin(db, cache)?;
    db.query_row(
        "SELECT COALESCE(sum(size_bytes),0) FROM patient_attachments",
        [],
        |r| r.get(0),
    )
    .map_err(unavailable)
}
pub fn upload_path(
    db: &mut Connection,
    cache: &Cache,
    expected: &SessionProof,
    input: Input,
    path: &Path,
) -> Result<Metadata> {
    reassert(db, cache, expected, false)?;
    validate(db, input.clone())?;
    let loaded = file::read(path)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    reassert(&tx, cache, expected, false)?;
    let input = validate(&tx, input)?;
    let id = id(&tx)?;
    let stamp = stamp(&tx)?;
    tx.execute("INSERT INTO patient_attachments(id,patient_id,appointment_id,category,title,file_date,mime_type,size_bytes,uploaded_by,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",params![id,input.patient_id,input.appointment_id,input.category,input.title,input.file_date,loaded.kind.mime(),loaded.bytes.len()as i64,expected.actor_id,stamp]).map_err(unavailable)?;
    tx.execute(
        "INSERT INTO patient_attachment_bytes(attachment_id,bytes) VALUES (?1,?2)",
        params![id, loaded.bytes],
    )
    .map_err(unavailable)?;
    crate::audit_event(
        &tx,
        Some(&expected.actor_id),
        "attachment.upload",
        "patient_attachment",
        &id,
        Some(&serde_json::json!({"patientId":input.patient_id,"attachmentCount":1}).to_string()),
    )?;
    let user = signed_in(&tx, cache)?;
    let record=tx.query_row("SELECT id,patient_id,appointment_id,category,title,file_date,CASE WHEN ?2 THEN mime_type END,CASE WHEN ?2 THEN size_bytes END,revision FROM patient_attachments WHERE id=?1",params![id,user.role!="receptionist"],map).map_err(unavailable)?;
    tx.commit().map_err(unavailable)?;
    Ok(record)
}
fn content(db: &Connection, attachment_id: &str) -> Result<(file::Kind, Vec<u8>)> {
    text(attachment_id, 200, true)?;
    let row:Option<(String,i64,i64)>=db.query_row("SELECT a.mime_type,a.size_bytes,length(b.bytes) FROM patient_attachments a JOIN patient_attachment_bytes b ON b.attachment_id=a.id WHERE a.id=?1",[attachment_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(unavailable)?;
    let (mime, size, length) = row.ok_or("DATA_NOT_FOUND")?;
    if size < 1 || size as u64 > file::MAX_BYTES || length != size {
        return Err("ATTACHMENT_DAMAGED".into());
    }
    let kind = file::Kind::from_mime(&mime)?;
    let bytes = db
        .query_row(
            "SELECT bytes FROM patient_attachment_bytes WHERE attachment_id=?1",
            [attachment_id],
            |r| r.get(0),
        )
        .map_err(unavailable)?;
    Ok((kind, bytes))
}
pub fn image(db: &Connection, cache: &Cache, attachment_id: String) -> Result<String> {
    clinician(db, cache)?;
    text(&attachment_id, 200, true)?;
    let mime: String = db
        .query_row(
            "SELECT mime_type FROM patient_attachments WHERE id=?1",
            [&attachment_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(unavailable)?
        .ok_or("DATA_NOT_FOUND")?;
    if mime == "application/pdf" {
        return Err("ATTACHMENT_PDF_SAVE_ONLY".into());
    }
    let (kind, bytes) = content(db, &attachment_id)?;
    Ok(file::data_url(kind, &bytes))
}
pub fn delete(
    db: &mut Connection,
    cache: &Cache,
    attachment_id: String,
    revision: i64,
    confirmation: String,
) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)?;
    let user = clinician(&tx, cache)?;
    text(&attachment_id, 200, true)?;
    if confirmation != "DELETE" {
        return Err("ATTACHMENT_CONFIRMATION".into());
    }
    if revision < 1 {
        return Err("DATA_INVALID".into());
    }
    let changed = tx
        .execute(
            "DELETE FROM patient_attachments WHERE id=?1 AND revision=?2",
            params![attachment_id, revision],
        )
        .map_err(unavailable)?;
    if changed != 1 {
        return Err("ATTACHMENT_STALE".into());
    }
    crate::audit_event(
        &tx,
        Some(&user.id),
        "attachment.delete",
        "patient_attachment",
        &attachment_id,
        Some("{\"attachmentCount\":1}"),
    )?;
    tx.commit().map_err(unavailable)?;
    Ok(())
}
pub fn save_copy_path(
    db: &Connection,
    cache: &Cache,
    expected: &SessionProof,
    attachment_id: &str,
    root: &Path,
    destination: &Path,
) -> Result<()> {
    reassert(db, cache, expected, true)?;
    if crate::path_is_within_root(root, destination) {
        return Err("ATTACHMENT_DESTINATION_PROTECTED".into());
    }
    let (kind, bytes) = content(db, attachment_id)?;
    if !kind.matches(destination) {
        return Err("ATTACHMENT_EXTENSION".into());
    }
    let parent = destination.parent().ok_or("ATTACHMENT_FILE_UNAVAILABLE")?;
    let staging = crate::create_unique_staging_dir(parent, ".clinic-attachment-")
        .map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE")?;
    let staged = staging.join("copy");
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staged)
            .map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE")?;
        file.write_all(&bytes)
            .map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE")?;
        file.sync_all().map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE")?;
        drop(file);
        reassert(db, cache, expected, true)?;
        if crate::path_is_within_root(root, destination) {
            return Err("ATTACHMENT_DESTINATION_PROTECTED".into());
        }
        fs::rename(&staged, destination).map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE".to_string())
    })();
    let _ = fs::remove_file(&staged);
    let _ = fs::remove_dir(&staging);
    result?;
    if crate::audit_event(
        db,
        Some(&expected.actor_id),
        "attachment.save_copy",
        "patient_attachment",
        attachment_id,
        Some("{\"attachmentCount\":1}"),
    )
    .is_err()
    {
        log::warn!("attachment save-copy audit unavailable");
    }
    Ok(())
}
#[tauri::command]
pub async fn attachments_list(app: AppHandle, patient_id: String) -> Result<Vec<Metadata>> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<crate::AuthState>();
        list(&crate::open_db(&app)?, &state.0, patient_id)
    })
    .await
    .map_err(|_| "DATA_UNAVAILABLE")?
}
#[tauri::command]
pub async fn attachments_total(app: AppHandle) -> Result<i64> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<crate::AuthState>();
        total(&crate::open_db(&app)?, &state.0)
    })
    .await
    .map_err(|_| "DATA_UNAVAILABLE")?
}
#[tauri::command]
pub async fn attachments_image(app: AppHandle, attachment_id: String) -> Result<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<crate::AuthState>();
        image(&crate::open_db(&app)?, &state.0, attachment_id)
    })
    .await
    .map_err(|_| "DATA_UNAVAILABLE")?
}
#[tauri::command]
pub async fn attachments_delete(
    app: AppHandle,
    attachment_id: String,
    revision: i64,
    confirmation: String,
) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<crate::AuthState>();
        delete(
            &mut crate::open_db(&app)?,
            &state.0,
            attachment_id,
            revision,
            confirmation,
        )
    })
    .await
    .map_err(|_| "DATA_UNAVAILABLE")?
}
#[tauri::command]
pub async fn attachments_upload(app: AppHandle, input: Input) -> Result<Option<Metadata>> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<crate::AuthState>();
        let expected = {
            let db = crate::open_db(&app)?;
            let p = proof(&db, &state.0, false)?;
            validate(&db, input.clone())?;
            p
        };
        let chosen = app
            .dialog()
            .file()
            .add_filter(
                "JPEG / PNG / WebP / PDF",
                &["jpg", "jpeg", "png", "webp", "pdf"],
            )
            .blocking_pick_file();
        // Recheck even when a dialog was cancelled: no previous authorization survives a role/session change.
        let mut db = crate::open_db(&app)?;
        reassert(&db, &state.0, &expected, false)?;
        let Some(chosen) = chosen else {
            return Ok(None);
        };
        let path = chosen
            .into_path()
            .map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE")?;
        upload_path(&mut db, &state.0, &expected, input, &path).map(Some)
    })
    .await
    .map_err(|_| "DATA_UNAVAILABLE")?
}
#[tauri::command]
pub async fn attachments_save_copy(app: AppHandle, attachment_id: String) -> Result<bool> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<crate::AuthState>();
        let (expected, kind) = {
            let db = crate::open_db(&app)?;
            let p = proof(&db, &state.0, true)?;
            text(&attachment_id, 200, true)?;
            let mime: String = db
                .query_row(
                    "SELECT mime_type FROM patient_attachments WHERE id=?1",
                    [&attachment_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(unavailable)?
                .ok_or("DATA_NOT_FOUND")?;
            (p, file::Kind::from_mime(&mime)?)
        };
        let chosen = app
            .dialog()
            .file()
            .add_filter(kind.extension(), &[kind.extension()])
            .set_file_name(format!(
                "attachment-{}.{}",
                crate::timestamp_millis(),
                kind.extension()
            ))
            .blocking_save_file();
        let db = crate::open_db(&app)?;
        reassert(&db, &state.0, &expected, true)?;
        let Some(chosen) = chosen else {
            return Ok(false);
        };
        let path = chosen
            .into_path()
            .map_err(|_| "ATTACHMENT_FILE_UNAVAILABLE")?;
        let live = crate::local_db_path(&app)?;
        let root = live.parent().ok_or("ATTACHMENT_FILE_UNAVAILABLE")?;
        save_copy_path(&db, &state.0, &expected, &attachment_id, root, &path)?;
        Ok(true)
    })
    .await
    .map_err(|_| "DATA_UNAVAILABLE")?
}
#[cfg(test)]
mod tests;
