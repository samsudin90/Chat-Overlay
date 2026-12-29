use serde::{Deserialize, Serialize};
use std::fs;
use tauri::{AppHandle, Manager};
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub handle: String,
    pub channel: String,
    pub limit: usize,
    pub top: bool,
    pub saved: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounds: Option<(i32, i32, u32, u32)>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            handle: String::new(),
            channel: String::new(),
            limit: 5,
            top: true,
            saved: false,
            bounds: None,
        }
    }
}
impl Settings {
    pub fn load(a: &AppHandle) -> Self {
        let mut p: Self = a
            .path()
            .app_config_dir()
            .ok()
            .and_then(|d| fs::read(d.join("settings.json")).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if p.limit != 10 {
            p.limit = 5
        }
        p
    }
    pub fn save(&self, a: &AppHandle) -> Result<(), String> {
        let dir = a.path().app_config_dir().map_err(|e| e.to_string())?;
        (|| -> std::io::Result<()> {
            fs::create_dir_all(&dir)?;
            let tmp = dir.join("settings.tmp");
            fs::write(&tmp, serde_json::to_vec(self)?)?;
            fs::rename(tmp, dir.join("settings.json"))
        })()
        .map_err(|_| "Gagal menyimpan pengaturan".into())
    }
}
