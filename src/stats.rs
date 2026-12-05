use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{Mutex, OnceLock},
};

use serde::{Deserialize, Serialize};
use tracing::warn;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NamedCount {
    pub name: String,
    pub count: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StatsData {
    pub total: u64,
    pub by_target: HashMap<String, NamedCount>,
    pub by_admin: HashMap<String, NamedCount>,
    pub by_action: HashMap<String, u64>,
}

struct StatsState {
    path: PathBuf,
    data: StatsData,
    dirty: bool,
}

static STATS: OnceLock<Mutex<StatsState>> = OnceLock::new();

pub fn init(data_folder: &str) {
    let path = PathBuf::from(data_folder).join("stats.json");
    let data = fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<StatsData>(&raw).ok())
        .unwrap_or_default();
    let _ = STATS.set(Mutex::new(StatsState {
        path,
        data,
        dirty: false,
    }));
}

pub fn record(
    admin_key: &str,
    admin_name: &str,
    target_uuid: &str,
    target_name: &str,
    action_slug: &str,
) {
    let Some(lock) = STATS.get() else { return };
    let Ok(mut guard) = lock.lock() else { return };

    guard.data.total += 1;

    let t = guard
        .data
        .by_target
        .entry(target_uuid.to_string())
        .or_default();
    t.name = target_name.to_string();
    t.count += 1;

    let a = guard
        .data
        .by_admin
        .entry(admin_key.to_string())
        .or_default();
    a.name = admin_name.to_string();
    a.count += 1;

    *guard
        .data
        .by_action
        .entry(action_slug.to_string())
        .or_insert(0) += 1;

    guard.dirty = true;
}

pub fn flush_if_dirty() {
    let Some(lock) = STATS.get() else { return };
    let Ok(mut guard) = lock.lock() else { return };
    if !guard.dirty {
        return;
    }
    if let Ok(json) = serde_json::to_string_pretty(&guard.data) {
        if let Err(err) = fs::write(&guard.path, json) {
            warn!("Failed to save stats.json: {err}");
        } else {
            guard.dirty = false;
        }
    }
}

pub fn snapshot() -> StatsData {
    STATS
        .get()
        .and_then(|lock| lock.lock().ok())
        .map_or_else(StatsData::default, |g| g.data.clone())
}