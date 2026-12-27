//! Tauri shell: thin commands over `savemancer-core`.
//!
//! Security model: the web UI (and the module code running in its worker) can read and write only
//! files the app itself found by scanning, or that the user picked in a native dialog. Module bundles
//! are checked against the catalog's sha384 before they reach the UI.

use savemancer_core::{cdn::DEFAULT_CDN, find_saves, Backup, Cdn, Env, FoundSave};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

#[derive(Default)]
struct AppState {
    /// Canonical paths the UI may read and write
    allowed: Mutex<HashSet<PathBuf>>,
}

impl AppState {
    fn allow(&self, path: &Path) {
        if let Ok(p) = std::fs::canonicalize(path) {
            self.allowed.lock().unwrap().insert(p);
        }
    }
    fn check(&self, path: &str) -> Result<PathBuf, String> {
        let p = std::fs::canonicalize(path).map_err(|e| format!("{path}: {e}"))?;
        if self.allowed.lock().unwrap().contains(&p) {
            Ok(p)
        } else {
            Err("this file was not found by a scan or picked in a dialog".into())
        }
    }
}

type Res<T> = Result<T, String>;

fn data_dir(app: &AppHandle) -> Res<PathBuf> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

fn cdn(app: &AppHandle) -> Res<Cdn> {
    let base = std::env::var("SAVEMANCER_CDN").unwrap_or_else(|_| DEFAULT_CDN.to_owned());
    Ok(Cdn::new(base, data_dir(app)?.join("cache")))
}

/// Backups of a game: `<app data>/backups/<module id>/`
fn backup_dir(app: &AppHandle, game: &str) -> Res<PathBuf> {
    if game.is_empty() || !game.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err(format!("unexpected game id: {game}"));
    }
    Ok(data_dir(app)?.join("backups").join(game))
}

#[derive(Serialize)]
struct Catalog {
    registry: serde_json::Value,
    offline: bool,
}

#[tauri::command]
async fn catalog(app: AppHandle) -> Res<Catalog> {
    let cdn = cdn(&app)?;
    let fetched = tauri::async_runtime::spawn_blocking(move || cdn.registry()).await.map_err(|e| e.to_string())??;
    let registry = serde_json::from_slice(&fetched.data).map_err(|e| e.to_string())?;
    Ok(Catalog { registry, offline: fetched.offline })
}

/// Module code as text, only after the integrity check.
#[tauri::command]
async fn module_code(app: AppHandle, file: String, integrity: String) -> Res<String> {
    let cdn = cdn(&app)?;
    let fetched = tauri::async_runtime::spawn_blocking(move || cdn.module(&file, &integrity)).await.map_err(|e| e.to_string())??;
    String::from_utf8(fetched.data).map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct ScanGame {
    id: String,
    locations: Vec<String>,
    patterns: Vec<String>,
}

#[tauri::command]
async fn scan(state: State<'_, AppState>, games: Vec<ScanGame>) -> Res<HashMap<String, Vec<FoundSave>>> {
    let found = tauri::async_runtime::spawn_blocking(move || {
        let env = Env::detect();
        games.into_iter().map(|g| (g.id, find_saves(&g.locations, &g.patterns, &env))).collect::<HashMap<_, _>>()
    })
    .await
    .map_err(|e| e.to_string())?;
    for save in found.values().flatten() {
        state.allow(Path::new(&save.path));
    }
    Ok(found)
}

/// Native "open file" dialog; the picked file becomes readable and writable.
#[tauri::command]
async fn pick_save(app: AppHandle, state: State<'_, AppState>, title: String) -> Res<Option<String>> {
    let Some(picked) = app.dialog().file().set_title(title).blocking_pick_file() else { return Ok(None) };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    state.allow(&path);
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[tauri::command]
async fn read_save(state: State<'_, AppState>, path: String) -> Res<Response> {
    let path = state.check(&path)?;
    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if meta.len() > savemancer_core::locations::MAX_SAVE_SIZE {
        return Err("the file is too big for a save".into());
    }
    std::fs::read(&path).map(Response::new).map_err(|e| e.to_string())
}

/// Raw request: the body is the new file, headers carry the target and the game id.
fn raw_write_args<'a>(request: &'a Request<'_>) -> Res<(&'a [u8], String, String)> {
    let InvokeBody::Raw(data) = request.body() else { return Err("expected raw bytes".into()) };
    let header = |name: &str| -> Res<String> {
        let value = request.headers().get(name).and_then(|v| v.to_str().ok()).ok_or(format!("missing {name}"))?;
        percent_decode(value)
    };
    Ok((data.as_slice(), header("x-path")?, header("x-game")?))
}

/// Backs up the original into the app's backup folder and replaces the save.
#[tauri::command]
async fn write_save(app: AppHandle, state: State<'_, AppState>, request: Request<'_>) -> Res<Backup> {
    let (data, path, game) = raw_write_args(&request)?;
    let target = state.check(&path)?;
    savemancer_core::write_with_backup(&target, data, &backup_dir(&app, &game)?).map_err(|e| e.to_string())
}

/// Native "save as" dialog, for keeping an edited copy anywhere.
#[tauri::command]
async fn save_as(app: AppHandle, request: Request<'_>) -> Res<Option<String>> {
    let (data, name, _) = raw_write_args(&request)?;
    let Some(picked) = app.dialog().file().set_file_name(name).blocking_save_file() else { return Ok(None) };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, data).map_err(|e| e.to_string())?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[tauri::command]
async fn list_backups(app: AppHandle, state: State<'_, AppState>, path: String, game: String) -> Res<Vec<Backup>> {
    let target = state.check(&path)?;
    savemancer_core::list_backups(&target, &backup_dir(&app, &game)?).map_err(|e| e.to_string())
}

#[tauri::command]
async fn restore_backup(app: AppHandle, state: State<'_, AppState>, backup: String, game: String) -> Res<String> {
    let dir = backup_dir(&app, &game)?;
    let backup = std::fs::canonicalize(&backup).map_err(|e| e.to_string())?;
    let dir_canonical = std::fs::canonicalize(&dir).map_err(|e| e.to_string())?;
    if !backup.starts_with(&dir_canonical) {
        return Err("not a backup of this game".into());
    }
    let target = savemancer_core::restore_backup(&backup, &dir).map_err(|e| e.to_string())?;
    state.allow(&target);
    Ok(target.to_string_lossy().into_owned())
}

/// Opens the file manager at a save or at a game's backup folder.
#[tauri::command]
async fn reveal(app: AppHandle, state: State<'_, AppState>, path: Option<String>, game: Option<String>) -> Res<()> {
    let target = match (path, game) {
        (Some(p), _) => state.check(&p)?,
        (None, Some(g)) => {
            let dir = backup_dir(&app, &g)?;
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            dir
        }
        _ => return Err("nothing to show".into()),
    };
    app.opener().reveal_item_in_dir(target).map_err(|e| e.to_string())
}

fn percent_decode(s: &str) -> Res<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).map_err(|e| e.to_string())?;
            out.push(u8::from_str_radix(hex, 16).map_err(|e| e.to_string())?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![catalog, module_code, scan, pick_save, read_save, write_save, save_as, list_backups, restore_backup, reveal])
        .run(tauri::generate_context!())
        .expect("error while running Savemancer");
}

#[cfg(test)]
mod tests {
    #[test]
    fn decodes_percent_encoding() {
        assert_eq!(super::percent_decode("C%3A%5CUsers%5C%D0%AF%5CAuto0.sav").unwrap(), "C:\\Users\\Я\\Auto0.sav");
        assert_eq!(super::percent_decode("plain").unwrap(), "plain");
    }
}
