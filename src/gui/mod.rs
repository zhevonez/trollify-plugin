use pumpkin_plugin_api_v0_2::{
    Context, ItemStack, Player, Screen, Server, TextComponent,
    common::NamedColor,
    events::{
        EventHandler, EventPriority, EventRef, InventoryClickEvent, InventoryCloseEvent,
        PlayerLeaveEvent,
    },
    gui::Gui,
};

use crate::{
    i18n, sessions, text,
    trolls::{self, TrollAction},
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

    let gui = Gui::new(Screen::Generic9x3, title);
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    let filler = make_filler().await;
    for slot in 0..27u32 {
        gui.set_item(slot, filler.clone().await).await;
    }

    // Слот 4: информация о цели
    let hp = format!("{:.1}", target.get_health());
    let max_hp = format!("{:.1}", target.get_max_health());
    let ping = target.get_ping().to_string();
    let info_item = make_item(
        "minecraft:player_head",
        &i18n::tr_args(&lang, "gui.target_info.name", &[("player", &target_name)]),
        NamedColor::Yellow,
        &[
            i18n::tr_args(&lang, "gui.target_info.hp", &[("hp", &hp), ("max_hp", &max_hp)]),
            i18n::tr_args(&lang, "gui.target_info.ping", &[("ping", &ping)]),
        ],
        false,
    )
    .await;
    gui.set_item(4, info_item).await;

    // Ряд 2 (слоты 9..=17): 9 кнопок троллинга
    let buttons = [
        (9, "minecraft:feather", TrollAction::Launch, "troll.launch.lore", NamedColor::Aqua, false),
        (10, "minecraft:creeper_head", TrollAction::FakeCreeper, "troll.creeper.lore", NamedColor::Green, false),
        (11, "minecraft:slime_ball", TrollAction::Slap, "troll.slap.lore", NamedColor::Red, false),
        (12, "minecraft:packed_ice", TrollAction::ToggleFreeze, "troll.freeze.lore", NamedColor::Blue, target.is_movement_locked()),
        (13, "minecraft:spider_eye", TrollAction::Dizzy, "troll.dizzy.lore", NamedColor::DarkPurple, false),
        (14, "minecraft:shulker_shell", TrollAction::Levitate, "troll.levitate.lore", NamedColor::LightPurple, false),
        (15, "minecraft:compass", TrollAction::Spin180, "troll.spin.lore", NamedColor::Gold, false),
        (16, "minecraft:dropper", TrollAction::DropItem, "troll.drop.lore", NamedColor::Yellow, false),
        (17, "minecraft:carved_pumpkin", TrollAction::Screamer, "troll.screamer.lore", NamedColor::DarkRed, true),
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

    // Слот 22: закрытие меню
    let close_item = make_item(
        "minecraft:barrier",
        &i18n::tr(&lang, "gui.close.name"),
        NamedColor::Red,
        &[i18n::tr(&lang, "gui.close.lore")],
        false,
    )
    .await;
    gui.set_item(22, close_item).await;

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
        if ev.window_type != Some(Screen::Generic9x3) {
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

        if raw_slot == 22 {
            sessions::clear_session(&caller_uuid);
            caller.close_inventory().await;
            return;
        }

        let Some(action) = TrollAction::from_slot(raw_slot) else {
            return;
        };

        let caller_lang = i18n::resolve_player_lang(&caller);
        let Some(target) = server.get_player_by_uuid(session.target_uuid) else {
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

        trolls::execute(action, &caller, &target, &caller_lang).await;

        // Для переключателя заморозки обновляем иконку в слоте 12, чтобы сразу видеть статус
        if action == TrollAction::ToggleFreeze {
            open_troll_gui(&caller, &target).await;
        }
    }
}

struct GuiCloseHandler;

impl EventHandler<InventoryCloseEvent> for GuiCloseHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryCloseEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.window_type == Some(Screen::Generic9x3) {
            sessions::clear_session(&ev.player.get_id());
        }
    }
}

struct PlayerLeaveCleanupHandler;

impl EventHandler<PlayerLeaveEvent> for PlayerLeaveCleanupHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(ev) = event.get() else { return };
        sessions::clear_session(&ev.player.get_id());
    }
}