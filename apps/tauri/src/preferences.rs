use serde::{Deserialize, Serialize};
use tauri::Manager;

/// Only non-secret settings are persisted. PEM/key contents are deliberately absent.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    mode: String,
    endpoint: String,
    bind: String,
    identity: String,
    hostname: String,
    client_identity: String,
    insecure: bool,
    demo: bool,
    auto_start: bool,
}
#[tauri::command]
pub fn load_preferences(app: tauri::AppHandle) -> Result<Option<Preferences>, String> {
    let path = app
        .path()
        .app_config_dir()
        .map_err(|e| e.to_string())?
        .join("settings.json");
    if !path.exists() {
        return Ok(None);
    }
    if path.metadata().map_err(|e| e.to_string())?.len() > 16_384 {
        return Err("Settings file is too large".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes);
    serde_json::from_slice(bytes)
        .map(Some)
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn save_preferences(app: tauri::AppHandle, preferences: Preferences) -> Result<(), String> {
    let directory = app.path().app_config_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let contents = serde_json::to_vec_pretty(&preferences).map_err(|e| e.to_string())?;
    std::fs::write(directory.join("settings.json"), contents).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn import_identity(directory: String) -> Result<serde_json::Value, String> {
    let directory = std::path::Path::new(&directory);
    let read = |name| -> Result<String, String> {
        let file = directory.join(name);
        if file.metadata().map_err(|e| e.to_string())?.len() > 65_536 {
            return Err("Identity file is too large".into());
        }
        std::fs::read_to_string(file).map_err(|e| e.to_string())
    };
    Ok(
        serde_json::json!({"ca":read("ca.pem")?,"certificate":read("client.pem")?,"key":read("client.key")?}),
    )
}
