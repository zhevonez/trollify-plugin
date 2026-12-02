use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

use pumpkin_plugin_api_v0_2::{boss_bar::BossBar, common::BlockPos, uuid::Uuid};

#[derive(Debug, Clone, Default)]
pub struct PlayerToggles {
    pub sneak_spring: bool,
    pub chat_garble: bool,
    pub ghost_hide_others: bool,
    pub fake_diamond_blocks: Vec<BlockPos>,
}

impl PlayerToggles {
    fn is_empty(&self) -> bool {
        !self.sneak_spring
            && !self.chat_garble
            && !self.ghost_hide_others
            && self.fake_diamond_blocks.is_empty()
    }
}

static TOGGLES: OnceLock<Mutex<HashMap<String, PlayerToggles>>> = OnceLock::new();
static BOSSBARS: OnceLock<Mutex<HashMap<String, BossBar>>> = OnceLock::new();

fn toggles_map() -> &'static Mutex<HashMap<String, PlayerToggles>> {
    TOGGLES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn bossbars_map() -> &'static Mutex<HashMap<String, BossBar>> {
    BOSSBARS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn get(uuid: &Uuid) -> PlayerToggles {
    let key = uuid.to_string();
    toggles_map()
        .lock()
        .ok()
        .and_then(|g| g.get(&key).cloned())
        .unwrap_or_default()
}

pub fn update<R>(uuid: &Uuid, f: impl FnOnce(&mut PlayerToggles) -> R) -> Option<R> {
    let key = uuid.to_string();
    let mut guard = toggles_map().lock().ok()?;
    let entry = guard.entry(key.clone()).or_default();
    let res = f(entry);
    if entry.is_empty() {
        guard.remove(&key);
    }
    Some(res)
}

pub fn ghost_viewer_uuids() -> Vec<String> {
    toggles_map()
        .lock()
        .ok()
        .map(|g| {
            g.iter()
                .filter(|(_, t)| t.ghost_hide_others)
                .map(|(k, _)| k.clone())
                .collect()
        })
        .unwrap_or_default()
}

pub fn clear_all_for(uuid: &Uuid) -> Vec<BlockPos> {
    let key = uuid.to_string();
    toggles_map()
        .lock()
        .ok()
        .and_then(|mut g| g.remove(&key))
        .map_or_else(Vec::new, |t| t.fake_diamond_blocks)
}

pub fn has_bossbar(uuid: &Uuid) -> bool {
    let key = uuid.to_string();
    bossbars_map()
        .lock()
        .ok()
        .is_some_and(|g| g.contains_key(&key))
}

pub fn set_bossbar(uuid: &Uuid, bar: BossBar) -> Option<BossBar> {
    bossbars_map()
        .lock()
        .ok()
        .and_then(|mut g| g.insert(uuid.to_string(), bar))
}

pub fn take_bossbar(uuid: &Uuid) -> Option<BossBar> {
    bossbars_map()
        .lock()
        .ok()
        .and_then(|mut g| g.remove(&uuid.to_string()))
}

pub fn take_all_bossbars() -> Vec<BossBar> {
    bossbars_map()
        .lock()
        .ok()
        .map(|mut g| g.drain().map(|(_, b)| b).collect())
        .unwrap_or_default()
}