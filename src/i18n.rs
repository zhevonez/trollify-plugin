use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{OnceLock, RwLock},
};

use pumpkin_plugin_api_v0_2::{Player, command::CommandSender};
use serde::{Deserialize, Serialize};
use tracing::warn;

const EMBEDDED_EN: &str = include_str!("../lang/en_us.json");
const EMBEDDED_RU: &str = include_str!("../lang/ru_ru.json");
const FALLBACK_LANG: &str = "en_us";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PluginConfig {
    default_lang: String,
}

impl Default for PluginConfig {
    fn default() -> Self {
        Self {
            default_lang: FALLBACK_LANG.to_string(),
        }
    }
}

struct I18nState {
    data_folder: PathBuf,
    config: PluginConfig,
    player_langs: HashMap<String, String>,
    bundles: HashMap<String, HashMap<String, String>>,
}

static STATE: OnceLock<RwLock<I18nState>> = OnceLock::new();

pub fn init(data_folder: &str) {
    let data_path = PathBuf::from(data_folder);
    let mut bundles = HashMap::new();

    let en_map: HashMap<String, String> =
        serde_json::from_str(EMBEDDED_EN).unwrap_or_default();
    let ru_map: HashMap<String, String> =
        serde_json::from_str(EMBEDDED_RU).unwrap_or_default();
    bundles.insert("en_us".to_string(), en_map.clone());
    bundles.insert("ru_ru".to_string(), ru_map.clone());

    let lang_dir = data_path.join("lang");
    if let Err(err) = fs::create_dir_all(&lang_dir) {
        warn!("Cannot create data/lang folder (fs.write.data missing?): {err}. Using embedded translations.");
    } else {
        ensure_default_lang_file(&lang_dir.join("en_us.json"), EMBEDDED_EN);
        ensure_default_lang_file(&lang_dir.join("ru_ru.json"), EMBEDDED_RU);
        load_disk_bundles(&lang_dir, &mut bundles);
    }

    let config = load_or_create_config(&data_path);
    let player_langs = load_player_langs(&data_path);

    let state = I18nState {
        data_folder: data_path,
        config,
        player_langs,
        bundles,
    };

    let _ = STATE.set(RwLock::new(state));
}

fn ensure_default_lang_file(path: &Path, content: &str) {
    if !path.exists() {
        let _ = fs::write(path, content);
    }
}

fn load_disk_bundles(lang_dir: &Path, bundles: &mut HashMap<String, HashMap<String, String>>) {
    let Ok(entries) = fs::read_dir(lang_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let lang_code = stem.to_lowercase();
        if let Ok(raw) = fs::read_to_string(&path)
            && let Ok(parsed) = serde_json::from_str::<HashMap<String, String>>(&raw)
        {
            // Сохраняем встроенные ключи как базу, сверху накатываем значения с диска
            let entry = bundles.entry(lang_code).or_default();
            for (k, v) in parsed {
                entry.insert(k, v);
            }
        }
    }
}

fn load_or_create_config(data_dir: &Path) -> PluginConfig {
    let path = data_dir.join("config.json");
    if let Ok(raw) = fs::read_to_string(&path)
        && let Ok(cfg) = serde_json::from_str::<PluginConfig>(&raw)
    {
        return cfg;
    }
    let cfg = PluginConfig::default();
    if let Ok(json) = serde_json::to_string_pretty(&cfg) {
        let _ = fs::write(&path, json);
    }
    cfg
}

fn load_player_langs(data_dir: &Path) -> HashMap<String, String> {
    let path = data_dir.join("player_langs.json");
    if let Ok(raw) = fs::read_to_string(&path)
        && let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&raw)
    {
        return map;
    }
    HashMap::new()
}

fn save_config(state: &I18nState) {
    let path = state.data_folder.join("config.json");
    if let Ok(json) = serde_json::to_string_pretty(&state.config)
        && let Err(err) = fs::write(path, json)
    {
        warn!("Failed to save config.json: {err}");
    }
}

fn save_player_langs(state: &I18nState) {
    let path = state.data_folder.join("player_langs.json");
    if let Ok(json) = serde_json::to_string_pretty(&state.player_langs)
        && let Err(err) = fs::write(path, json)
    {
        warn!("Failed to save player_langs.json: {err}");
    }
}

pub fn available_langs() -> Vec<String> {
    let Some(lock) = STATE.get() else {
        return vec![FALLBACK_LANG.to_string()];
    };
    let Ok(guard) = lock.read() else {
        return vec![FALLBACK_LANG.to_string()];
    };
    let mut langs: Vec<String> = guard.bundles.keys().cloned().collect();
    langs.sort();
    langs
}

pub fn is_supported_lang(code: &str) -> bool {
    let normalized = code.to_lowercase();
    if normalized == "auto" {
        return true;
    }
    let Some(lock) = STATE.get() else {
        return false;
    };
    lock.read()
        .is_ok_and(|g| g.bundles.contains_key(&normalized))
}

pub fn resolve_player_lang(player: &Player) -> String {
    let uuid = player.get_id().to_string();
    let client_locale = player.get_locale().to_lowercase();
    resolve_by_uuid(Some(&uuid), Some(&client_locale))
}

pub fn resolve_sender_lang(sender: &CommandSender) -> String {
    if let Some(player) = sender.as_player() {
        resolve_player_lang(&player)
    } else {
        resolve_by_uuid(None, None)
    }
}

fn resolve_by_uuid(uuid: Option<&str>, client_locale: Option<&str>) -> String {
    let Some(lock) = STATE.get() else {
        return FALLBACK_LANG.to_string();
    };
    let Ok(guard) = lock.read() else {
        return FALLBACK_LANG.to_string();
    };

    let selected = uuid
        .and_then(|id| guard.player_langs.get(id))
        .map(String::as_str)
        .unwrap_or(guard.config.default_lang.as_str());

    let effective = if selected.eq_ignore_ascii_case("auto") {
        client_locale.unwrap_or(FALLBACK_LANG)
    } else {
        selected
    };

    if guard.bundles.contains_key(effective) {
        effective.to_string()
    } else {
        FALLBACK_LANG.to_string()
    }
}

pub fn current_player_setting(player: &Player) -> String {
    let uuid = player.get_id().to_string();
    let Some(lock) = STATE.get() else {
        return FALLBACK_LANG.to_string();
    };
    let Ok(guard) = lock.read() else {
        return FALLBACK_LANG.to_string();
    };
    guard
        .player_langs
        .get(&uuid)
        .cloned()
        .unwrap_or_else(|| guard.config.default_lang.clone())
}

pub fn set_player_lang(player: &Player, code: Option<&str>) {
    let uuid = player.get_id().to_string();
    let Some(lock) = STATE.get() else { return };
    if let Ok(mut guard) = lock.write() {
        match code {
            Some(c) => {
                guard.player_langs.insert(uuid, c.to_lowercase());
            }
            None => {
                guard.player_langs.remove(&uuid);
            }
        }
        save_player_langs(&guard);
    }
}

pub fn default_lang() -> String {
    let Some(lock) = STATE.get() else {
        return FALLBACK_LANG.to_string();
    };
    lock.read()
        .map_or_else(|_| FALLBACK_LANG.to_string(), |g| g.config.default_lang.clone())
}

pub fn set_default_lang(code: &str) {
    let Some(lock) = STATE.get() else { return };
    if let Ok(mut guard) = lock.write() {
        guard.config.default_lang = code.to_lowercase();
        save_config(&guard);
    }
}

pub fn tr(lang: &str, key: &str) -> String {
    let Some(lock) = STATE.get() else {
        return key.to_string();
    };
    let Ok(guard) = lock.read() else {
        return key.to_string();
    };

    if let Some(val) = guard.bundles.get(lang).and_then(|m| m.get(key)) {
        return val.clone();
    }
    if let Some(val) = guard.bundles.get(FALLBACK_LANG).and_then(|m| m.get(key)) {
        return val.clone();
    }
    key.to_string()
}

pub fn tr_args(lang: &str, key: &str, args: &[(&str, &str)]) -> String {
    let mut text = tr(lang, key);
    for (name, value) in args {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}