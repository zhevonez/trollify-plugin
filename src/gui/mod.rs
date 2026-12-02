use pumpkin_plugin_api_v0_2::{
    Context, ItemStack, Player, Screen, Server, TextComponent,
    common::NamedColor,
    events::{
        BlockBreakEvent, DialogClickActionEvent, EventHandler, EventPriority, EventRef,
        InventoryClickEvent, InventoryCloseEvent, PlayerChatEvent, PlayerJoinEvent,
        PlayerLeaveEvent, PlayerToggleSneakEvent,
    },
    gui::Gui,
    host::sounds::SoundCategory,
};

use crate::{
    i18n, sessions, text, toggles,
    trolls::{self, Caller, DIALOG_PRANK_ID, TrollAction},
};

pub fn register_events(context: &Context) {
    context.register_event_handler::<InventoryClickEvent, _>(
        GuiClickHandler,
        EventPriority::High,
        true,
    );
    context.register_event_handler::<InventoryCloseEvent, _>(
        GuiCloseHandler,
        EventPriority::Normal,
        false,
    );
    context.register_event_handler::<PlayerLeaveEvent, _>(
        PlayerLeaveCleanupHandler,
        EventPriority::Normal,
        false,
    );
    context.register_event_handler::<PlayerJoinEvent, _>(
        GhostJoinHandler,
        EventPriority::Normal,
        false,
    );
    context.register_event_handler::<DialogClickActionEvent, _>(
        DialogPrankHandler,
        EventPriority::Normal,
        true,
    );
    context.register_event_handler::<PlayerToggleSneakEvent, _>(
        SneakSpringHandler,
        EventPriority::Normal,
        false,
    );
    context.register_event_handler::<PlayerChatEvent, _>(
        ChatGarbleHandler,
        EventPriority::Normal,
        true,
    );
    context.register_event_handler::<BlockBreakEvent, _>(
        FakeDiamondBreakHandler,
        EventPriority::High,
        true,
    );
}

pub async fn open_troll_gui(caller: &Player, target: &Player, page: u8) {
    let page = page.min(1);
    let lang = i18n::resolve_player_lang(caller);
    let target_name = target.get_name();
    let page_str = (page + 1).to_string();

    let title = TextComponent::text(&i18n::tr_args(
        &lang,
        "gui.title",
        &[("page", &page_str), ("player", &target_name)],
    ))
    .color_named(NamedColor::Gold)
    .bold(true);

    let gui = Gui::new(Screen::Generic9x6, title);
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    let filler = make_filler().await;
    for slot in 0..54u32 {
        gui.set_item(slot, filler.clone().await).await;
    }

    // Слот 4: карточка цели
    let hp = format!("{:.1}", target.get_health());
    let max_hp = format!("{:.1}", target.get_max_health());
    let ping = target.get_ping().to_string();
    let world_name = target.get_world().get_name();
    let mode = format!("{:?}", target.get_gamemode());
    let pos = target.get_position();
    let (px, py, pz) = (
        format!("{:.0}", pos.0),
        format!("{:.0}", pos.1),
        format!("{:.0}", pos.2),
    );

    let info_item = make_item(
        "minecraft:player_head",
        &i18n::tr_args(&lang, "gui.target_info.name", &[("player", &target_name)]),
        NamedColor::Yellow,
        &[
            i18n::tr_args(&lang, "gui.target_info.hp", &[("hp", &hp), ("max_hp", &max_hp)]),
            i18n::tr_args(&lang, "gui.target_info.ping", &[("ping", &ping)]),
            i18n::tr_args(
                &lang,
                "gui.target_info.world",
                &[("world", &world_name), ("mode", &mode)],
            ),
            i18n::tr_args(
                &lang,
                "gui.target_info.coords",
                &[("x", &px), ("y", &py), ("z", &pz)],
            ),
        ],
        false,
    )
    .await;
    gui.set_item(4, info_item).await;

    let target_uuid = target.get_id();

    if page == 0 {
        set_cat(&gui, 10, "minecraft:wind_charge", &i18n::tr(&lang, "gui.cat.physics"), NamedColor::Aqua).await;
        set_cat(&gui, 19, "minecraft:ender_eye", &i18n::tr(&lang, "gui.cat.illusions"), NamedColor::LightPurple).await;
        set_cat(&gui, 28, "minecraft:spyglass", &i18n::tr(&lang, "gui.cat.shaders"), NamedColor::Green).await;

        let apocalypse_on =
            target.get_player_weather().is_some() || target.get_player_time().is_some();

        let buttons = [
            (11, "minecraft:feather", TrollAction::Launch, "troll.launch.lore", NamedColor::Aqua, false),
            (12, "minecraft:slime_ball", TrollAction::Slap, "troll.slap.lore", NamedColor::Red, false),
            (13, "minecraft:packed_ice", TrollAction::ToggleFreeze, "troll.freeze.lore", NamedColor::Blue, target.is_movement_locked()),
            (14, "minecraft:shulker_shell", TrollAction::Levitate, "troll.levitate.lore", NamedColor::LightPurple, false),
            (15, "minecraft:compass", TrollAction::Spin180, "troll.spin.lore", NamedColor::Gold, false),
            (16, "minecraft:snowball", TrollAction::Barrage, "troll.barrage.lore", NamedColor::White, false),

            (20, "minecraft:lava_bucket", TrollAction::FakeLava, "troll.lava.lore", NamedColor::Gold, false),
            (21, "minecraft:lightning_rod", TrollAction::Apocalypse, "troll.apocalypse.lore", NamedColor::DarkAqua, apocalypse_on),
            (22, "minecraft:carved_pumpkin", TrollAction::PumpkinHelmet, "troll.pumpkin.lore", NamedColor::Gold, false),
            (23, "minecraft:creeper_head", TrollAction::FakeCreeper, "troll.creeper.lore", NamedColor::Green, false),
            (24, "minecraft:prismarine_shard", TrollAction::Screamer, "troll.screamer.lore", NamedColor::DarkRed, true),
            (25, "minecraft:blaze_rod", TrollAction::FakeLightning, "troll.lightning.lore", NamedColor::Yellow, false),

            (29, "minecraft:lime_dye", TrollAction::ShaderCreeper, "troll.shader_creeper.lore", NamedColor::Green, target.has_post_effect("minecraft:creeper")),
            (30, "minecraft:fermented_spider_eye", TrollAction::ShaderSpider, "troll.shader_spider.lore", NamedColor::Red, target.has_post_effect("minecraft:spider")),
            (31, "minecraft:ender_pearl", TrollAction::ShaderInvert, "troll.shader_invert.lore", NamedColor::DarkPurple, target.has_post_effect("minecraft:invert")),
            (32, "minecraft:honey_bottle", TrollAction::ShaderBlur, "troll.shader_blur.lore", NamedColor::Aqua, target.has_post_effect("minecraft:blur")),
            (33, "minecraft:brush", TrollAction::ShaderClear, "troll.shader_clear.lore", NamedColor::White, false),
        ];

        for (slot, item_id, action, lore_key, color, glint) in buttons {
            let item = make_item(
                item_id,
                &i18n::tr(&lang, action.title_key()),
                color,
                &[i18n::tr(&lang, lore_key)],
                glint,
            )
            .await;
            gui.set_item(slot, item).await;
        }

        gui.set_item(
            53,
            make_item("minecraft:arrow", &i18n::tr(&lang, "gui.next_page"), NamedColor::Yellow, &[], true).await,
        )
        .await;
    } else {
        set_cat(&gui, 10, "minecraft:lever", &i18n::tr(&lang, "gui.cat.toggles"), NamedColor::Gold).await;
        set_cat(&gui, 19, "minecraft:brewing_stand", &i18n::tr(&lang, "gui.cat.pranks"), NamedColor::Red).await;

        let t = toggles::get(&target_uuid);
        let cursed_on = trolls::is_cursed(&target_uuid);
        let bossbar_on = toggles::has_bossbar(&target_uuid);

        let buttons = [
            (11, "minecraft:slime_block", TrollAction::ToggleSneakSpring, "troll.sneak_spring.lore", NamedColor::Green, t.sneak_spring),
            (12, "minecraft:name_tag", TrollAction::ToggleChatGarble, "troll.chat_garble.lore", NamedColor::LightPurple, t.chat_garble),
            (13, "minecraft:deepslate_diamond_ore", TrollAction::FakeDiamonds, "troll.fake_diamonds.lore", NamedColor::Aqua, false),
            (14, "minecraft:phantom_membrane", TrollAction::ToggleGhost, "troll.ghost.lore", NamedColor::Gray, t.ghost_hide_others),

            (20, "minecraft:ender_eye", TrollAction::HijackCamera, "troll.camera.lore", NamedColor::DarkPurple, false),
            (21, "minecraft:dragon_head", TrollAction::ToggleBossBar, "troll.bossbar.lore", NamedColor::DarkRed, bossbar_on),
            (22, "minecraft:wither_skeleton_skull", TrollAction::ToggleCurse, "troll.curse.lore", NamedColor::DarkRed, cursed_on),
            (23, "minecraft:command_block", TrollAction::FakeDialog, "troll.dialog.lore", NamedColor::Red, false),
            (24, "minecraft:dropper", TrollAction::DropItem, "troll.drop.lore", NamedColor::Yellow, false),
            (25, "minecraft:spider_eye", TrollAction::Dizzy, "troll.dizzy.lore", NamedColor::DarkPurple, false),
            (29, "minecraft:note_block", TrollAction::SpookySound, "troll.sound.lore", NamedColor::Green, false),
        ];

        for (slot, item_id, action, lore_key, color, glint) in buttons {
            let item = make_item(
                item_id,
                &i18n::tr(&lang, action.title_key()),
                color,
                &[i18n::tr(&lang, lore_key)],
                glint,
            )
            .await;
            gui.set_item(slot, item).await;
        }

        gui.set_item(
            45,
            make_item("minecraft:arrow", &i18n::tr(&lang, "gui.prev_page"), NamedColor::Yellow, &[], true).await,
        )
        .await;
    }

    // Общая нижняя панель
    gui.set_item(
        47,
        make_item(
            "minecraft:milk_bucket",
            &i18n::tr(&lang, "gui.cleanse.name"),
            NamedColor::Green,
            &[i18n::tr(&lang, "gui.cleanse.lore")],
            false,
        )
        .await,
    )
    .await;

    gui.set_item(
        49,
        make_item(
            "minecraft:barrier",
            &i18n::tr(&lang, "gui.close.name"),
            NamedColor::Red,
            &[i18n::tr(&lang, "gui.close.lore")],
            false,
        )
        .await,
    )
    .await;

    gui.set_item(
        51,
        make_item(
            "minecraft:writable_book",
            &i18n::tr_args(&lang, "gui.lang_btn.name", &[("lang", &lang)]),
            NamedColor::Yellow,
            &[i18n::tr(&lang, "gui.lang_btn.lore")],
            false,
        )
        .await,
    )
    .await;

    if caller.has_open_inventory() {
        caller.close_inventory().await;
    }
    sessions::set_session(&caller.get_id(), target_uuid, target_name, page);
    caller.open_gui(gui).await;
}

async fn set_cat(gui: &Gui, slot: u32, item_id: &str, name: &str, color: NamedColor) {
    gui.set_item(slot, make_item(item_id, name, color, &[], false).await)
        .await;
}

async fn make_filler() -> ItemStack {
    let item = ItemStack::new("minecraft:gray_stained_glass_pane", 1);
    item.set_custom_name(Some(TextComponent::text(" "))).await;
    item
}

async fn make_item(
    registry_key: &str,
    name: &str,
    color: NamedColor,
    lore: &[String],
    glint: bool,
) -> ItemStack {
    let item = ItemStack::new(registry_key, 1);
    let title = TextComponent::text(name)
        .color_named(color)
        .bold(true)
        .italic(false);
    item.set_custom_name(Some(title)).await;

    let lore_components: Vec<TextComponent> = lore
        .iter()
        .map(|line| {
            TextComponent::text(line)
                .color_named(NamedColor::Gray)
                .italic(false)
        })
        .collect();
    item.set_lore(lore_components).await;

    if glint {
        item.set_enchantment_glint_override(Some(true)).await;
    }
    item
}

struct GuiClickHandler;

impl EventHandler<InventoryClickEvent> for GuiClickHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, InventoryClickEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.window_type != Some(Screen::Generic9x6) {
            return;
        }

        let caller_uuid = ev.player.get_id();
        let Some(session) = sessions::get_session(&caller_uuid) else {
            return;
        };

        let raw_slot = ev.raw_slot;
        ev.cancelled = true;
        let _ = event.set(ev);

        let Some(caller) = server.get_player_by_uuid(caller_uuid) else {
            return;
        };

        if raw_slot == 49 {
            sessions::clear_session(&caller_uuid);
            caller.close_inventory().await;
            return;
        }

        let Some(target) = server.get_player_by_uuid(session.target_uuid) else {
            let caller_lang = i18n::resolve_player_lang(&caller);
            let msg = i18n::tr_args(
                &caller_lang,
                "troll.target_offline",
                &[("player", &session.target_name)],
            );
            caller.send_system_message(text::error(&msg), false);
            sessions::clear_session(&caller_uuid);
            caller.close_inventory().await;
            return;
        };

        if raw_slot == 53 && session.page == 0 {
            open_troll_gui(&caller, &target, 1).await;
            return;
        }
        if raw_slot == 45 && session.page == 1 {
            open_troll_gui(&caller, &target, 0).await;
            return;
        }

        if raw_slot == 51 {
            let current = i18n::resolve_player_lang(&caller);
            let langs = i18n::available_langs();
            if !langs.is_empty() {
                let idx = langs.iter().position(|l| l == &current).unwrap_or(0);
                let next = &langs[(idx + 1) % langs.len()];
                i18n::set_player_lang(&caller, Some(next));
                open_troll_gui(&caller, &target, session.page).await;
            }
            return;
        }

        let Some(action) = TrollAction::from_slot(session.page, raw_slot) else {
            return;
        };

        let caller_lang = i18n::resolve_player_lang(&caller);
        trolls::execute(action, Caller::Player(&caller), &server, &target, &caller_lang).await;

        if matches!(
            action,
            TrollAction::ToggleFreeze
                | TrollAction::Apocalypse
                | TrollAction::ToggleCurse
                | TrollAction::ShaderCreeper
                | TrollAction::ShaderSpider
                | TrollAction::ShaderInvert
                | TrollAction::ShaderBlur
                | TrollAction::ShaderClear
                | TrollAction::ToggleSneakSpring
                | TrollAction::ToggleChatGarble
                | TrollAction::ToggleGhost
                | TrollAction::ToggleBossBar
                | TrollAction::Cleanse
        ) {
            open_troll_gui(&caller, &target, session.page).await;
        }
    }
}

struct GuiCloseHandler;

impl EventHandler<InventoryCloseEvent> for GuiCloseHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryCloseEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.window_type == Some(Screen::Generic9x6) {
            sessions::clear_session(&ev.player.get_id());
        }
    }
}

struct PlayerLeaveCleanupHandler;

impl EventHandler<PlayerLeaveEvent> for PlayerLeaveCleanupHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(ev) = event.get() else { return };
        let uuid = ev.player.get_id();
        sessions::clear_session(&uuid);
        trolls::cancel_curse(&uuid);
        toggles::clear_all_for(&uuid);
        if let Some(bar) = toggles::take_bossbar(&uuid) {
            bar.remove_all().await;
        }
    }
}

struct GhostJoinHandler;

impl EventHandler<PlayerJoinEvent> for GhostJoinHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(ev) = event.get() else { return };
        let joined_id_str = ev.player.get_id().to_string();
        let viewers = toggles::ghost_viewer_uuids();
        if viewers.is_empty() {
            return;
        }
        for p in server.get_all_players() {
            let pid = p.get_id().to_string();
            if pid != joined_id_str && viewers.contains(&pid) {
                if let Some(joined) = server.get_player_by_uuid(ev.player.get_id()) {
                    p.hide_player(joined);
                }
            }
        }
    }
}

struct DialogPrankHandler;

impl EventHandler<DialogClickActionEvent> for DialogPrankHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, DialogClickActionEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.id != DIALOG_PRANK_ID {
            return;
        }
        ev.cancelled = true;
        let lang = i18n::resolve_player_lang(&ev.player);
        ev.player.play_custom_sound(
            "minecraft:block.anvil.land",
            SoundCategory::Players,
            0.8,
            1.2,
        );
        ev.player.send_system_message(
            text::success(&i18n::tr(&lang, "troll.dialog.pranked")),
            false,
        );
        let _ = event.set(ev);
    }
}

struct SneakSpringHandler;

impl EventHandler<PlayerToggleSneakEvent> for SneakSpringHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerToggleSneakEvent>) {
        let Ok(ev) = event.get() else { return };
        if !ev.is_sneaking {
            return;
        }
        if !toggles::get(&ev.player.get_id()).sneak_spring {
            return;
        }
        ev.player.set_velocity((0.0, 1.15, 0.0));
        ev.player.play_custom_sound(
            "minecraft:entity.slime.jump",
            SoundCategory::Players,
            0.9,
            1.3,
        );
    }
}

struct ChatGarbleHandler;

impl EventHandler<PlayerChatEvent> for ChatGarbleHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerChatEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if !toggles::get(&ev.player.get_id()).chat_garble {
            return;
        }

        const PHRASES: &[&str] = &[
            "I love creepers! ♥",
            "Meow :3",
            "Can someone hug a Warden for me?",
            "I definitely didn't dig straight down...",
        ];

        ev.message = if trolls::next_rand(2) == 0 {
            ev.message.chars().rev().collect()
        } else {
            PHRASES[trolls::next_rand(PHRASES.len())].to_string()
        };
        let _ = event.set(ev);
    }
}

struct FakeDiamondBreakHandler;

impl EventHandler<BlockBreakEvent> for FakeDiamondBreakHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockBreakEvent>) {
        let Ok(mut ev) = event.get() else { return };
        let Some(ref player) = ev.player else { return };

        let uuid = player.get_id();
        let pos = ev.block_pos;

        let matched = toggles::update(&uuid, |t| {
            if let Some(idx) = t.fake_diamond_blocks.iter().position(|p| p.x == pos.x && p.y == pos.y && p.z == pos.z) {
                t.fake_diamond_blocks.remove(idx);
                true
            } else {
                false
            }
        })
        .unwrap_or(false);

        if !matched {
            return;
        }

        ev.cancelled = true;
        ev.should_drop = false;

        let lang = i18n::resolve_player_lang(player);
        player.reset_block_change(pos);
        player.play_custom_sound(
            "minecraft:entity.witch.celebrate",
            SoundCategory::Hostile,
            1.0,
            1.1,
        );
        player.show_actionbar(
            TextComponent::text(&i18n::tr(&lang, "troll.fake_diamonds.victim"))
                .color_named(NamedColor::Aqua)
                .bold(true),
        );

        let _ = event.set(ev);
    }
}