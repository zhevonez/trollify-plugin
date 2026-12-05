use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};

use pumpkin_plugin_api_v0_2::{Inventory, uuid::Uuid};

use crate::i18n::uuid_key;

#[derive(Clone)]
pub enum SessionKind {
    PlayerPicker {
        page: u8,
        targets: Vec<(Uuid, String)>,
        inv: Arc<Inventory>,
    },
    TrollTarget {
        target_uuid: Uuid,
        target_name: String,
        page: u8,
        inv: Arc<Inventory>,
    },
}

static SESSIONS: OnceLock<Mutex<HashMap<u128, SessionKind>>> = OnceLock::new();
static REOPENING: OnceLock<Mutex<HashSet<u128>>> = OnceLock::new();
static ACTIVE_SESSIONS: AtomicUsize = AtomicUsize::new(0);

fn map() -> &'static Mutex<HashMap<u128, SessionKind>> {
    SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn reopening_set() -> &'static Mutex<HashSet<u128>> {
    REOPENING.get_or_init(|| Mutex::new(HashSet::new()))
}

#[inline]
pub fn has_any() -> bool {
    ACTIVE_SESSIONS.load(Ordering::Relaxed) > 0
}

pub fn mark_reopening(caller_uuid: &Uuid) {
    if let Ok(mut guard) = reopening_set().lock() {
        guard.insert(uuid_key(caller_uuid));
    }
}

pub fn take_reopening(caller_uuid: &Uuid) -> bool {
    reopening_set()
        .lock()
        .ok()
        .is_some_and(|mut g| g.remove(&uuid_key(caller_uuid)))
}

pub fn set_session(caller_uuid: &Uuid, session: SessionKind) {
    if let Ok(mut guard) = map().lock() {
        guard.insert(uuid_key(caller_uuid), session);
        ACTIVE_SESSIONS.store(guard.len(), Ordering::Relaxed);
    }
}

pub fn set_troll_page(caller_uuid: &Uuid, new_page: u8) {
    if let Ok(mut guard) = map().lock()
        && let Some(SessionKind::TrollTarget { page, .. }) = guard.get_mut(&uuid_key(caller_uuid))
    {
        *page = new_page;
    }
}

pub fn set_picker_state(caller_uuid: &Uuid, new_page: u8, new_targets: Vec<(Uuid, String)>) {
    if let Ok(mut guard) = map().lock()
        && let Some(SessionKind::PlayerPicker { page, targets, .. }) =
            guard.get_mut(&uuid_key(caller_uuid))
    {
        *page = new_page;
        *targets = new_targets;
    }
}

pub fn get_session(caller_uuid: &Uuid) -> Option<SessionKind> {
    if !has_any() {
        return None;
    }
    map()
        .lock()
        .ok()
        .and_then(|guard| guard.get(&uuid_key(caller_uuid)).cloned())
}

pub fn clear_session(caller_uuid: &Uuid) {
    let key = uuid_key(caller_uuid);
    if let Ok(mut guard) = map().lock() {
        guard.remove(&key);
        ACTIVE_SESSIONS.store(guard.len(), Ordering::Relaxed);
    }
    if let Ok(mut r) = reopening_set().lock() {
        r.remove(&key);
    }
}