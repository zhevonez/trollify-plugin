use std::{
    fs,
    path::{Path, PathBuf},
    sync::{OnceLock, RwLock},
};

use serde::{Deserialize, Serialize};
use tracing::warn;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginConfig {
    pub default_lang: String,
    pub play_gui_sounds: bool,
    pub fake_lava_secs: u64,
    pub pumpkin_secs: u64,
    pub camera_secs: u64,
    pub fake_diamonds_ttl_secs: u64,
    pub curse_triggers: u8,
    pub curse_interval_secs: u64,
    pub visual_fire_secs: u64,
}

impl Default for PluginConfig {
    fn default() -> Self {
        Self {
            default_lang: "en_us".to_string(),
            play_gui_sounds: true,
            fake_lava_secs: 4,
            pumpkin_secs: 5,
            camera_secs: 4,
            fake_diamonds_ttl_secs: 60,
            curse_triggers: 6,
            curse_interval_secs: 10,
            visual_fire_secs: 4,
        }
    }
}

struct ConfigState {
    path: PathBuf,
    data: PluginConfig,
}

static CONFIG: OnceLock<RwLock<ConfigState>> = OnceLock::new();

pub fn init(data_dir: &str) {
    let path = PathBuf::from(data_dir).join("config.json");
    let data = load_from_disk(&path);
    let _ = CONFIG.set(RwLock::new(ConfigState { path, data }));
}

pub fn reload() {
    let Some(lock) = CONFIG.get() else { return };
    if let Ok(mut guard) = lock.write() {
        guard.data = load_from_disk(&guard.path);
    }
}

fn load_from_disk(path: &Path) -> PluginConfig {
    if let Ok(raw) = fs::read_to_string(path)
        && let Ok(cfg) = serde_json::from_str::<PluginConfig>(&raw)
    {
        // Дописываем новые поля в существующий config.json при обновлении
        if let Ok(pretty) = serde_json::to_string_pretty(&cfg) {
            let _ = fs::write(path, pretty);
        }
        return cfg;
    }
    let cfg = PluginConfig::default();
    if let Ok(pretty) = serde_json::to_string_pretty(&cfg) {
        let _ = fs::write(path, pretty);
    }
    cfg
}

pub fn get() -> PluginConfig {
    CONFIG
        .get()
        .and_then(|l| l.read().ok())
        .map_or_else(PluginConfig::default, |g| g.data.clone())
}

pub fn default_lang() -> String {
    get().default_lang
}

pub fn set_default_lang(code: &str) {
    let Some(lock) = CONFIG.get() else { return };
    if let Ok(mut guard) = lock.write() {
        guard.data.default_lang = code.to_lowercase();
        if let Ok(json) = serde_json::to_string_pretty(&guard.data)
            && let Err(err) = fs::write(&guard.path, json)
        {
            warn!("Failed to save config.json: {err}");
        }
    }
}