use pumpkin_plugin_api_v0_2::{
    Player, TextComponent,
    common::NamedColor,
    host::{
        sounds::SoundCategory,
        status_effect::{StatusEffectInstance, StatusEffectType},
    },
};

use crate::{i18n, text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrollAction {
    Launch,
    FakeCreeper,
    Slap,
    ToggleFreeze,
    Dizzy,
    Levitate,
    Spin180,
    DropItem,
    Screamer,
}

impl TrollAction {
    pub const fn from_slot(slot: i16) -> Option<Self> {
        match slot {
            9 => Some(Self::Launch),
            10 => Some(Self::FakeCreeper),
            11 => Some(Self::Slap),
            12 => Some(Self::ToggleFreeze),
            13 => Some(Self::Dizzy),
            14 => Some(Self::Levitate),
            15 => Some(Self::Spin180),
            16 => Some(Self::DropItem),
            17 => Some(Self::Screamer),
            _ => None,
        }
    }

    pub const fn title_key(self) -> &'static str {
        match self {
            Self::Launch => "troll.launch.name",
            Self::FakeCreeper => "troll.creeper.name",
            Self::Slap => "troll.slap.name",
            Self::ToggleFreeze => "troll.freeze.name",
            Self::Dizzy => "troll.dizzy.name",
            Self::Levitate => "troll.levitate.name",
            Self::Spin180 => "troll.spin.name",
            Self::DropItem => "troll.drop.name",
            Self::Screamer => "troll.screamer.name",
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
            let msg = i18n::tr_args(caller_lang, key, &[("player", &target_name)]);
            caller.send_system_message(text::success(&msg), false);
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
            let pos = target.get_position();
            let yaw_rad = target.get_yaw().to_radians() as f64;
            let behind = (
                pos.0 + yaw_rad.sin() * 5.0,
                pos.1 + 1.6,
                pos.2 - yaw_rad.cos() * 5.0,
            );
            target.look_at(behind);
            target.play_custom_sound(
                "minecraft:entity.enderman.teleport",
                SoundCategory::Players,
                0.8,
                1.2,
            );
            notify_done(caller, caller_lang, action, &target_name);
        }
        TrollAction::DropItem => {
            target.drop_held_item(false).await;
            notify_done(caller, caller_lang, action, &target_name);
        }
        TrollAction::Screamer => {
            target.send_title_animation(5, 40, 10);
            let title = TextComponent::text(&i18n::tr(&target_lang, "troll.screamer.title"))
                .color_named(NamedColor::DarkRed)
                .bold(true);
            let subtitle =
                TextComponent::text(&i18n::tr(&target_lang, "troll.screamer.subtitle"))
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