use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Default, Serialize, Deserialize)]
pub struct Config {
    pub library_path: Option<PathBuf>,
}

fn config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("mpv-appletv")
        .join("config.json")
}

pub fn load() -> Config {
    let path = config_path();

    fs::read_to_string(path)
        .ok()
        .and_then(|data| {
            serde_json::from_str(&data).ok()
        })
        .unwrap_or_default()
}

pub fn save(config: &Config) {
    let path = config_path();

    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    if let Ok(data) = serde_json::to_string_pretty(config) {
        if let Err(error) = fs::write(path, data) {
            eprintln!("Could not save config: {error}");
        }
    }
}