use crate::{error::AppError, AppState};
use rusqlite::params;
use serde_json::{json, Value};
use tauri::State;

pub async fn author(state: &AppState) -> Result<u64, String> {
    state
        .current_user
        .read()
        .await
        .as_ref()
        .map(|u| u.user_id)
        .ok_or_else(|| AppError::AuthRequired.into())
}

#[tauri::command]
pub async fn author_records(kind: String, state: State<'_, AppState>) -> Result<Value, String> {
    let owner = author(&state).await?;
    let conn = state.db.lock()?;
    let mut stmt = conn
        .prepare("SELECT item,payload FROM author_records WHERE author=? AND kind=?")
        .map_err(AppError::from)?;
    let mut out = json!({});
    let rows = stmt
        .query_map(params![owner, kind], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(AppError::from)?;
    for item in rows {
        let (key, raw) = item.map_err(AppError::from)?;
        out[key] =
            serde_json::from_str(&raw).map_err(|e| format!("Could not read local record: {e}"))?;
    }
    Ok(out)
}

#[tauri::command]
pub async fn save_author_record(
    kind: String,
    item: String,
    payload: Option<Value>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let owner = author(&state).await?;
    let conn = state.db.lock()?;
    if let Some(value)=payload {
        conn.execute("INSERT INTO author_records VALUES(?,?,?,?) ON CONFLICT(author,kind,item) DO UPDATE SET payload=excluded.payload",params![owner,kind,item,value.to_string()])
    }else{
        conn.execute("DELETE FROM author_records WHERE author=? AND kind=? AND item=?",params![owner,kind,item])
    }.map_err(AppError::from)?;
    Ok(())
}

#[tauri::command]
pub async fn activity_feed(
    state: State<'_, AppState>,
) -> Result<Vec<crate::db::activity::Event>, String> {
    let owner = author(&state).await?;
    Ok(state.db.events(owner)?)
}

#[tauri::command]
pub async fn update_activity(
    ids: Vec<i64>,
    action: String,
    until: i64,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let owner = author(&state).await?;
    let sql=match action.as_str(){
        "read"=>"UPDATE activity SET seen=1, notified=1 WHERE author=? AND id=?",
        "dismiss"=>"UPDATE activity SET dismissed=1, notified=1 WHERE author=? AND id=?",
        "unread"=>"UPDATE activity SET seen=0,dismissed=0,snoozed_until=0 WHERE author=? AND id=?",
        "snooze"=>"UPDATE activity SET seen=0,dismissed=0,notified=0,snoozed_until=?3 WHERE author=?1 AND id=?2",
        _=>return Err("Unknown activity action".into())
    };
    let mut conn = state.db.lock()?;
    let tx = conn.transaction().map_err(AppError::from)?;
    for id in ids {
        if action == "snooze" {
            tx.execute(sql, params![owner, id, until])
        } else {
            tx.execute(sql, params![owner, id])
        }
        .map_err(AppError::from)?;
    }
    tx.commit().map_err(AppError::from)?;
    Ok(())
}

#[tauri::command]
pub async fn report_dates(state: State<'_, AppState>) -> Result<Vec<(String, String)>, String> {
    let owner = author(&state).await?;
    let conn = state.db.lock()?;
    let mut query = conn
        .prepare("SELECT mod_id, created_at FROM bug_index WHERE author=?")
        .map_err(AppError::from)?;
    let rows = query
        .query_map([owner], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(AppError::from)?;
    Ok(rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(AppError::from)?)
}
#[tauri::command]
pub async fn workspace_backup(
    path: String,
    restore: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let owner = author(&state).await?;
    if !path.ends_with(".json") {
        return Err("Use a .json backup file.".into());
    }
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        if restore {
            let data = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            let safety =
                std::path::PathBuf::from(format!("{}.before-restore.json", uuid::Uuid::new_v4()));
            let safety = dirs::data_dir()
                .ok_or("Missing application data folder")?
                .join("app.moddeck.desktop")
                .join(safety);
            std::fs::write(safety, db.export_workspace(owner)?).map_err(|e| e.to_string())?;
            db.import_workspace(owner, &data)?;
        } else {
            std::fs::write(path, db.export_workspace(owner)?).map_err(|e| e.to_string())?;
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}
