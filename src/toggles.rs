use std::{
    collections::{HashMap, HashSet},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};

use pumpkin_plugin_api_v0_2::{boss_bar::BossBar, common::BlockPos, uuid::Uuid};

use crate::i18n::uuid_key;

pub type Coord = (i32, i32, i32);

#[derive(Debug, Clone, Default)]
pub struct PlayerToggles {
    pub sneak_spring: bool,
    pub chat_garble: bool,
    pub ghost_hide_others: bool,
    pub fake_diamond_blocks: HashSet<Coord>,
    pub fake_lava_blocks: HashSet<Coord>,
    pub fake_sign_blocks: HashSet<Coord>,
}

impl PlayerToggles {
    fn is_empty(&self) -> bool {
        !self.sneak_spring
            && !self.chat_garble
            && !self.ghost_hide_others
            && self.fake_diamond_blocks.is_empty()
            && self.fake_lava_blocks.is_empty()
            && self.fake_sign_blocks.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct CameraEntry {
    pub world_name: String,
    pub bat_entity_id: u32,
}

static TOGGLES: OnceLock<Mutex<HashMap<u128, PlayerToggles>>> = OnceLock::new();
static BOSSBARS: OnceLock<Mutex<HashMap<u128, BossBar>>> = OnceLock::new();
static CAMERAS: OnceLock<Mutex<HashMap<u128, CameraEntry>>> = OnceLock::new();

static CNT_SNEAK: AtomicUsize = AtomicUsize::new(0);
static CNT_CHAT: AtomicUsize = AtomicUsize::new(0);
static CNT_GHOST: AtomicUsize = AtomicUsize::new(0);
static CNT_DIAMONDS: AtomicUsize = AtomicUsize::new(0);

fn toggles_map() -> &'static Mutex<HashMap<u128, PlayerToggles>> {
    TOGGLES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn bossbars_map() -> &'static Mutex<HashMap<u128, BossBar>> {
    BOSSBARS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cameras_map() -> &'static Mutex<HashMap<u128, CameraEntry>> {
    CAMERAS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn recount(guard: &HashMap<u128, PlayerToggles>) {
    let (mut sneak, mut chat, mut ghost, mut diam) = (0, 0, 0, 0);
    for t in guard.values() {
        if t.sneak_spring {
            sneak += 1;
        }
        if t.chat_garble {
            chat += 1;
        }
        if t.ghost_hide_others {
            ghost += 1;
        }
        if !t.fake_diamond_blocks.is_empty() {
            diam += 1;
        }
    }
    CNT_SNEAK.store(sneak, Ordering::Relaxed);
    CNT_CHAT.store(chat, Ordering::Relaxed);
    CNT_GHOST.store(ghost, Ordering::Relaxed);
    CNT_DIAMONDS.store(diam, Ordering::Relaxed);
}

#[inline]
pub fn is_sneak_spring(uuid: &Uuid) -> bool {
    if CNT_SNEAK.load(Ordering::Relaxed) == 0 {
        return false;
    }
    toggles_map()
        .lock()
        .ok()
        .and_then(|g| g.get(&uuid_key(uuid)).map(|t| t.sneak_spring))
        .unwrap_or(false)
}

#[inline]
pub fn is_chat_garble(uuid: &Uuid) -> bool {
    if CNT_CHAT.load(Ordering::Relaxed) == 0 {
        return false;
    }
    toggles_map()
        .lock()
        .ok()
        .and_then(|g| g.get(&uuid_key(uuid)).map(|t| t.chat_garble))
        .unwrap_or(false)
}

#[inline]
pub fn has_any_ghost() -> bool {
    CNT_GHOST.load(Ordering::Relaxed) > 0
}

#[inline]
pub fn has_any_diamonds() -> bool {
    CNT_DIAMONDS.load(Ordering::Relaxed) > 0
}

pub fn get(uuid: &Uuid) -> PlayerToggles {
    toggles_map()
        .lock()
        .ok()
        .and_then(|g| g.get(&uuid_key(uuid)).cloned())
        .unwrap_or_default()
}

pub fn update<R>(uuid: &Uuid, f: impl FnOnce(&mut PlayerToggles) -> R) -> Option<R> {
    let key = uuid_key(uuid);
    let mut guard = toggles_map().lock().ok()?;
    let entry = guard.entry(key).or_default();
    let res = f(entry);
    if entry.is_empty() {
        guard.remove(&key);
    }
    recount(&guard);
    Some(res)
}

pub fn try_break_fake_diamond(uuid: &Uuid, pos: BlockPos) -> bool {
    if !has_any_diamonds() {
        return false;
    }
    update(uuid, |t| t.fake_diamond_blocks.remove(&(pos.x, pos.y, pos.z))).unwrap_or(false)
}

pub fn ghost_viewer_keys() -> Vec<u128> {
    if !has_any_ghost() {
        return Vec::new();
    }
    toggles_map()
        .lock()
        .ok()
        .map(|g| {
            g.iter()
                .filter(|(_, t)| t.ghost_hide_others)
                .map(|(k, _)| *k)
                .collect()
        })
        .unwrap_or_default()
}

pub fn clear_all_for(uuid: &Uuid) -> Vec<BlockPos> {
    let key = uuid_key(uuid);
    let mut guard = match toggles_map().lock() {
        Ok(g) => g,
        Err(_) => return Vec::new(),
    };
    let Some(t) = guard.remove(&key) else {
        return Vec::new();
    };
    recount(&guard);
    t.fake_diamond_blocks
        .into_iter()
        .chain(t.fake_lava_blocks)
        .chain(t.fake_sign_blocks)
        .map(|(x, y, z)| BlockPos { x, y, z })
        .collect()
}

pub fn drain_all_toggled_uuids() -> Vec<u128> {
    toggles_map()
        .lock()
        .ok()
        .map(|g| g.keys().copied().collect())
        .unwrap_or_default()
}

pub fn has_bossbar(uuid: &Uuid) -> bool {
    bossbars_map()
        .lock()
        .ok()
        .is_some_and(|g| g.contains_key(&uuid_key(uuid)))
}

pub fn set_bossbar(uuid: &Uuid, bar: BossBar) -> Option<BossBar> {
    bossbars_map()
        .lock()
        .ok()
        .and_then(|mut g| g.insert(uuid_key(uuid), bar))
}

pub fn take_bossbar(uuid: &Uuid) -> Option<BossBar> {
    bossbars_map()
        .lock()
        .ok()
        .and_then(|mut g| g.remove(&uuid_key(uuid)))
}

pub fn take_all_bossbars() -> Vec<BossBar> {
    bossbars_map()
        .lock()
        .ok()
        .map(|mut g| g.drain().map(|(_, b)| b).collect())
        .unwrap_or_default()
}

pub fn set_camera(uuid: &Uuid, entry: CameraEntry) -> Option<CameraEntry> {
    cameras_map()
        .lock()
        .ok()
        .and_then(|mut g| g.insert(uuid_key(uuid), entry))
}

pub fn take_camera(uuid: &Uuid) -> Option<CameraEntry> {
    cameras_map()
        .lock()
        .ok()
        .and_then(|mut g| g.remove(&uuid_key(uuid)))
}

pub fn take_all_cameras() -> Vec<(u128, CameraEntry)> {
    cameras_map()
        .lock()
        .ok()
        .map(|mut g| g.drain().collect())
        .unwrap_or_default()
}