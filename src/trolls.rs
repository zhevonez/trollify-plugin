use std::{
    collections::HashMap,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use pumpkin_plugin_api_v0_2::{
    EntityType, ItemStack, Player, Server, TextComponent,
    boss_bar::{BossBar, BossBarColor, BossBarDivision, BossBarMetadata},
    command::CommandSender,
    common::{BlockPos, NamedColor},
    host::{
        sounds::SoundCategory,
        status_effect::{StatusEffectInstance, StatusEffectType},
    },
    player::{PlayerWeather, ProjectileType},
    scheduler,
    uuid::Uuid,
    world::{self, EquipmentSlot},
};

use crate::{i18n, nbt_wire, stats, text, toggles};

pub const DIALOG_PRANK_ID: &str = "trollify:anticheat_prank";
const PLAY_SHOW_DIALOG_PACKET_ID_26_3: i32 = 143;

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

pub async fn cleanup_on_unload() {
    let ids: Vec<u32> = curses_map()
        .lock()
        .ok()
        .map(|mut g| g.drain().map(|(_, e)| e.task_id).collect())
        .unwrap_or_default();
    for id in ids {
        scheduler::cancel_task(id);
    }
    for bar in toggles::take_all_bossbars() {
        bar.remove_all().await;
    }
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
pub enum TrollAction {
    // Page 0: Физика
    Launch,
    Slap,
    ToggleFreeze,
    Levitate,
    Spin180,
    Barrage,
    // Page 0: Иллюзии
    FakeLava,
    Apocalypse,
    PumpkinHelmet,
    FakeCreeper,
    Screamer,
    FakeLightning,
    // Page 0: Шейдеры (26.3+)
    ShaderCreeper,
    ShaderSpider,
    ShaderInvert,
    ShaderBlur,
    ShaderClear,
    // Page 1: Пассивные тумблеры
    ToggleSneakSpring,
    ToggleChatGarble,
    FakeDiamonds,
    ToggleGhost,
    // Page 1: Хаос, Камера, Боссбар и Пранки
    HijackCamera,
    ToggleBossBar,
    ToggleCurse,
    FakeDialog,
    DropItem,
    Dizzy,
    SpookySound,
    // Общее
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
        Self::Cleanse,
    ];

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Launch => "launch",
            Self::Slap => "slap",
            Self::ToggleFreeze => "freeze",
            Self::Levitate => "levitate",
            Self::Spin180 => "spin",
            Self::Barrage => "barrage",
            Self::FakeLava => "lava",
            Self::Apocalypse => "apocalypse",
            Self::PumpkinHelmet => "pumpkin",
            Self::FakeCreeper => "creeper",
            Self::Screamer => "screamer",
            Self::FakeLightning => "lightning",
            Self::ShaderCreeper => "shader_creeper",
            Self::ShaderSpider => "shader_spider",
            Self::ShaderInvert => "shader_invert",
            Self::ShaderBlur => "shader_blur",
            Self::ShaderClear => "shader_clear",
            Self::ToggleSneakSpring => "sneak_spring",
            Self::ToggleChatGarble => "chat_garble",
            Self::FakeDiamonds => "fake_diamonds",
            Self::ToggleGhost => "ghost",
            Self::HijackCamera => "camera",
            Self::ToggleBossBar => "bossbar",
            Self::ToggleCurse => "curse",
            Self::FakeDialog => "dialog",
            Self::DropItem => "drop",
            Self::Dizzy => "dizzy",
            Self::SpookySound => "sound",
            Self::Cleanse => "cleanse",
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        let lower = s.to_lowercase();
        Self::ALL.iter().copied().find(|a| a.slug() == lower)
    }

    pub const fn from_slot(page: u8, slot: i16) -> Option<Self> {
        match (page, slot) {
            (_, 47) => Some(Self::Cleanse),

            // Page 0
            (0, 11) => Some(Self::Launch),
            (0, 12) => Some(Self::Slap),
            (0, 13) => Some(Self::ToggleFreeze),
            (0, 14) => Some(Self::Levitate),
            (0, 15) => Some(Self::Spin180),
            (0, 16) => Some(Self::Barrage),

            (0, 20) => Some(Self::FakeLava),
            (0, 21) => Some(Self::Apocalypse),
            (0, 22) => Some(Self::PumpkinHelmet),
            (0, 23) => Some(Self::FakeCreeper),
            (0, 24) => Some(Self::Screamer),
            (0, 25) => Some(Self::FakeLightning),

            (0, 29) => Some(Self::ShaderCreeper),
            (0, 30) => Some(Self::ShaderSpider),
            (0, 31) => Some(Self::ShaderInvert),
            (0, 32) => Some(Self::ShaderBlur),
            (0, 33) => Some(Self::ShaderClear),

            // Page 1
            (1, 11) => Some(Self::ToggleSneakSpring),
            (1, 12) => Some(Self::ToggleChatGarble),
            (1, 13) => Some(Self::FakeDiamonds),
            (1, 14) => Some(Self::ToggleGhost),

            (1, 20) => Some(Self::HijackCamera),
            (1, 21) => Some(Self::ToggleBossBar),
            (1, 22) => Some(Self::ToggleCurse),
            (1, 23) => Some(Self::FakeDialog),
            (1, 24) => Some(Self::DropItem),
            (1, 25) => Some(Self::Dizzy),
            (1, 29) => Some(Self::SpookySound),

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
            Self::ShaderCreeper => "troll.shader_creeper.name",
            Self::ShaderSpider => "troll.shader_spider.name",
            Self::ShaderInvert => "troll.shader_invert.name",
            Self::ShaderBlur => "troll.shader_blur.name",
            Self::ShaderClear => "troll.shader_clear.name",
            Self::ToggleSneakSpring => "troll.sneak_spring.name",
            Self::ToggleChatGarble => "troll.chat_garble.name",
            Self::FakeDiamonds => "troll.fake_diamonds.name",
            Self::ToggleGhost => "troll.ghost.name",
            Self::HijackCamera => "troll.camera.name",
            Self::ToggleBossBar => "troll.bossbar.name",
            Self::ToggleCurse => "troll.curse.name",
            Self::FakeDialog => "troll.dialog.name",
            Self::DropItem => "troll.drop.name",
            Self::Dizzy => "troll.dizzy.name",
            Self::SpookySound => "troll.sound.name",
            Self::Cleanse => "gui.cleanse.name",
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
    let target_name = target.get_name();
    let target_uuid = target.get_id();
    let target_lang = i18n::resolve_player_lang(target);

    if action != TrollAction::Cleanse {
        let (admin_id, admin_name) = caller.identity();
        stats::record(
            &admin_id,
            &admin_name,
            &target_uuid.to_string(),
            &target_name,
            action.slug(),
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
            notify_done(&caller, caller_lang, action, &target_name);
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
            notify_done(&caller, caller_lang, action, &target_name);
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
            caller.send(text::success(&i18n::tr_args(
                caller_lang,
                key,
                &[("player", &target_name)],
            )));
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
            notify_done(&caller, caller_lang, action, &target_name);
        }
        TrollAction::Spin180 => {
            spin_180(target);
            target.play_custom_sound(
                "minecraft:entity.enderman.teleport",
                SoundCategory::Players,
                0.8,
                1.2,
            );
            notify_done(&caller, caller_lang, action, &target_name);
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
            notify_done(&caller, caller_lang, action, &target_name);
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

                scheduler::schedule_delayed_task(80, move |srv| async move {
                    if let Some(p) = srv.get_player_by_uuid(target_uuid) {
                        for bpos in changed {
                            p.reset_block_change(bpos);
                        }
                    }
                });
            }
            notify_done(&caller, caller_lang, action, &target_name);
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
            caller.send(text::success(&i18n::tr_args(
                caller_lang,
                key,
                &[("player", &target_name)],
            )));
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

            scheduler::schedule_delayed_task(100, move |srv| async move {
                if let Some(p) = srv.get_player_by_uuid(target_uuid) {
                    let real_helmet = p
                        .as_entity()
                        .as_living()
                        .and_then(|living| living.get_equipment(EquipmentSlot::Head));
                    p.send_equipment_change(entity_id, EquipmentSlot::Head, real_helmet)
                        .await;
                }
            });
            notify_done(&caller, caller_lang, action, &target_name);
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
            notify_done(&caller, caller_lang, action, &target_name);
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
            notify_done(&caller, caller_lang, action, &target_name);
        }
        TrollAction::FakeLightning => {
            let w = target.get_world();
            w.strike_lightning(target.get_position(), true).await;
            notify_done(&caller, caller_lang, action, &target_name);
        }
        TrollAction::ShaderCreeper => {
            toggle_shader(target, "minecraft:creeper").await;
            notify_done(&caller, caller_lang, action, &target_name);
        }
        TrollAction::ShaderSpider => {
            toggle_shader(target, "minecraft:spider").await;
            notify_done(&caller, caller_lang, action, &target_name);
        }
        TrollAction::ShaderInvert => {
            toggle_shader(target, "minecraft:invert").await;
            notify_done(&caller, caller_lang, action, &target_name);
        }
        TrollAction::ShaderBlur => {
            toggle_shader(target, "minecraft:blur").await;
            notify_done(&caller, caller_lang, action, &target_name);
        }
        TrollAction::ShaderClear => {
            target.clear_post_effects().await;
            notify_done(&caller, caller_lang, action, &target_name);
        }
        TrollAction::ToggleSneakSpring => {
            let enabled = toggles::update(&target_uuid, |t| {
                t.sneak_spring = !t.sneak_spring;
                t.sneak_spring
            })
            .unwrap_or(false);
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
        TrollAction::ToggleChatGarble => {
            let enabled = toggles::update(&target_uuid, |t| {
                t.chat_garble = !t.chat_garble;
                t.chat_garble
            })
            .unwrap_or(false);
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
        TrollAction::FakeDiamonds => {
            if let Some(ore) = world::get_block_by_name("minecraft:deepslate_diamond_ore") {
                let ore_id = ore.default_state_id;
                let pos = target.get_position();
                let yaw_rad = target.get_yaw().to_radians() as f64;
                let fx = (pos.0 - yaw_rad.sin() * 2.5).floor() as i32;
                let fy = pos.1.floor() as i32;
                let fz = (pos.2 + yaw_rad.cos() * 2.5).floor() as i32;

                let cluster = [
                    BlockPos { x: fx, y: fy, z: fz },
                    BlockPos { x: fx + 1, y: fy, z: fz },
                    BlockPos { x: fx, y: fy + 1, z: fz },
                    BlockPos { x: fx + 1, y: fy + 1, z: fz },
                ];
                for bpos in cluster {
                    target.send_block_change(bpos, ore_id);
                }
                toggles::update(&target_uuid, |t| {
                    t.fake_diamond_blocks.extend_from_slice(&cluster);
                });
            }
            notify_done(&caller, caller_lang, action, &target_name);
        }
        TrollAction::ToggleGhost => {
            let enabled = toggles::update(&target_uuid, |t| {
                t.ghost_hide_others = !t.ghost_hide_others;
                t.ghost_hide_others
            })
            .unwrap_or(false);

            for other in server.get_all_players() {
                if other.get_id().to_string() != target_uuid.to_string() {
                    if enabled {
                        target.hide_player(other);
                    } else {
                        target.show_player(other);
                    }
                }
            }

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
        TrollAction::HijackCamera => {
            let pos = target.get_position();
            let spawn_pos = (pos.0, pos.1 + 2.5, pos.2);
            let w = target.get_world();
            let bat = w.spawn_entity(EntityType::Bat, spawn_pos).await;
            bat.set_custom_name(TextComponent::text("👻"));
            let bat_id = bat.get_id();
            target.set_camera_entity_id(bat_id);

            scheduler::schedule_delayed_task(80, move |srv| async move {
                if let Some(p) = srv.get_player_by_uuid(target_uuid) {
                    p.reset_camera();
                    if let Some(entity) = p.get_world().get_entity_by_id(bat_id as i32) {
                        entity.remove();
                    }
                }
            });
            notify_done(&caller, caller_lang, action, &target_name);
        }
        TrollAction::ToggleBossBar => {
            if let Some(existing) = toggles::take_bossbar(&target_uuid) {
                existing.remove_all().await;
                caller.send(text::success(&i18n::tr_args(
                    caller_lang,
                    "troll.bossbar.off",
                    &[("player", &target_name)],
                )));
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

                caller.send(text::success(&i18n::tr_args(
                    caller_lang,
                    "troll.bossbar.on",
                    &[("player", &target_name)],
                )));
            }
        }
        TrollAction::ToggleCurse => {
            if is_cursed(&target_uuid) {
                cancel_curse(&target_uuid);
                caller.send(text::success(&i18n::tr_args(
                    caller_lang,
                    "troll.curse.off",
                    &[("player", &target_name)],
                )));
            } else {
                start_curse(target_uuid);
                caller.send(text::success(&i18n::tr_args(
                    caller_lang,
                    "troll.curse.on",
                    &[("player", &target_name)],
                )));
            }
        }
        TrollAction::FakeDialog => {
            let sent_raw = if let Some(java) = target.as_java() {
                let ver_debug = format!("{:?}", java.get_version());
                if ver_debug.contains("26") {
                    let payload = nbt_wire::build_notice_dialog_packet_payload(
                        &i18n::tr(&target_lang, "troll.dialog.title"),
                        &i18n::tr(&target_lang, "troll.dialog.body"),
                        &i18n::tr(&target_lang, "troll.dialog.button"),
                        &i18n::tr(&target_lang, "troll.dialog.tooltip"),
                        DIALOG_PRANK_ID,
                    );
                    java.send_raw_packet(PLAY_SHOW_DIALOG_PACKET_ID_26_3, &payload);
                    true
                } else {
                    false
                }
            } else {
                false
            };

            if sent_raw {
                notify_done(&caller, caller_lang, action, &target_name);
            } else {
                target.send_system_message(
                    text::error(&i18n::tr(&target_lang, "troll.dialog.body")),
                    false,
                );
                caller.send(text::info(&i18n::tr_args(
                    caller_lang,
                    "troll.dialog.no_java",
                    &[("player", &target_name)],
                )));
            }
        }
        TrollAction::DropItem => {
            target.drop_held_item(false).await;
            notify_done(&caller, caller_lang, action, &target_name);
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
            notify_done(&caller, caller_lang, action, &target_name);
        }
        TrollAction::SpookySound => {
            play_random_spooky(target);
            notify_done(&caller, caller_lang, action, &target_name);
        }
        TrollAction::Cleanse => {
            target.clear_effects();
            target.clear_post_effects().await;
            target.set_movement_locked(false);
            target.set_freeze_ticks(0);
            target.reset_player_weather();
            target.reset_player_time();
            target.reset_camera();
            cancel_curse(&target_uuid);

            for bpos in toggles::clear_all_for(&target_uuid) {
                target.reset_block_change(bpos);
            }
            for other in server.get_all_players() {
                if other.get_id().to_string() != target_uuid.to_string() {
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

            caller.send(text::success(&i18n::tr_args(
                caller_lang,
                "troll.cleanse.done",
                &[("player", &target_name)],
            )));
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

fn start_curse(target_uuid: Uuid) {
    let key = target_uuid.to_string();
    let key_clone = key.clone();

    let task_id = scheduler::schedule_repeating_task(100, 200, move |server| {
        let key_inner = key_clone.clone();
        async move {
            let Some(target) = server.get_player_by_uuid(target_uuid) else {
                cancel_curse(&target_uuid);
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

fn notify_done(caller: &Caller<'_>, caller_lang: &str, action: TrollAction, target_name: &str) {
    let action_name = i18n::tr(caller_lang, action.title_key());
    let msg = i18n::tr_args(
        caller_lang,
        "troll.done",
        &[("action", &action_name), ("player", target_name)],
    );
    caller.send(text::success(&msg));
}