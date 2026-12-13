use std::{
    collections::HashMap,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use pumpkin_plugin_api_v0_2::{
    EntityType, ItemStack, JavaMinecraftVersion, Player, Server, TextComponent,
    boss_bar::{BossBar, BossBarColor, BossBarDivision, BossBarMetadata},
    command::CommandSender,
    common::{BlockPos, NamedColor},
    host::{
        sounds::SoundCategory,
        status_effect::{StatusEffectInstance, StatusEffectType},
    },
    player::{ClientGameEvent, PlayerWeather, ProjectileType},
    scheduler,
    uuid::Uuid,
    world::{self, EquipmentSlot},
};

use crate::{config, i18n, nbt_wire, stats, text, toggles};

pub const DIALOG_PRANK_ID: &str = "trollify:anticheat_prank";

static CURSES: OnceLock<Mutex<HashMap<u128, CurseEntry>>> = OnceLock::new();
static RNG_COUNTER: AtomicU64 = AtomicU64::new(1);

struct CurseEntry {
    task_id: u32,
    remaining_triggers: u8,
}

fn curses_map() -> &'static Mutex<HashMap<u128, CurseEntry>> {
    CURSES.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn is_cursed(uuid: &Uuid) -> bool {
    curses_map()
        .lock()
        .ok()
        .is_some_and(|g| g.contains_key(&i18n::uuid_key(uuid)))
}

pub fn cancel_curse(uuid: &Uuid) {
    let key = i18n::uuid_key(uuid);
    let task_id = curses_map()
        .lock()
        .ok()
        .and_then(|mut g| g.remove(&key).map(|e| e.task_id));
    if let Some(id) = task_id {
        scheduler::cancel_task(id);
    }
}

pub fn remove_camera_bat(server: &Server, uuid: &Uuid) {
    if let Some(cam) = toggles::take_camera(uuid)
        && let Some(w) = server.get_world_by_name(&cam.world_name)
        && let Some(entity) = w.get_entity_by_id(cam.bat_entity_id as i32)
    {
        entity.remove();
    }
}

pub async fn cleanup_on_unload(server: &Server) {
    let ids: Vec<u32> = curses_map()
        .lock()
        .ok()
        .map(|mut g| g.drain().map(|(_, e)| e.task_id).collect())
        .unwrap_or_default();
    for id in ids {
        scheduler::cancel_task(id);
    }

    for (_, cam) in toggles::take_all_cameras() {
        if let Some(w) = server.get_world_by_name(&cam.world_name)
            && let Some(entity) = w.get_entity_by_id(cam.bat_entity_id as i32)
        {
            entity.remove();
        }
    }

    for bar in toggles::take_all_bossbars() {
        bar.remove_all().await;
    }

    let toggled_keys = toggles::drain_all_toggled_uuids();
    let all_players = server.get_all_players();

    for p in all_players {
        let pid = p.get_id();
        let pkey = i18n::uuid_key(&pid);

        p.reset_camera();
        p.as_entity().set_fire_ticks(-1);
        p.as_entity().set_visual_fire(false);
        if p.is_movement_locked() {
            p.set_movement_locked(false);
            p.set_freeze_ticks(0);
        }
        if p.get_player_weather().is_some() {
            p.reset_player_weather();
        }
        if p.get_player_time().is_some() {
            p.reset_player_time();
        }
        p.clear_post_effects().await;

        if toggled_keys.contains(&pkey) {
            for bpos in toggles::clear_all_for(&pid) {
                p.reset_block_change(bpos);
            }
            for other in server.get_all_players() {
                if i18n::uuid_key(&other.get_id()) != pkey {
                    p.show_player(other);
                }
            }
        }
    }

    stats::flush_if_dirty();
}

pub fn next_rand(modulo: usize) -> usize {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos() as u64);
    let seq = RNG_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mixed = nanos ^ seq.wrapping_mul(6_364_136_223_846_793_005);
    (mixed as usize) % modulo.max(1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Instant,
    Toggle,
    Shader,
    Utility,
}

pub struct ActionMeta {
    pub slug: &'static str,
    pub page: u8,
    pub slot: u32,
    pub item_id: &'static str,
    pub color: NamedColor,
    pub title_key: &'static str,
    pub lore_key: &'static str,
    pub kind: ActionKind,
    pub refreshes_gui: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrollAction {
    Launch,
    Slap,
    ToggleFreeze,
    Levitate,
    Spin180,
    Barrage,
    FakeLava,
    Apocalypse,
    PumpkinHelmet,
    FakeCreeper,
    Screamer,
    FakeLightning,
    ShaderCreeper,
    ShaderSpider,
    ShaderInvert,
    ShaderBlur,
    ShaderClear,
    ToggleSneakSpring,
    ToggleChatGarble,
    FakeDiamonds,
    ToggleGhost,
    HijackCamera,
    ToggleBossBar,
    ToggleCurse,
    FakeDialog,
    DropItem,
    Dizzy,
    SpookySound,
    VisualFire,
    FakeDemo,
    FakeCredits,
    SignTrap,
    Cleanse,
}

impl TrollAction {
    pub const ALL: &'static [Self] = &[
        Self::Launch,
        Self::Slap,
        Self::ToggleFreeze,
        Self::Levitate,
        Self::Spin180,
        Self::Barrage,
        Self::FakeLava,
        Self::Apocalypse,
        Self::PumpkinHelmet,
        Self::FakeCreeper,
        Self::Screamer,
        Self::FakeLightning,
        Self::ShaderCreeper,
        Self::ShaderSpider,
        Self::ShaderInvert,
        Self::ShaderBlur,
        Self::ShaderClear,
        Self::ToggleSneakSpring,
        Self::ToggleChatGarble,
        Self::FakeDiamonds,
        Self::ToggleGhost,
        Self::HijackCamera,
        Self::ToggleBossBar,
        Self::ToggleCurse,
        Self::FakeDialog,
        Self::DropItem,
        Self::Dizzy,
        Self::SpookySound,
        Self::VisualFire,
        Self::FakeDemo,
        Self::FakeCredits,
        Self::SignTrap,
        Self::Cleanse,
    ];

    const RANDOM_POOL: &'static [Self] = &[
        Self::Launch,
        Self::Slap,
        Self::Levitate,
        Self::Spin180,
        Self::Barrage,
        Self::FakeLava,
        Self::PumpkinHelmet,
        Self::FakeCreeper,
        Self::Screamer,
        Self::FakeLightning,
        Self::Dizzy,
        Self::DropItem,
        Self::SpookySound,
        Self::VisualFire,
        Self::FakeDemo,
        Self::FakeCredits,
        Self::SignTrap,
    ];

    pub fn pick_random() -> Self {
        Self::RANDOM_POOL[next_rand(Self::RANDOM_POOL.len())]
    }

    pub const fn meta(self) -> ActionMeta {
        match self {
            Self::Launch => ActionMeta {
                slug: "launch", page: 0, slot: 11, item_id: "minecraft:feather",
                color: NamedColor::Aqua, title_key: "troll.launch.name", lore_key: "troll.launch.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::Slap => ActionMeta {
                slug: "slap", page: 0, slot: 12, item_id: "minecraft:slime_ball",
                color: NamedColor::Red, title_key: "troll.slap.name", lore_key: "troll.slap.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::ToggleFreeze => ActionMeta {
                slug: "freeze", page: 0, slot: 13, item_id: "minecraft:packed_ice",
                color: NamedColor::Blue, title_key: "troll.freeze.name", lore_key: "troll.freeze.lore",
                kind: ActionKind::Toggle, refreshes_gui: true,
            },
            Self::Levitate => ActionMeta {
                slug: "levitate", page: 0, slot: 14, item_id: "minecraft:shulker_shell",
                color: NamedColor::LightPurple, title_key: "troll.levitate.name", lore_key: "troll.levitate.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::Spin180 => ActionMeta {
                slug: "spin", page: 0, slot: 15, item_id: "minecraft:compass",
                color: NamedColor::Gold, title_key: "troll.spin.name", lore_key: "troll.spin.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::Barrage => ActionMeta {
                slug: "barrage", page: 0, slot: 16, item_id: "minecraft:snowball",
                color: NamedColor::White, title_key: "troll.barrage.name", lore_key: "troll.barrage.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::FakeLava => ActionMeta {
                slug: "lava", page: 0, slot: 20, item_id: "minecraft:lava_bucket",
                color: NamedColor::Gold, title_key: "troll.lava.name", lore_key: "troll.lava.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::Apocalypse => ActionMeta {
                slug: "apocalypse", page: 0, slot: 21, item_id: "minecraft:lightning_rod",
                color: NamedColor::DarkAqua, title_key: "troll.apocalypse.name", lore_key: "troll.apocalypse.lore",
                kind: ActionKind::Toggle, refreshes_gui: true,
            },
            Self::PumpkinHelmet => ActionMeta {
                slug: "pumpkin", page: 0, slot: 22, item_id: "minecraft:carved_pumpkin",
                color: NamedColor::Gold, title_key: "troll.pumpkin.name", lore_key: "troll.pumpkin.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::FakeCreeper => ActionMeta {
                slug: "creeper", page: 0, slot: 23, item_id: "minecraft:creeper_head",
                color: NamedColor::Green, title_key: "troll.creeper.name", lore_key: "troll.creeper.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::Screamer => ActionMeta {
                slug: "screamer", page: 0, slot: 24, item_id: "minecraft:prismarine_shard",
                color: NamedColor::DarkRed, title_key: "troll.screamer.name", lore_key: "troll.screamer.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::FakeLightning => ActionMeta {
                slug: "lightning", page: 0, slot: 25, item_id: "minecraft:blaze_rod",
                color: NamedColor::Yellow, title_key: "troll.lightning.name", lore_key: "troll.lightning.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::ShaderCreeper => ActionMeta {
                slug: "shader_creeper", page: 0, slot: 29, item_id: "minecraft:lime_dye",
                color: NamedColor::Green, title_key: "troll.shader_creeper.name", lore_key: "troll.shader_creeper.lore",
                kind: ActionKind::Shader, refreshes_gui: true,
            },
            Self::ShaderSpider => ActionMeta {
                slug: "shader_spider", page: 0, slot: 30, item_id: "minecraft:fermented_spider_eye",
                color: NamedColor::Red, title_key: "troll.shader_spider.name", lore_key: "troll.shader_spider.lore",
                kind: ActionKind::Shader, refreshes_gui: true,
            },
            Self::ShaderInvert => ActionMeta {
                slug: "shader_invert", page: 0, slot: 31, item_id: "minecraft:ender_pearl",
                color: NamedColor::DarkPurple, title_key: "troll.shader_invert.name", lore_key: "troll.shader_invert.lore",
                kind: ActionKind::Shader, refreshes_gui: true,
            },
            Self::ShaderBlur => ActionMeta {
                slug: "shader_blur", page: 0, slot: 32, item_id: "minecraft:honey_bottle",
                color: NamedColor::Aqua, title_key: "troll.shader_blur.name", lore_key: "troll.shader_blur.lore",
                kind: ActionKind::Shader, refreshes_gui: true,
            },
            Self::ShaderClear => ActionMeta {
                slug: "shader_clear", page: 0, slot: 33, item_id: "minecraft:brush",
                color: NamedColor::White, title_key: "troll.shader_clear.name", lore_key: "troll.shader_clear.lore",
                kind: ActionKind::Utility, refreshes_gui: true,
            },
            Self::ToggleSneakSpring => ActionMeta {
                slug: "sneak_spring", page: 1, slot: 11, item_id: "minecraft:slime_block",
                color: NamedColor::Green, title_key: "troll.sneak_spring.name", lore_key: "troll.sneak_spring.lore",
                kind: ActionKind::Toggle, refreshes_gui: true,
            },
            Self::ToggleChatGarble => ActionMeta {
                slug: "chat_garble", page: 1, slot: 12, item_id: "minecraft:name_tag",
                color: NamedColor::LightPurple, title_key: "troll.chat_garble.name", lore_key: "troll.chat_garble.lore",
                kind: ActionKind::Toggle, refreshes_gui: true,
            },
            Self::FakeDiamonds => ActionMeta {
                slug: "fake_diamonds", page: 1, slot: 13, item_id: "minecraft:deepslate_diamond_ore",
                color: NamedColor::Aqua, title_key: "troll.fake_diamonds.name", lore_key: "troll.fake_diamonds.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::ToggleGhost => ActionMeta {
                slug: "ghost", page: 1, slot: 14, item_id: "minecraft:phantom_membrane",
                color: NamedColor::Gray, title_key: "troll.ghost.name", lore_key: "troll.ghost.lore",
                kind: ActionKind::Toggle, refreshes_gui: true,
            },
            Self::HijackCamera => ActionMeta {
                slug: "camera", page: 1, slot: 20, item_id: "minecraft:ender_eye",
                color: NamedColor::DarkPurple, title_key: "troll.camera.name", lore_key: "troll.camera.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::ToggleBossBar => ActionMeta {
                slug: "bossbar", page: 1, slot: 21, item_id: "minecraft:dragon_head",
                color: NamedColor::DarkRed, title_key: "troll.bossbar.name", lore_key: "troll.bossbar.lore",
                kind: ActionKind::Toggle, refreshes_gui: true,
            },
            Self::ToggleCurse => ActionMeta {
                slug: "curse", page: 1, slot: 22, item_id: "minecraft:wither_skeleton_skull",
                color: NamedColor::DarkRed, title_key: "troll.curse.name", lore_key: "troll.curse.lore",
                kind: ActionKind::Toggle, refreshes_gui: true,
            },
            Self::FakeDialog => ActionMeta {
                slug: "dialog", page: 1, slot: 23, item_id: "minecraft:command_block",
                color: NamedColor::Red, title_key: "troll.dialog.name", lore_key: "troll.dialog.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::DropItem => ActionMeta {
                slug: "drop", page: 1, slot: 24, item_id: "minecraft:dropper",
                color: NamedColor::Yellow, title_key: "troll.drop.name", lore_key: "troll.drop.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::Dizzy => ActionMeta {
                slug: "dizzy", page: 1, slot: 25, item_id: "minecraft:spider_eye",
                color: NamedColor::DarkPurple, title_key: "troll.dizzy.name", lore_key: "troll.dizzy.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::SpookySound => ActionMeta {
                slug: "sound", page: 1, slot: 29, item_id: "minecraft:note_block",
                color: NamedColor::Green, title_key: "troll.sound.name", lore_key: "troll.sound.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::VisualFire => ActionMeta {
                slug: "fire", page: 1, slot: 30, item_id: "minecraft:blaze_powder",
                color: NamedColor::Gold, title_key: "troll.fire.name", lore_key: "troll.fire.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::FakeDemo => ActionMeta {
                slug: "demo", page: 1, slot: 31, item_id: "minecraft:oak_door",
                color: NamedColor::Yellow, title_key: "troll.demo.name", lore_key: "troll.demo.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::FakeCredits => ActionMeta {
                slug: "credits", page: 1, slot: 32, item_id: "minecraft:end_portal_frame",
                color: NamedColor::LightPurple, title_key: "troll.credits.name", lore_key: "troll.credits.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::SignTrap => ActionMeta {
                slug: "sign", page: 1, slot: 33, item_id: "minecraft:oak_sign",
                color: NamedColor::Aqua, title_key: "troll.sign.name", lore_key: "troll.sign.lore",
                kind: ActionKind::Instant, refreshes_gui: false,
            },
            Self::Cleanse => ActionMeta {
                slug: "cleanse", page: 255, slot: 47, item_id: "minecraft:milk_bucket",
                color: NamedColor::Green, title_key: "gui.cleanse.name", lore_key: "gui.cleanse.lore",
                kind: ActionKind::Utility, refreshes_gui: true,
            },
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        let lower = s.to_lowercase();
        Self::ALL.iter().copied().find(|a| a.meta().slug == lower)
    }

    pub fn from_slot(page: u8, slot: i16) -> Option<Self> {
        if slot == 47 {
            return Some(Self::Cleanse);
        }
        if slot < 0 {
            return None;
        }
        let u = slot as u32;
        Self::ALL
            .iter()
            .copied()
            .find(|a| a.meta().page == page && a.meta().slot == u)
    }

    pub fn duration_hint_secs(self, cfg: &config::PluginConfig) -> Option<u64> {
        match self {
            Self::Levitate => Some(4),
            Self::FakeLava => Some(cfg.fake_lava_secs),
            Self::PumpkinHelmet => Some(cfg.pumpkin_secs),
            Self::HijackCamera => Some(cfg.camera_secs),
            Self::FakeDiamonds => Some(cfg.fake_diamonds_ttl_secs),
            Self::VisualFire => Some(cfg.visual_fire_secs),
            Self::ToggleCurse => Some(cfg.curse_triggers as u64 * cfg.curse_interval_secs),
            _ => None,
        }
    }

    pub fn is_active_for(self, target: &Player) -> bool {
        let uuid = target.get_id();
        match self {
            Self::ToggleFreeze => target.is_movement_locked(),
            Self::Apocalypse => {
                target.get_player_weather().is_some() || target.get_player_time().is_some()
            }
            Self::ShaderCreeper => target.has_post_effect("minecraft:creeper"),
            Self::ShaderSpider => target.has_post_effect("minecraft:spider"),
            Self::ShaderInvert => target.has_post_effect("minecraft:invert"),
            Self::ShaderBlur => target.has_post_effect("minecraft:blur"),
            Self::ToggleSneakSpring => toggles::is_sneak_spring(&uuid),
            Self::ToggleChatGarble => toggles::is_chat_garble(&uuid),
            Self::ToggleGhost => toggles::get(&uuid).ghost_hide_others,
            Self::ToggleBossBar => toggles::has_bossbar(&uuid),
            Self::ToggleCurse => is_cursed(&uuid),
            _ => false,
        }
    }
}

pub enum Caller<'a> {
    Player(&'a Player),
    Sender(&'a CommandSender),
}

impl Caller<'_> {
    fn send(&self, msg: TextComponent) {
        match self {
            Self::Player(p) => p.send_system_message(msg, false),
            Self::Sender(s) => s.send_message(msg),
        }
    }

    fn identity(&self) -> (String, String) {
        match self {
            Self::Player(p) => (p.get_id().to_string(), p.get_name()),
            Self::Sender(s) => {
                if let Some(p) = s.as_player() {
                    (p.get_id().to_string(), p.get_name())
                } else {
                    ("console".to_string(), "CONSOLE".to_string())
                }
            }
        }
    }
}

pub async fn execute(
    action: TrollAction,
    caller: Caller<'_>,
    server: &Server,
    target: &Player,
    caller_lang: &str,
) {
    execute_with_notify(action, caller, server, target, caller_lang, true).await;
}

pub async fn execute_with_notify(
    action: TrollAction,
    caller: Caller<'_>,
    server: &Server,
    target: &Player,
    caller_lang: &str,
    notify: bool,
) {
    let target_name = target.get_name();
    let target_uuid = target.get_id();
    let target_lang = i18n::resolve_player_lang(target);
    let cfg = config::get();

    if action != TrollAction::Cleanse {
        let (admin_id, admin_name) = caller.identity();
        stats::record(
            &admin_id,
            &admin_name,
            &target_uuid.to_string(),
            &target_name,
            action.meta().slug,
        );
    }

    match action {
        TrollAction::Launch => {
            target.set_velocity((0.0, 1.8, 0.0));
            target.play_custom_sound(
                "minecraft:entity.wind_charge.wind_burst",
                SoundCategory::Players,
                1.0,
                1.0,
            );
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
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
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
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
            if notify {
                let key = if locked { "troll.freeze.on" } else { "troll.freeze.off" };
                caller.send(text::success(&i18n::tr_args(
                    caller_lang,
                    key,
                    &[("player", &target_name)],
                )));
            }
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
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::Spin180 => {
            spin_180(target);
            target.play_custom_sound(
                "minecraft:entity.enderman.teleport",
                SoundCategory::Players,
                0.8,
                1.2,
            );
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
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
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::FakeLava => {
            if let Some(lava_block) = world::get_block_by_name("minecraft:lava") {
                let old_lava: Vec<toggles::Coord> = toggles::update(&target_uuid, |t| {
                    t.fake_lava_blocks.drain().collect()
                })
                .unwrap_or_default();
                for (x, y, z) in old_lava {
                    target.reset_block_change(BlockPos { x, y, z });
                }

                let lava_id = lava_block.default_state_id;
                let pos = target.get_position();
                let bx = pos.0.floor() as i32;
                let by = pos.1.floor() as i32 - 1;
                let bz = pos.2.floor() as i32;

                let mut coords = Vec::with_capacity(9);
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        let bpos = BlockPos {
                            x: bx + dx,
                            y: by,
                            z: bz + dz,
                        };
                        target.send_block_change(bpos, lava_id);
                        coords.push((bpos.x, bpos.y, bpos.z));
                    }
                }
                toggles::update(&target_uuid, |t| {
                    t.fake_lava_blocks.extend(coords.iter().copied());
                });

                target.play_custom_sound(
                    "minecraft:block.lava.ambient",
                    SoundCategory::Blocks,
                    1.0,
                    1.0,
                );

                let delay_ticks = cfg.fake_lava_secs.max(1) * 20;
                scheduler::schedule_delayed_task(delay_ticks, move |srv| async move {
                    let removed: Vec<toggles::Coord> = toggles::update(&target_uuid, |t| {
                        coords
                            .into_iter()
                            .filter(|c| t.fake_lava_blocks.remove(c))
                            .collect()
                    })
                    .unwrap_or_default();
                    if let Some(p) = srv.get_player_by_uuid(target_uuid) {
                        for (x, y, z) in removed {
                            p.reset_block_change(BlockPos { x, y, z });
                        }
                    }
                });
            }
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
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
                target
                    .get_world()
                    .strike_lightning(target.get_position(), true)
                    .await;
            }
            if notify {
                let key = if active {
                    "troll.apocalypse.off"
                } else {
                    "troll.apocalypse.on"
                };
                caller.send(text::success(&i18n::tr_args(
                    caller_lang,
                    key,
                    &[("player", &target_name)],
                )));
            }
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

            let delay_ticks = cfg.pumpkin_secs.max(1) * 20;
            scheduler::schedule_delayed_task(delay_ticks, move |srv| async move {
                if let Some(p) = srv.get_player_by_uuid(target_uuid) {
                    let real_helmet = p
                        .as_entity()
                        .as_living()
                        .and_then(|living| living.get_equipment(EquipmentSlot::Head));
                    p.send_equipment_change(entity_id, EquipmentSlot::Head, real_helmet)
                        .await;
                }
            });
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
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
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::Screamer => {
            if let Some(java) = target.as_java() {
                java.send_game_event(ClientGameEvent::PlayElderGuardianMobAppearance, 0.0);
            }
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
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::FakeLightning => {
            target
                .get_world()
                .strike_lightning(target.get_position(), true)
                .await;
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::ShaderCreeper => {
            toggle_shader(target, "minecraft:creeper").await;
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::ShaderSpider => {
            toggle_shader(target, "minecraft:spider").await;
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::ShaderInvert => {
            toggle_shader(target, "minecraft:invert").await;
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::ShaderBlur => {
            toggle_shader(target, "minecraft:blur").await;
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::ShaderClear => {
            target.clear_post_effects().await;
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::ToggleSneakSpring => {
            let enabled = toggles::update(&target_uuid, |t| {
                t.sneak_spring = !t.sneak_spring;
                t.sneak_spring
            })
            .unwrap_or(false);
            if notify {
                let key = if enabled {
                    "troll.sneak_spring.on"
                } else {
                    "troll.sneak_spring.off"
                };
                caller.send(text::success(&i18n::tr_args(
                    caller_lang,
                    key,
                    &[("player", &target_name)],
                )));
            }
        }
        TrollAction::ToggleChatGarble => {
            let enabled = toggles::update(&target_uuid, |t| {
                t.chat_garble = !t.chat_garble;
                t.chat_garble
            })
            .unwrap_or(false);
            if notify {
                let key = if enabled {
                    "troll.chat_garble.on"
                } else {
                    "troll.chat_garble.off"
                };
                caller.send(text::success(&i18n::tr_args(
                    caller_lang,
                    key,
                    &[("player", &target_name)],
                )));
            }
        }
        TrollAction::FakeDiamonds => {
            if let Some(ore) = world::get_block_by_name("minecraft:deepslate_diamond_ore") {
                let old: Vec<toggles::Coord> = toggles::update(&target_uuid, |t| {
                    t.fake_diamond_blocks.drain().collect()
                })
                .unwrap_or_default();
                for (x, y, z) in old {
                    target.reset_block_change(BlockPos { x, y, z });
                }

                let ore_id = ore.default_state_id;
                let pos = target.get_position();
                let yaw_rad = target.get_yaw().to_radians() as f64;
                let fx = pos.0 - yaw_rad.sin() * 2.5;
                let fz = pos.2 + yaw_rad.cos() * 2.5;
                let rx = yaw_rad.cos().round() as i32;
                let rz = yaw_rad.sin().round() as i32;
                let (side_x, side_z) = if rx == 0 && rz == 0 { (1, 0) } else { (rx, rz) };

                let bx = fx.floor() as i32;
                let by = pos.1.floor() as i32;
                let bz = fz.floor() as i32;

                let cluster = [
                    (bx, by, bz),
                    (bx + side_x, by, bz + side_z),
                    (bx, by + 1, bz),
                    (bx + side_x, by + 1, bz + side_z),
                ];

                for &(x, y, z) in &cluster {
                    target.send_block_change(BlockPos { x, y, z }, ore_id);
                }
                toggles::update(&target_uuid, |t| {
                    t.fake_diamond_blocks.extend(cluster);
                });

                let ttl_ticks = cfg.fake_diamonds_ttl_secs.max(5) * 20;
                scheduler::schedule_delayed_task(ttl_ticks, move |srv| async move {
                    let expired: Vec<toggles::Coord> = toggles::update(&target_uuid, |t| {
                        cluster
                            .into_iter()
                            .filter(|c| t.fake_diamond_blocks.remove(c))
                            .collect()
                    })
                    .unwrap_or_default();
                    if let Some(p) = srv.get_player_by_uuid(target_uuid) {
                        for (x, y, z) in expired {
                            p.reset_block_change(BlockPos { x, y, z });
                        }
                    }
                });
            }
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::ToggleGhost => {
            let enabled = toggles::update(&target_uuid, |t| {
                t.ghost_hide_others = !t.ghost_hide_others;
                t.ghost_hide_others
            })
            .unwrap_or(false);

            let self_key = i18n::uuid_key(&target_uuid);
            for other in server.get_all_players() {
                if i18n::uuid_key(&other.get_id()) != self_key {
                    if enabled {
                        target.hide_player(other);
                    } else {
                        target.show_player(other);
                    }
                }
            }

            if notify {
                let key = if enabled {
                    "troll.ghost.on"
                } else {
                    "troll.ghost.off"
                };
                caller.send(text::success(&i18n::tr_args(
                    caller_lang,
                    key,
                    &[("player", &target_name)],
                )));
            }
        }
        TrollAction::HijackCamera => {
            remove_camera_bat(server, &target_uuid);

            let pos = target.get_position();
            let spawn_pos = (pos.0, pos.1 + 2.5, pos.2);
            let w = target.get_world();
            let world_name = w.get_name();
            let bat = w.spawn_entity(EntityType::Bat, spawn_pos).await;
            bat.set_custom_name(TextComponent::text("👻"));
            let bat_id = bat.get_id();

            toggles::set_camera(
                &target_uuid,
                toggles::CameraEntry {
                    world_name,
                    bat_entity_id: bat_id,
                },
            );
            target.set_camera_entity_id(bat_id);

            let delay_ticks = cfg.camera_secs.max(1) * 20;
            scheduler::schedule_delayed_task(delay_ticks, move |srv| async move {
                remove_camera_bat(&srv, &target_uuid);
                if let Some(p) = srv.get_player_by_uuid(target_uuid) {
                    p.reset_camera();
                }
            });
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::ToggleBossBar => {
            if let Some(existing) = toggles::take_bossbar(&target_uuid) {
                existing.remove_all().await;
                if notify {
                    caller.send(text::success(&i18n::tr_args(
                        caller_lang,
                        "troll.bossbar.off",
                        &[("player", &target_name)],
                    )));
                }
            } else if let Some(p) = server.get_player_by_uuid(target_uuid) {
                let title = TextComponent::text(&i18n::tr(&target_lang, "troll.bossbar.bar_title"))
                    .color_named(NamedColor::DarkRed)
                    .bold(true);
                let bar = BossBar::new(title, BossBarColor::Red, BossBarDivision::Notches10);
                bar.set_health(1.0).await;
                bar.set_metadata(BossBarMetadata {
                    darken_sky: true,
                    dragon_bar: false,
                    create_fog: true,
                })
                .await;
                bar.add_player(p).await;
                toggles::set_bossbar(&target_uuid, bar);
                target.play_custom_sound(
                    "minecraft:entity.wither.spawn",
                    SoundCategory::Hostile,
                    0.7,
                    0.8,
                );

                if notify {
                    caller.send(text::success(&i18n::tr_args(
                        caller_lang,
                        "troll.bossbar.on",
                        &[("player", &target_name)],
                    )));
                }
            }
        }
        TrollAction::ToggleCurse => {
            if is_cursed(&target_uuid) {
                cancel_curse(&target_uuid);
                if notify {
                    caller.send(text::success(&i18n::tr_args(
                        caller_lang,
                        "troll.curse.off",
                        &[("player", &target_name)],
                    )));
                }
            } else {
                start_curse(target_uuid, cfg.curse_triggers, cfg.curse_interval_secs);
                if notify {
                    caller.send(text::success(&i18n::tr_args(
                        caller_lang,
                        "troll.curse.on",
                        &[("player", &target_name)],
                    )));
                }
            }
        }
        TrollAction::FakeDialog => {
            let sent_raw = if let Some(java) = target.as_java() {
                let ver = java.get_version();
                let packet_id = match ver {
                    JavaMinecraftVersion::V263 => Some(143),
                    JavaMinecraftVersion::V264 => Some(144),
                    _ => {
                        tracing::warn!(
                            "FakeDialog fallback for {target_name}: unsupported Java version {ver:?}"
                        );
                        None
                    }
                };
                if let Some(pid) = packet_id {
                    let payload = nbt_wire::build_notice_dialog_packet_payload(
                        &i18n::tr(&target_lang, "troll.dialog.title"),
                        &i18n::tr(&target_lang, "troll.dialog.body"),
                        &i18n::tr(&target_lang, "troll.dialog.button"),
                        &i18n::tr(&target_lang, "troll.dialog.tooltip"),
                        DIALOG_PRANK_ID,
                    );
                    java.send_raw_packet(pid, &payload);
                    true
                } else {
                    false
                }
            } else {
                false
            };

            if sent_raw {
                if notify {
                    notify_done(&caller, caller_lang, action, &target_name);
                }
            } else {
                target.send_system_message(
                    text::error(&i18n::tr(&target_lang, "troll.dialog.body")),
                    false,
                );
                if notify {
                    caller.send(text::info(&i18n::tr_args(
                        caller_lang,
                        "troll.dialog.no_java",
                        &[("player", &target_name)],
                    )));
                }
            }
        }
        TrollAction::DropItem => {
            target.drop_held_item(false).await;
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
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
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::SpookySound => {
            play_random_spooky(target);
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::VisualFire => {
            let delay_ticks = cfg.visual_fire_secs.max(1) * 20;
            target
                .add_effect(StatusEffectInstance {
                    effect_type: StatusEffectType::FireResistance,
                    duration: delay_ticks as u32 + 20,
                    amplifier: 0,
                    ambient: false,
                    show_particles: false,
                    show_icon: false,
                })
                .await;
            let ent = target.as_entity();
            ent.set_fire_ticks(delay_ticks as i32);
            ent.set_visual_fire(true);
            target.play_custom_sound(
                "minecraft:entity.blaze.shoot",
                SoundCategory::Hostile,
                0.8,
                1.0,
            );
            scheduler::schedule_delayed_task(delay_ticks, move |srv| async move {
                if let Some(p) = srv.get_player_by_uuid(target_uuid) {
                    let e = p.as_entity();
                    e.set_fire_ticks(-1);
                    e.set_visual_fire(false);
                }
            });
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::FakeDemo => {
            if let Some(java) = target.as_java() {
                java.send_game_event(ClientGameEvent::DemoEvent, 0.0);
                if notify {
                    notify_done(&caller, caller_lang, action, &target_name);
                }
            } else if notify {
                caller.send(text::info(&i18n::tr_args(
                    caller_lang,
                    "troll.demo.no_java",
                    &[("player", &target_name)],
                )));
            }
        }
        TrollAction::FakeCredits => {
            if let Some(java) = target.as_java() {
                java.send_game_event(ClientGameEvent::WinGame, 1.0);
                if notify {
                    notify_done(&caller, caller_lang, action, &target_name);
                }
            } else if notify {
                caller.send(text::info(&i18n::tr_args(
                    caller_lang,
                    "troll.credits.no_java",
                    &[("player", &target_name)],
                )));
            }
        }
        TrollAction::SignTrap => {
            let pos = target.get_position();
            let sign_pos = BlockPos {
                x: pos.0.floor() as i32,
                y: pos.1.floor() as i32 + 3,
                z: pos.2.floor() as i32,
            };
            if let Some(sign_block) = world::get_block_by_name("minecraft:oak_sign") {
                target.send_block_change(sign_pos, sign_block.default_state_id);
                let coord = (sign_pos.x, sign_pos.y, sign_pos.z);
                toggles::update(&target_uuid, |t| {
                    t.fake_sign_blocks.insert(coord);
                });
                scheduler::schedule_delayed_task(100, move |srv| async move {
                    let removed = toggles::update(&target_uuid, |t| {
                        t.fake_sign_blocks.remove(&coord)
                    })
                    .unwrap_or(false);
                    if removed && let Some(p) = srv.get_player_by_uuid(target_uuid) {
                        p.reset_block_change(sign_pos);
                    }
                });
            }
            target.open_sign_editor(sign_pos, true);
            if notify {
                notify_done(&caller, caller_lang, action, &target_name);
            }
        }
        TrollAction::Cleanse => {
            target.clear_effects();
            target.clear_post_effects().await;
            target.set_movement_locked(false);
            target.set_freeze_ticks(0);
            target.as_entity().set_fire_ticks(-1);
            target.as_entity().set_visual_fire(false);
            target.reset_player_weather();
            target.reset_player_time();
            target.reset_camera();
            remove_camera_bat(server, &target_uuid);
            cancel_curse(&target_uuid);

            for bpos in toggles::clear_all_for(&target_uuid) {
                target.reset_block_change(bpos);
            }
            let self_key = i18n::uuid_key(&target_uuid);
            for other in server.get_all_players() {
                if i18n::uuid_key(&other.get_id()) != self_key {
                    target.show_player(other);
                }
            }
            if let Some(bar) = toggles::take_bossbar(&target_uuid) {
                bar.remove_all().await;
            }

            let entity_id = target.as_entity().get_id();
            let real_helmet = target
                .as_entity()
                .as_living()
                .and_then(|living| living.get_equipment(EquipmentSlot::Head));
            target
                .send_equipment_change(entity_id, EquipmentSlot::Head, real_helmet)
                .await;

            if notify {
                caller.send(text::success(&i18n::tr_args(
                    caller_lang,
                    "troll.cleanse.done",
                    &[("player", &target_name)],
                )));
            }
        }
    }
}

async fn toggle_shader(target: &Player, id: &str) {
    if target.has_post_effect(id) {
        target.remove_post_effect(id.to_string()).await;
    } else {
        target.add_post_effect(id.to_string()).await;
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

pub fn play_random_spooky(target: &Player) {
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

fn start_curse(target_uuid: Uuid, triggers: u8, interval_secs: u64) {
    let key = i18n::uuid_key(&target_uuid);
    let triggers = triggers.max(1);
    let period_ticks = interval_secs.max(2) * 20;

    let task_id = scheduler::schedule_repeating_task(60, period_ticks, move |server| async move {
        let Some(target) = server.get_player_by_uuid(target_uuid) else {
            cancel_curse(&target_uuid);
            return;
        };

        let cancel_after = {
            let Ok(mut guard) = curses_map().lock() else {
                return;
            };
            let Some(entry) = guard.get_mut(&key) else {
                return;
            };
            if entry.remaining_triggers <= 1 {
                let id = entry.task_id;
                guard.remove(&key);
                Some(id)
            } else {
                entry.remaining_triggers -= 1;
                None
            }
        };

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

        if let Some(id) = cancel_after {
            scheduler::cancel_task(id);
        }
    });

    if let Ok(mut guard) = curses_map().lock() {
        guard.insert(
            key,
            CurseEntry {
                task_id,
                remaining_triggers: triggers,
            },
        );
    }
}

fn notify_done(caller: &Caller<'_>, caller_lang: &str, action: TrollAction, target_name: &str) {
    let action_name = i18n::tr(caller_lang, action.meta().title_key);
    let msg = i18n::tr_args(
        caller_lang,
        "troll.done",
        &[("action", &action_name), ("player", target_name)],
    );
    caller.send(text::success(&msg));
}
