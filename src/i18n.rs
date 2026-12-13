use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::{OnceLock, RwLock},
};

use pumpkin_plugin_api_v0_2::{Player, command::CommandSender, uuid::Uuid};
use tracing::warn;

use crate::config;

const EMBEDDED_LANGS: &[(&str, &str)] = &[
    ("en_us", include_str!("../lang/en_us.json")),
    ("ru_ru", include_str!("../lang/ru_ru.json")),
    ("de_de", include_str!("../lang/de_de.json")),
    ("es_es", include_str!("../lang/es_es.json")),
    ("zh_cn", include_str!("../lang/zh_cn.json")),
];
const FALLBACK_LANG: &str = "en_us";

#[inline]
pub const fn uuid_key(u: &Uuid) -> u128 {
    ((u.high as u128) << 64) | (u.low as u128)
}

struct I18nState {
    data_folder: PathBuf,
    player_langs_fast: HashMap<u128, String>,
    player_langs_disk: HashMap<String, String>,
    bundles: HashMap<String, HashMap<String, String>>,
}

static STATE: OnceLock<RwLock<I18nState>> = OnceLock::new();

struct LoadedI18n {
    bundles: HashMap<String, HashMap<String, String>>,
    fast_langs: HashMap<u128, String>,
    disk_langs: HashMap<String, String>,
}

pub fn init(data_folder: &str) {
    let data_path = PathBuf::from(data_folder);
    let loaded = load_all(&data_path);
    let _ = STATE.set(RwLock::new(I18nState {
        data_folder: data_path,
        player_langs_fast: loaded.fast_langs,
        player_langs_disk: loaded.disk_langs,
        bundles: loaded.bundles,
    }));
}

pub fn reload() {
    let Some(lock) = STATE.get() else { return };
    let data_path = {
        let Ok(guard) = lock.read() else { return };
        guard.data_folder.clone()
    };
    let loaded = load_all(&data_path);
    if let Ok(mut guard) = lock.write() {
        guard.bundles = loaded.bundles;
        guard.player_langs_fast = loaded.fast_langs;
        guard.player_langs_disk = loaded.disk_langs;
    }
}

fn load_all(data_path: &Path) -> LoadedI18n {
    let mut bundles = HashMap::new();
    let mut parsed_defaults = Vec::with_capacity(EMBEDDED_LANGS.len());

    for &(code, content) in EMBEDDED_LANGS {
        let map: HashMap<String, String> = serde_json::from_str(content).unwrap_or_default();
        bundles.insert(code.to_string(), map.clone());
        parsed_defaults.push((code, content, map));
    }

    let lang_dir = data_path.join("lang");
    if let Err(err) = fs::create_dir_all(&lang_dir) {
        warn!("Cannot create data/lang folder (fs.write.data missing?): {err}");
    } else {
        for (code, content, map) in &parsed_defaults {
            migrate_builtin_lang(&lang_dir.join(format!("{code}.json")), map, content);
        }
        load_disk_bundles(&lang_dir, &mut bundles);
    }

    let disk_langs = load_player_langs(data_path);
    let mut fast_langs = HashMap::with_capacity(disk_langs.len());
    for (uuid_str, code) in &disk_langs {
        if let Some(u) = pumpkin_plugin_api_v0_2::uuid::parse(uuid_str) {
            fast_langs.insert(uuid_key(&u), code.clone());
        }
    }

    LoadedI18n {
        bundles,
        fast_langs,
        disk_langs,
    }
}

fn migrate_builtin_lang(path: &Path, builtin: &HashMap<String, String>, raw_default: &str) {
    if !path.exists() {
        let _ = fs::write(path, raw_default);
        return;
    }
    let Ok(raw) = fs::read_to_string(path) else {
        return;
    };
    let Ok(mut disk_map) = serde_json::from_str::<BTreeMap<String, String>>(&raw) else {
        return;
    };

    let mut changed = false;
    for (k, v) in builtin {
        if !disk_map.contains_key(k) {
            disk_map.insert(k.clone(), v.clone());
            changed = true;
        }
    }
    if changed && let Ok(pretty) = serde_json::to_string_pretty(&disk_map) {
        let _ = fs::write(path, pretty);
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
            let entry = bundles.entry(lang_code).or_default();
            for (k, v) in parsed {
                entry.insert(k, v);
            }
        }
    }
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

fn save_player_langs(state: &I18nState) {
    let path = state.data_folder.join("player_langs.json");
    if let Ok(json) = serde_json::to_string_pretty(&state.player_langs_disk)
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
    STATE.get().is_some_and(|lock| {
        lock.read()
            .is_ok_and(|g| g.bundles.contains_key(&normalized))
    })
}

pub fn resolve_player_lang(player: &Player) -> String {
    let key = uuid_key(&player.get_id());
    let client_locale = player.get_locale().to_lowercase();
    resolve_internal(Some(key), Some(&client_locale))
}

pub fn resolve_sender_lang(sender: &CommandSender) -> String {
    if let Some(player) = sender.as_player() {
        resolve_player_lang(&player)
    } else {
        resolve_internal(None, None)
    }
}

fn resolve_internal(key: Option<u128>, client_locale: Option<&str>) -> String {
    let def_lang = config::default_lang();
    let Some(lock) = STATE.get() else {
        return FALLBACK_LANG.to_string();
    };
    let Ok(guard) = lock.read() else {
        return FALLBACK_LANG.to_string();
    };

    let selected = key
        .and_then(|k| guard.player_langs_fast.get(&k))
        .map(String::as_str)
        .unwrap_or(def_lang.as_str());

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
    let key = uuid_key(&player.get_id());
    let Some(lock) = STATE.get() else {
        return config::default_lang();
    };
    let Ok(guard) = lock.read() else {
        return config::default_lang();
    };
    guard
        .player_langs_fast
        .get(&key)
        .cloned()
        .unwrap_or_else(config::default_lang)
}

pub fn set_player_lang(player: &Player, code: Option<&str>) {
    let uuid = player.get_id();
    let fast_key = uuid_key(&uuid);
    let disk_key = uuid.to_string();

    let Some(lock) = STATE.get() else { return };
    if let Ok(mut guard) = lock.write() {
        match code {
            Some(c) => {
                let lower = c.to_lowercase();
                guard.player_langs_fast.insert(fast_key, lower.clone());
                guard.player_langs_disk.insert(disk_key, lower);
            }
            None => {
                guard.player_langs_fast.remove(&fast_key);
                guard.player_langs_disk.remove(&disk_key);
            }
        }
        save_player_langs(&guard);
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