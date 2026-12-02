use pumpkin_plugin_api_v0_2::{
    Context, ItemStack, Player, Screen, Server, TextComponent,
    common::NamedColor,
    events::{
        DialogClickActionEvent, EventHandler, EventPriority, EventRef, InventoryClickEvent,
        InventoryCloseEvent, PlayerLeaveEvent,
    },
    gui::Gui,
    host::sounds::SoundCategory,
};

use crate::{
    i18n, sessions, text,
    trolls::{self, DIALOG_PRANK_ID, TrollAction},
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
    context.register_event_handler::<DialogClickActionEvent, _>(
        DialogPrankHandler,
        EventPriority::Normal,
        true,
    );
}

pub async fn open_troll_gui(caller: &Player, target: &Player) {
    let lang = i18n::resolve_player_lang(caller);
    let target_name = target.get_name();
    let title = TextComponent::text(&i18n::tr_args(
        &lang,
        "gui.title",
        &[("player", &target_name)],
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

    // Слот 4: подробная карточка цели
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

    // Заголовки категорий
    gui.set_item(
        10,
        make_item(
            "minecraft:wind_charge",
            &i18n::tr(&lang, "gui.cat.physics"),
            NamedColor::Aqua,
            &[],
            false,
        )
        .await,
    )
    .await;
    gui.set_item(
        19,
        make_item(
            "minecraft:ender_eye",
            &i18n::tr(&lang, "gui.cat.illusions"),
            NamedColor::LightPurple,
            &[],
            false,
        )
        .await,
    )
    .await;
    gui.set_item(
        28,
        make_item(
            "minecraft:brewing_stand",
            &i18n::tr(&lang, "gui.cat.chaos"),
            NamedColor::Red,
            &[],
            false,
        )
        .await,
    )
    .await;

    let apocalypse_on =
        target.get_player_weather().is_some() || target.get_player_time().is_some();
    let cursed_on = trolls::is_cursed(&target.get_id());

    let buttons = [
        // Ряд 2: Физика
        (11, "minecraft:feather", TrollAction::Launch, "troll.launch.lore", NamedColor::Aqua, false),
        (12, "minecraft:slime_ball", TrollAction::Slap, "troll.slap.lore", NamedColor::Red, false),
        (13, "minecraft:packed_ice", TrollAction::ToggleFreeze, "troll.freeze.lore", NamedColor::Blue, target.is_movement_locked()),
        (14, "minecraft:shulker_shell", TrollAction::Levitate, "troll.levitate.lore", NamedColor::LightPurple, false),
        (15, "minecraft:compass", TrollAction::Spin180, "troll.spin.lore", NamedColor::Gold, false),
        (16, "minecraft:snowball", TrollAction::Barrage, "troll.barrage.lore", NamedColor::White, false),
        // Ряд 3: Иллюзии
        (20, "minecraft:lava_bucket", TrollAction::FakeLava, "troll.lava.lore", NamedColor::Gold, false),
        (21, "minecraft:lightning_rod", TrollAction::Apocalypse, "troll.apocalypse.lore", NamedColor::DarkAqua, apocalypse_on),
        (22, "minecraft:carved_pumpkin", TrollAction::PumpkinHelmet, "troll.pumpkin.lore", NamedColor::Gold, false),
        (23, "minecraft:creeper_head", TrollAction::FakeCreeper, "troll.creeper.lore", NamedColor::Green, false),
        (24, "minecraft:prismarine_shard", TrollAction::Screamer, "troll.screamer.lore", NamedColor::DarkRed, true),
        (25, "minecraft:blaze_rod", TrollAction::FakeLightning, "troll.lightning.lore", NamedColor::Yellow, false),
        // Ряд 4: Хаос и пранки
        (29, "minecraft:spider_eye", TrollAction::Dizzy, "troll.dizzy.lore", NamedColor::DarkPurple, false),
        (30, "minecraft:dropper", TrollAction::DropItem, "troll.drop.lore", NamedColor::Yellow, false),
        (31, "minecraft:wither_skeleton_skull", TrollAction::ToggleCurse, "troll.curse.lore", NamedColor::DarkRed, cursed_on),
        (32, "minecraft:command_block", TrollAction::FakeDialog, "troll.dialog.lore", NamedColor::Red, false),
        (33, "minecraft:note_block", TrollAction::SpookySound, "troll.sound.lore", NamedColor::Green, false),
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

    // Нижняя панель (ряд 6)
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
    sessions::set_session(&caller.get_id(), target.get_id(), target_name);
    caller.open_gui(gui).await;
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

        // Слот 51: циклическое переключение языка с мгновенной перерисовкой GUI
        if raw_slot == 51 {
            let current = i18n::resolve_player_lang(&caller);
            let langs = i18n::available_langs();
            if !langs.is_empty() {
                let idx = langs.iter().position(|l| l == &current).unwrap_or(0);
                let next = &langs[(idx + 1) % langs.len()];
                i18n::set_player_lang(&caller, Some(next));
                open_troll_gui(&caller, &target).await;
            }
            return;
        }

        let Some(action) = TrollAction::from_slot(raw_slot) else {
            return;
        };

        let caller_lang = i18n::resolve_player_lang(&caller);
        trolls::execute(action, &caller, &target, &caller_lang).await;

        // Перерисовываем GUI для переключателей, чтобы обновился glint статуса
        if matches!(
            action,
            TrollAction::ToggleFreeze
                | TrollAction::Apocalypse
                | TrollAction::ToggleCurse
                | TrollAction::Cleanse
        ) {
            open_troll_gui(&caller, &target).await;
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