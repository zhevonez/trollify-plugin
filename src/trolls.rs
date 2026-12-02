use std::{
    collections::HashMap,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use pumpkin_plugin_api_v0_2::{
    ItemStack, Player, TextComponent,
    common::{BlockPos, NamedColor},
    host::{
        sounds::SoundCategory,
        status_effect::{StatusEffectInstance, StatusEffectType},
    },
    java_dialog::{
        Action, ActionButton, AfterAction, CustomClickAction, Dialog, DialogBody, DialogType,
    },
    player::{PlayerWeather, ProjectileType},
    scheduler,
    uuid::Uuid,
    world::{self, EquipmentSlot},
};

use crate::{i18n, text};

pub const DIALOG_PRANK_ID: &str = "trollify:anticheat_prank";

static CURSES: OnceLock<Mutex<HashMap<String, CurseEntry>>> = OnceLock::new();
static RNG_COUNTER: AtomicU64 = AtomicU64::new(1);

struct CurseEntry {
    task_id: u32,
    remaining_ticks: u8,
}

fn curses_map() -> &'static Mutex<HashMap<String, CurseEntry>> {
    CURSES.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn is_cursed(uuid: &Uuid) -> bool {
    let key = uuid.to_string();
    curses_map()
        .lock()
        .ok()
        .is_some_and(|g| g.contains_key(&key))
}

pub fn cancel_curse(uuid: &Uuid) {
    let key = uuid.to_string();
    let task_id = curses_map()
        .lock()
        .ok()
        .and_then(|mut g| g.remove(&key).map(|e| e.task_id));
    if let Some(id) = task_id {
        scheduler::cancel_task(id);
    }
}

pub fn cancel_all_curses() {
    let ids: Vec<u32> = curses_map()
        .lock()
        .ok()
        .map(|mut g| g.drain().map(|(_, e)| e.task_id).collect())
        .unwrap_or_default();
    for id in ids {
        scheduler::cancel_task(id);
    }
}

fn next_rand(modulo: usize) -> usize {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos() as u64);
    let seq = RNG_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mixed = nanos ^ seq.wrapping_mul(6_364_136_223_846_793_005);
    (mixed as usize) % modulo.max(1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrollAction {
    // Физика
    Launch,
    Slap,
    ToggleFreeze,
    Levitate,
    Spin180,
    Barrage,
    // Иллюзии
    FakeLava,
    Apocalypse,
    PumpkinHelmet,
    FakeCreeper,
    Screamer,
    FakeLightning,
    // Хаос
    Dizzy,
    DropItem,
    ToggleCurse,
    FakeDialog,
    SpookySound,
    // Сброс
    Cleanse,
}

impl TrollAction {
    pub const fn from_slot(slot: i16) -> Option<Self> {
        match slot {
            11 => Some(Self::Launch),
            12 => Some(Self::Slap),
            13 => Some(Self::ToggleFreeze),
            14 => Some(Self::Levitate),
            15 => Some(Self::Spin180),
            16 => Some(Self::Barrage),

            20 => Some(Self::FakeLava),
            21 => Some(Self::Apocalypse),
            22 => Some(Self::PumpkinHelmet),
            23 => Some(Self::FakeCreeper),
            24 => Some(Self::Screamer),
            25 => Some(Self::FakeLightning),

            29 => Some(Self::Dizzy),
            30 => Some(Self::DropItem),
            31 => Some(Self::ToggleCurse),
            32 => Some(Self::FakeDialog),
            33 => Some(Self::SpookySound),

            47 => Some(Self::Cleanse),
            _ => None,
        }
    }

    pub const fn title_key(self) -> &'static str {
        match self {
            Self::Launch => "troll.launch.name",
            Self::Slap => "troll.slap.name",
            Self::ToggleFreeze => "troll.freeze.name",
            Self::Levitate => "troll.levitate.name",
            Self::Spin180 => "troll.spin.name",
            Self::Barrage => "troll.barrage.name",
            Self::FakeLava => "troll.lava.name",
            Self::Apocalypse => "troll.apocalypse.name",
            Self::PumpkinHelmet => "troll.pumpkin.name",
            Self::FakeCreeper => "troll.creeper.name",
            Self::Screamer => "troll.screamer.name",
            Self::FakeLightning => "troll.lightning.name",
            Self::Dizzy => "troll.dizzy.name",
            Self::DropItem => "troll.drop.name",
            Self::ToggleCurse => "troll.curse.name",
            Self::FakeDialog => "troll.dialog.name",
            Self::SpookySound => "troll.sound.name",
            Self::Cleanse => "gui.cleanse.name",
        }
    }
}

pub async fn execute(action: TrollAction, caller: &Player, target: &Player, caller_lang: &str) {
    let target_name = target.get_name();
    let target_lang = i18n::resolve_player_lang(target);

    match action {
        TrollAction::Launch => {
            target.set_velocity((0.0, 1.8, 0.0));
            target.play_custom_sound(
                "minecraft:entity.wind_charge.wind_burst",
                SoundCategory::Players,
                1.0,
                1.0,
            );
            notify_done(caller, caller_lang, action, &target_name);
        }
        TrollAction::Slap => {
            target.send_hurt_animation(90.0);
            target.apply_knockback(0.65, 1.0, 0.4);
            target.play_custom_sound(
                "minecraft:entity.player.hurt",
                SoundCategory::Players,
                1.0,
                1.0,
            );
            notify_done(caller, caller_lang, action, &target_name);
        }
        TrollAction::ToggleFreeze => {
            let locked = !target.is_movement_locked();
            target.set_movement_locked(locked);
            target.set_freeze_ticks(if locked { 200 } else { 0 });
            if locked {
                target.play_custom_sound(
                    "minecraft:block.powder_snow.fall",
                    SoundCategory::Blocks,
                    1.0,
                    0.8,
                );
            }
            let key = if locked {
                "troll.freeze.on"
            } else {
                "troll.freeze.off"
            };
            caller.send_system_message(
                text::success(&i18n::tr_args(caller_lang, key, &[("player", &target_name)])),
                false,
            );
        }
        TrollAction::Levitate => {
            target
                .add_effect(StatusEffectInstance {
                    effect_type: StatusEffectType::Levitation,
                    duration: 80,
                    amplifier: 2,
                    ambient: false,
                    show_particles: true,
                    show_icon: false,
                })
                .await;
            notify_done(caller, caller_lang, action, &target_name);
        }
        TrollAction::Spin180 => {
            spin_180(target);
            target.play_custom_sound(
                "minecraft:entity.enderman.teleport",
                SoundCategory::Players,
                0.8,
                1.2,
            );
            notify_done(caller, caller_lang, action, &target_name);
        }
        TrollAction::Barrage => {
            for i in 0..4 {
                let kind = if i % 2 == 0 {
                    ProjectileType::Snowball
                } else {
                    ProjectileType::Egg
                };
                target.launch_projectile(kind);
            }
            target.play_custom_sound(
                "minecraft:entity.snowball.throw",
                SoundCategory::Players,
                1.0,
                0.9,
            );
            notify_done(caller, caller_lang, action, &target_name);
        }
        TrollAction::FakeLava => {
            if let Some(lava_block) = world::get_block_by_name("minecraft:lava") {
                let lava_id = lava_block.default_state_id;
                let pos = target.get_position();
                let bx = pos.0.floor() as i32;
                let by = pos.1.floor() as i32 - 1;
                let bz = pos.2.floor() as i32;

                let mut changed = Vec::with_capacity(9);
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        let bpos = BlockPos {
                            x: bx + dx,
                            y: by,
                            z: bz + dz,
                        };
                        target.send_block_change(bpos, lava_id);
                        changed.push(bpos);
                    }
                }
                target.play_custom_sound(
                    "minecraft:block.lava.ambient",
                    SoundCategory::Blocks,
                    1.0,
                    1.0,
                );

                let target_uuid = target.get_id();
                scheduler::schedule_delayed_task(80, move |server| async move {
                    if let Some(p) = server.get_player_by_uuid(target_uuid) {
                        for bpos in changed {
                            p.reset_block_change(bpos);
                        }
                    }
                });
            }
            notify_done(caller, caller_lang, action, &target_name);
        }
        TrollAction::Apocalypse => {
            let active = target.get_player_weather().is_some() || target.get_player_time().is_some();
            if active {
                target.reset_player_weather();
                target.reset_player_time();
            } else {
                target.set_player_time(18000, false);
                target.set_player_weather(PlayerWeather::Downfall);
                target.play_custom_sound(
                    "minecraft:entity.lightning_bolt.thunder",
                    SoundCategory::Weather,
                    1.0,
                    0.85,
                );
                let w = target.get_world();
                w.strike_lightning(target.get_position(), true).await;
            }
            let key = if active {
                "troll.apocalypse.off"
            } else {
                "troll.apocalypse.on"
            };
            caller.send_system_message(
                text::success(&i18n::tr_args(caller_lang, key, &[("player", &target_name)])),
                false,
            );
        }
        TrollAction::PumpkinHelmet => {
            let entity_id = target.as_entity().get_id();
            let pumpkin = ItemStack::new("minecraft:carved_pumpkin", 1);
            target
                .send_equipment_change(entity_id, EquipmentSlot::Head, Some(pumpkin))
                .await;
            target.play_custom_sound(
                "minecraft:entity.enderman.scream",
                SoundCategory::Hostile,
                0.7,
                1.1,
            );

            let target_uuid = target.get_id();
            scheduler::schedule_delayed_task(100, move |server| async move {
                if let Some(p) = server.get_player_by_uuid(target_uuid) {
                    let real_helmet = p
                        .as_entity()
                        .as_living()
                        .and_then(|living| living.get_equipment(EquipmentSlot::Head));
                    p.send_equipment_change(entity_id, EquipmentSlot::Head, real_helmet)
                        .await;
                }
            });
            notify_done(caller, caller_lang, action, &target_name);
        }
        TrollAction::FakeCreeper => {
            target.play_custom_sound(
                "minecraft:entity.creeper.primed",
                SoundCategory::Hostile,
                1.0,
                1.0,
            );
            let msg = TextComponent::text(&i18n::tr(&target_lang, "troll.creeper.victim"))
                .color_named(NamedColor::Green)
                .bold(true);
            target.show_actionbar(msg);
            notify_done(caller, caller_lang, action, &target_name);
        }
        TrollAction::Screamer => {
            target.send_title_animation(5, 40, 10);
            let title = TextComponent::text(&i18n::tr(&target_lang, "troll.screamer.title"))
                .color_named(NamedColor::DarkRed)
                .bold(true);
            let subtitle = TextComponent::text(&i18n::tr(&target_lang, "troll.screamer.subtitle"))
                .color_named(NamedColor::Red);
            target.show_title(title);
            target.show_subtitle(subtitle);
            target.play_custom_sound(
                "minecraft:entity.elder_guardian.curse",
                SoundCategory::Hostile,
                1.0,
                0.7,
            );
            notify_done(caller, caller_lang, action, &target_name);
        }
        TrollAction::FakeLightning => {
            let w = target.get_world();
            w.strike_lightning(target.get_position(), true).await;
            notify_done(caller, caller_lang, action, &target_name);
        }
        TrollAction::Dizzy => {
            target
                .add_effect(StatusEffectInstance {
                    effect_type: StatusEffectType::Blindness,
                    duration: 100,
                    amplifier: 0,
                    ambient: false,
                    show_particles: false,
                    show_icon: false,
                })
                .await;
            target
                .add_effect(StatusEffectInstance {
                    effect_type: StatusEffectType::Nausea,
                    duration: 140,
                    amplifier: 1,
                    ambient: false,
                    show_particles: false,
                    show_icon: false,
                })
                .await;
            notify_done(caller, caller_lang, action, &target_name);
        }
        TrollAction::DropItem => {
            target.drop_held_item(false).await;
            notify_done(caller, caller_lang, action, &target_name);
        }
        TrollAction::ToggleCurse => {
            let target_uuid = target.get_id();
            if is_cursed(&target_uuid) {
                cancel_curse(&target_uuid);
                caller.send_system_message(
                    text::success(&i18n::tr_args(
                        caller_lang,
                        "troll.curse.off",
                        &[("player", &target_name)],
                    )),
                    false,
                );
            } else {
                start_curse(target_uuid);
                caller.send_system_message(
                    text::success(&i18n::tr_args(
                        caller_lang,
                        "troll.curse.on",
                        &[("player", &target_name)],
                    )),
                    false,
                );
            }
        }
        TrollAction::FakeDialog => {
            if let Some(java) = target.as_java() {
                let dialog = Dialog {
                    title: TextComponent::text(&i18n::tr(&target_lang, "troll.dialog.title"))
                        .color_named(NamedColor::Red)
                        .bold(true),
                    type_: DialogType::MultiAction,
                    body: vec![DialogBody::PlainMessage(
                        TextComponent::text(&i18n::tr(&target_lang, "troll.dialog.body"))
                            .color_named(NamedColor::Gray),
                    )],
                    inputs: vec![],
                    buttons: vec![ActionButton {
                        text: TextComponent::text(&i18n::tr(&target_lang, "troll.dialog.button"))
                            .color_named(NamedColor::Yellow)
                            .bold(true),
                        tooltip: Some(
                            TextComponent::text(&i18n::tr(&target_lang, "troll.dialog.tooltip"))
                                .color_named(NamedColor::Gray),
                        ),
                        width: Some(200),
                        action: Action::CustomClick(CustomClickAction {
                            id: DIALOG_PRANK_ID.to_string(),
                            payload: None,
                        }),
                    }],
                    links: vec![],
                    after_action: Some(AfterAction::Pop),
                    can_close_with_escape: true,
                    external_title: None,
                };
                java.show_dialog(dialog).await;
                notify_done(caller, caller_lang, action, &target_name);
            } else {
                target.send_system_message(
                    text::error(&i18n::tr(&target_lang, "troll.dialog.body")),
                    false,
                );
                caller.send_system_message(
                    text::info(&i18n::tr_args(
                        caller_lang,
                        "troll.dialog.no_java",
                        &[("player", &target_name)],
                    )),
                    false,
                );
            }
        }
        TrollAction::SpookySound => {
            play_random_spooky(target);
            notify_done(caller, caller_lang, action, &target_name);
        }
        TrollAction::Cleanse => {
            target.clear_effects();
            target.set_movement_locked(false);
            target.set_freeze_ticks(0);
            target.reset_player_weather();
            target.reset_player_time();
            cancel_curse(&target.get_id());

            let entity_id = target.as_entity().get_id();
            let real_helmet = target
                .as_entity()
                .as_living()
                .and_then(|living| living.get_equipment(EquipmentSlot::Head));
            target
                .send_equipment_change(entity_id, EquipmentSlot::Head, real_helmet)
                .await;

            caller.send_system_message(
                text::success(&i18n::tr_args(
                    caller_lang,
                    "troll.cleanse.done",
                    &[("player", &target_name)],
                )),
                false,
            );
        }
    }
}

fn spin_180(target: &Player) {
    let pos = target.get_position();
    let yaw_rad = target.get_yaw().to_radians() as f64;
    let behind = (
        pos.0 + yaw_rad.sin() * 5.0,
        pos.1 + 1.6,
        pos.2 - yaw_rad.cos() * 5.0,
    );
    target.look_at(behind);
}

fn play_random_spooky(target: &Player) {
    const SOUNDS: &[(&str, SoundCategory, f32)] = &[
        ("minecraft:ambient.cave", SoundCategory::Ambient, 0.9),
        ("minecraft:entity.ghast.scream", SoundCategory::Hostile, 0.8),
        ("minecraft:entity.warden.heartbeat", SoundCategory::Hostile, 0.8),
        ("minecraft:entity.enderman.stare", SoundCategory::Hostile, 1.0),
        ("minecraft:entity.witch.ambient", SoundCategory::Hostile, 0.9),
    ];
    let (id, cat, pitch) = SOUNDS[next_rand(SOUNDS.len())];
    target.play_custom_sound(id, cat, 1.0, pitch);
}

fn start_curse(target_uuid: Uuid) {
    let key = target_uuid.to_string();
    let task_uuid = target_uuid;
    let key_clone = key.clone();

    // Каждые 200 тиков (10 сек), 6 раз подряд = 60 секунд
    let task_id = scheduler::schedule_repeating_task(100, 200, move |server| {
        let key_inner = key_clone.clone();
        async move {
            let Some(target) = server.get_player_by_uuid(task_uuid) else {
                cancel_curse(&task_uuid);
                return;
            };

            let finish_id = {
                let Ok(mut guard) = curses_map().lock() else {
                    return;
                };
                let Some(entry) = guard.get_mut(&key_inner) else {
                    return;
                };
                if entry.remaining_ticks == 0 {
                    let id = entry.task_id;
                    guard.remove(&key_inner);
                    Some(id)
                } else {
                    entry.remaining_ticks -= 1;
                    None
                }
            };

            if let Some(id) = finish_id {
                scheduler::cancel_task(id);
                return;
            }

            match next_rand(4) {
                0 => play_random_spooky(&target),
                1 => {
                    target.set_velocity((0.0, 0.42, 0.0));
                    target.play_custom_sound(
                        "minecraft:entity.slime.jump",
                        SoundCategory::Players,
                        0.7,
                        1.4,
                    );
                }
                2 => target.send_hurt_animation(45.0),
                _ => spin_180(&target),
            }
        }
    });

    if let Ok(mut guard) = curses_map().lock() {
        guard.insert(
            key,
            CurseEntry {
                task_id,
                remaining_ticks: 6,
            },
        );
    }
}

fn notify_done(caller: &Player, caller_lang: &str, action: TrollAction, target_name: &str) {
    let action_name = i18n::tr(caller_lang, action.title_key());
    let msg = i18n::tr_args(
        caller_lang,
        "troll.done",
        &[("action", &action_name), ("player", target_name)],
    );
    caller.send_system_message(text::success(&msg), false);
}