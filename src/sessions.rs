use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

use pumpkin_plugin_api_v0_2::uuid::Uuid;

#[derive(Debug, Clone)]
pub struct TrollSession {
    pub target_uuid: Uuid,
    pub target_name: String,
    pub page: u8,
}

static SESSIONS: OnceLock<Mutex<HashMap<String, TrollSession>>> = OnceLock::new();

fn map() -> &'static Mutex<HashMap<String, TrollSession>> {
    SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn set_session(caller_uuid: &Uuid, target_uuid: Uuid, target_name: String, page: u8) {
    if let Ok(mut guard) = map().lock() {
        guard.insert(
            caller_uuid.to_string(),
            TrollSession {
                target_uuid,
                target_name,
                page,
            },
        );
    }
}

pub fn get_session(caller_uuid: &Uuid) -> Option<TrollSession> {
    let key = caller_uuid.to_string();
    map()
        .lock()
        .ok()
        .and_then(|guard| guard.get(&key).cloned())
}

pub fn clear_session(caller_uuid: &Uuid) {
    let key = caller_uuid.to_string();
    if let Ok(mut guard) = map().lock() {
        guard.remove(&key);
    }
}