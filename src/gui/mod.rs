use std::sync::Arc;

use pumpkin_plugin_api_v0_2::{
    Context, Inventory, ItemStack, Player, Screen, Server, TextComponent,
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
    config, i18n,
    permissions::{PERM_ADMIN, PERM_EXEMPT},
    sessions::{self, SessionKind},
    text, toggles,
    trolls::{self, ActionKind, Caller, DIALOG_PRANK_ID, TrollAction},
};

const PICKER_SLOTS: [u32; 28] = [
    10, 11, 12, 13, 14, 15, 16,
    19, 20, 21, 22, 23, 24, 25,
    28, 29, 30, 31, 32, 33, 34,
    37, 38, 39, 40, 41, 42, 43,
];

const TROLL_CONTENT_SLOTS: [u32; 21] = [
    10, 11, 12, 13, 14, 15, 16,
    19, 20, 21, 22, 23, 24, 25,
    28, 29, 30, 31, 32, 33, 34,
];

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

pub async fn open_player_picker(caller: &Player, server: &Server, page: u8) {
    let lang = i18n::resolve_player_lang(caller);
    let title = TextComponent::text(&i18n::tr(&lang, "picker.title_static"))
        .color_named(NamedColor::Gold)
        .bold(true);

    let gui = Gui::new(Screen::Generic9x6, title);
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    let border_item = make_pane("minecraft:gray_stained_glass_pane").await;
    for slot in 0..54u32 {
        if PICKER_SLOTS.contains(&slot) || matches!(slot, 45 | 49 | 51 | 53) {
            continue;
        }
        gui.set_item(slot, border_item.clone().await).await;
    }

    let inv = Arc::new(gui.get_inventory().await);
    let (actual_page, targets) = fill_picker_in_inv(&inv, caller, server, page).await;

    reopen_gui(
        caller,
        gui,
        SessionKind::PlayerPicker {
            page: actual_page,
            targets,
            inv,
        },
    )
    .await;
}

async fn fill_picker_in_inv(
    inv: &Inventory,
    caller: &Player,
    server: &Server,
    page: u8,
) -> (u8, Vec<(pumpkin_plugin_api_v0_2::uuid::Uuid, String)>) {
    let lang = i18n::resolve_player_lang(caller);
    let caller_is_admin = caller.has_permission(PERM_ADMIN.to_string()).await;
    let caller_key = i18n::uuid_key(&caller.get_id());

    let mut online = server.get_all_players();
    online.sort_by(|a, b| a.get_name().to_lowercase().cmp(&b.get_name().to_lowercase()));

    let per_page = PICKER_SLOTS.len();
    let total_pages = online.len().div_ceil(per_page).max(1) as u8;
    let page = page.min(total_pages.saturating_sub(1));

    let start = page as usize * per_page;
    let slice = if start < online.len() {
        &online[start..(start + per_page).min(online.len())]
    } else {
        &[]
    };

    let mut targets = Vec::with_capacity(slice.len());
    let black_pane = make_pane("minecraft:black_stained_glass_pane").await;
    let border_item = make_pane("minecraft:gray_stained_glass_pane").await;

    if slice.is_empty() {
        for &slot in &PICKER_SLOTS {
            let item = if slot == 22 {
                make_item("minecraft:barrier", &i18n::tr(&lang, "picker.empty"), NamedColor::Red, &[], false).await
            } else {
                black_pane.clone().await
            };
            inv.set_item(slot, Some(item)).await;
        }
    } else {
        for (idx, &slot) in PICKER_SLOTS.iter().enumerate() {
            let Some(p) = slice.get(idx) else {
                inv.set_item(slot, Some(black_pane.clone().await)).await;
                continue;
            };
            let p_uuid = p.get_id();
            let p_name = p.get_name();
            let ping = p.get_ping().to_string();
            let world_name = p.get_world().get_name();

            let is_self = i18n::uuid_key(&p_uuid) == caller_key;
            let is_exempt =
                !is_self && !caller_is_admin && p.has_permission(PERM_EXEMPT.to_string()).await;

            let mut lore = vec![(
                i18n::tr_args(
                    &lang,
                    "picker.player_lore_world",
                    &[("world", &world_name), ("ping", &ping)],
                ),
                NamedColor::Gray,
            )];
            if is_exempt {
                lore.push((i18n::tr(&lang, "picker.player_lore_exempt"), NamedColor::Red));
            } else {
                lore.push((i18n::tr(&lang, "picker.player_lore_click"), NamedColor::Green));
            }

            let head = make_item_colored_lore(
                "minecraft:player_head",
                &p_name,
                if is_exempt { NamedColor::Red } else { NamedColor::Yellow },
                &lore,
                false,
            )
            .await;
            inv.set_item(slot, Some(head)).await;
            targets.push((p_uuid, p_name));
        }
    }

    let prev_item = if page > 0 {
        make_item(
            "minecraft:arrow",
            &format!("{} ({}/{})", i18n::tr(&lang, "gui.prev_page"), page, total_pages),
            NamedColor::Yellow,
            &[],
            true,
        )
        .await
    } else {
        border_item.clone().await
    };
    inv.set_item(45, Some(prev_item)).await;

    let next_item = if page + 1 < total_pages {
        make_item(
            "minecraft:arrow",
            &format!("{} ({}/{})", i18n::tr(&lang, "gui.next_page"), page + 2, total_pages),
            NamedColor::Yellow,
            &[],
            true,
        )
        .await
    } else {
        border_item
    };
    inv.set_item(53, Some(next_item)).await;

    inv.set_item(
        49,
        Some(
            make_item(
                "minecraft:barrier",
                &i18n::tr(&lang, "gui.close.name"),
                NamedColor::Red,
                &[(i18n::tr(&lang, "gui.close.lore"), NamedColor::Gray)],
                false,
            )
            .await,
        ),
    )
    .await;

    inv.set_item(
        51,
        Some(
            make_item(
                "minecraft:writable_book",
                &i18n::tr_args(&lang, "gui.lang_btn.name", &[("lang", &lang)]),
                NamedColor::Yellow,
                &[(i18n::tr(&lang, "gui.lang_btn.lore"), NamedColor::Gray)],
                false,
            )
            .await,
        ),
    )
    .await;

    (page, targets)
}

pub async fn open_troll_gui(caller: &Player, target: &Player, page: u8) {
    let page = page.min(1);
    let lang = i18n::resolve_player_lang(caller);
    let target_name = target.get_name();
    let target_uuid = target.get_id();

    let title = TextComponent::text(&i18n::tr_args(
        &lang,
        "gui.title_static",
        &[("player", &target_name)],
    ))
    .color_named(NamedColor::Gold)
    .bold(true);

    let gui = Gui::new(Screen::Generic9x6, title);
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    let border_pane = make_pane("minecraft:gray_stained_glass_pane").await;
    let inner_pane = make_pane("minecraft:black_stained_glass_pane").await;

    // Статическая рамка (никогда не меняется при смене страниц и языка)
    for slot in 0..54u32 {
        if slot == 4
            || TROLL_CONTENT_SLOTS.contains(&slot)
            || matches!(slot, 45 | 47 | 49 | 51 | 52 | 53)
        {
            continue;
        }
        let is_border = slot < 9 || slot >= 45 || slot % 9 == 0 || slot % 9 == 8;
        let pane = if is_border { &border_pane } else { &inner_pane };
        gui.set_item(slot, pane.clone().await).await;
    }

    let inv = Arc::new(gui.get_inventory().await);
    fill_troll_page_in_inv(&inv, target, page, &lang, true).await;

    reopen_gui(
        caller,
        gui,
        SessionKind::TrollTarget {
            target_uuid,
            target_name,
            page,
            inv,
        },
    )
    .await;
}

/// Полная перерисовка содержимого внутри уже открытого окна (используется и при старте, и при смене страницы/языка)
async fn fill_troll_page_in_inv(
    inv: &Inventory,
    target: &Player,
    page: u8,
    lang: &str,
    refresh_bottom_static: bool,
) {
    let cfg = config::get();
    let inner_pane = make_pane("minecraft:black_stained_glass_pane").await;
    let border_pane = make_pane("minecraft:gray_stained_glass_pane").await;

    inv.set_item(4, Some(build_target_info_item(target, lang).await))
        .await;

    for &slot in &TROLL_CONTENT_SLOTS {
        if let Some(item) = build_content_slot_item(target, page, slot, lang, &cfg).await {
            inv.set_item(slot, Some(item)).await;
        } else {
            inv.set_item(slot, Some(inner_pane.clone().await)).await;
        }
    }

    if page == 0 {
        inv.set_item(
            45,
            Some(
                make_item(
                    "minecraft:player_head",
                    &i18n::tr(lang, "gui.back_picker"),
                    NamedColor::Yellow,
                    &[],
                    false,
                )
                .await,
            ),
        )
        .await;
        inv.set_item(
            53,
            Some(
                make_item(
                    "minecraft:arrow",
                    &format!("{} (2/2)", i18n::tr(lang, "gui.next_page")),
                    NamedColor::Yellow,
                    &[],
                    true,
                )
                .await,
            ),
        )
        .await;
    } else {
        inv.set_item(
            45,
            Some(
                make_item(
                    "minecraft:arrow",
                    &format!("{} (1/2)", i18n::tr(lang, "gui.prev_page")),
                    NamedColor::Yellow,
                    &[],
                    true,
                )
                .await,
            ),
        )
        .await;
        inv.set_item(53, Some(border_pane)).await;
    }

    if refresh_bottom_static {
        inv.set_item(
            47,
            Some(build_action_item(TrollAction::Cleanse, target, lang, &cfg).await),
        )
        .await;
        inv.set_item(
            49,
            Some(
                make_item(
                    "minecraft:barrier",
                    &i18n::tr(lang, "gui.close.name"),
                    NamedColor::Red,
                    &[(i18n::tr(lang, "gui.close.lore"), NamedColor::Gray)],
                    false,
                )
                .await,
            ),
        )
        .await;
        inv.set_item(
            51,
            Some(
                make_item(
                    "minecraft:writable_book",
                    &i18n::tr_args(lang, "gui.lang_btn.name", &[("lang", lang)]),
                    NamedColor::Yellow,
                    &[(i18n::tr(lang, "gui.lang_btn.lore"), NamedColor::Gray)],
                    false,
                )
                .await,
            ),
        )
        .await;
        inv.set_item(
            52,
            Some(
                make_item(
                    "minecraft:ender_chest",
                    &i18n::tr(lang, "gui.random.name"),
                    NamedColor::LightPurple,
                    &[(i18n::tr(lang, "gui.random.lore"), NamedColor::Gray)],
                    true,
                )
                .await,
            ),
        )
        .await;
    }
}

async fn build_content_slot_item(
    target: &Player,
    page: u8,
    slot: u32,
    lang: &str,
    cfg: &config::PluginConfig,
) -> Option<ItemStack> {
    if page == 0 {
        match slot {
            10 => {
                return Some(
                    make_cat_item(
                        "minecraft:wind_charge",
                        &i18n::tr(lang, "gui.cat.physics"),
                        NamedColor::Aqua,
                    )
                    .await,
                );
            }
            19 => {
                return Some(
                    make_cat_item(
                        "minecraft:ender_eye",
                        &i18n::tr(lang, "gui.cat.illusions"),
                        NamedColor::LightPurple,
                    )
                    .await,
                );
            }
            28 => {
                return Some(
                    make_cat_item(
                        "minecraft:spyglass",
                        &i18n::tr(lang, "gui.cat.shaders"),
                        NamedColor::Green,
                    )
                    .await,
                );
            }
            _ => {}
        }
    } else {
        match slot {
            10 => {
                return Some(
                    make_cat_item(
                        "minecraft:lever",
                        &i18n::tr(lang, "gui.cat.toggles"),
                        NamedColor::Gold,
                    )
                    .await,
                );
            }
            19 => {
                return Some(
                    make_cat_item(
                        "minecraft:brewing_stand",
                        &i18n::tr(lang, "gui.cat.pranks"),
                        NamedColor::Red,
                    )
                    .await,
                );
            }
            _ => {}
        }
    }

    if let Some(&action) = TrollAction::ALL
        .iter()
        .find(|a| a.meta().page == page && a.meta().slot == slot)
    {
        return Some(build_action_item(action, target, lang, cfg).await);
    }

    None
}

async fn reopen_gui(caller: &Player, gui: Gui, session: SessionKind) {
    let caller_uuid = caller.get_id();
    if caller.has_open_inventory() {
        sessions::mark_reopening(&caller_uuid);
        caller.close_inventory().await;
    }
    sessions::set_session(&caller_uuid, session);
    caller.open_gui(gui).await;
}

/// Быстрое обновление только тумблеров и карточки цели без перерисовки страницы
async fn refresh_troll_gui_in_place(inv: &Inventory, target: &Player, page: u8, lang: &str) {
    let cfg = config::get();
    inv.set_item(4, Some(build_target_info_item(target, lang).await))
        .await;

    for &action in TrollAction::ALL {
        let meta = action.meta();
        if meta.page == page && matches!(meta.kind, ActionKind::Toggle | ActionKind::Shader) {
            inv.set_item(
                meta.slot,
                Some(build_action_item(action, target, lang, &cfg).await),
            )
            .await;
        }
    }
}

async fn build_target_info_item(target: &Player, lang: &str) -> ItemStack {
    let target_name = target.get_name();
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

    let mut active_tags = Vec::new();
    for &action in TrollAction::ALL {
        let meta = action.meta();
        if matches!(meta.kind, ActionKind::Toggle | ActionKind::Shader)
            && action.is_active_for(target)
        {
            active_tags.push(i18n::tr(lang, meta.title_key));
        }
    }
    let active_str = if active_tags.is_empty() {
        i18n::tr(lang, "gui.target_info.none")
    } else {
        active_tags.join(", ")
    };

    make_item_colored_lore(
        "minecraft:player_head",
        &i18n::tr_args(lang, "gui.target_info.name", &[("player", &target_name)]),
        NamedColor::Yellow,
        &[
            (
                i18n::tr_args(lang, "gui.target_info.hp", &[("hp", &hp), ("max_hp", &max_hp)]),
                NamedColor::Gray,
            ),
            (
                i18n::tr_args(lang, "gui.target_info.ping", &[("ping", &ping)]),
                NamedColor::Gray,
            ),
            (
                i18n::tr_args(
                    lang,
                    "gui.target_info.world",
                    &[("world", &world_name), ("mode", &mode)],
                ),
                NamedColor::Gray,
            ),
            (
                i18n::tr_args(
                    lang,
                    "gui.target_info.coords",
                    &[("x", &px), ("y", &py), ("z", &pz)],
                ),
                NamedColor::Gray,
            ),
            (
                i18n::tr_args(lang, "gui.target_info.active", &[("list", &active_str)]),
                if active_tags.is_empty() {
                    NamedColor::DarkGray
                } else {
                    NamedColor::Gold
                },
            ),
        ],
        false,
    )
    .await
}

async fn build_action_item(
    action: TrollAction,
    target: &Player,
    lang: &str,
    cfg: &config::PluginConfig,
) -> ItemStack {
    let meta = action.meta();
    let mut lore = vec![(i18n::tr(lang, meta.lore_key), NamedColor::Gray)];

    if let Some(secs) = action.duration_hint_secs(cfg) {
        let secs_str = secs.to_string();
        lore.push((
            i18n::tr_args(lang, "gui.duration", &[("secs", &secs_str)]),
            NamedColor::Yellow,
        ));
    }

    let is_toggle = matches!(meta.kind, ActionKind::Toggle | ActionKind::Shader);
    let active = is_toggle && action.is_active_for(target);
    if is_toggle {
        if active {
            lore.push((i18n::tr(lang, "gui.status.on"), NamedColor::Green));
        } else {
            lore.push((i18n::tr(lang, "gui.status.off"), NamedColor::DarkGray));
        }
    }

    let glint = active || action == TrollAction::Screamer;
    make_item_colored_lore(
        meta.item_id,
        &i18n::tr(lang, meta.title_key),
        meta.color,
        &lore,
        glint,
    )
    .await
}

fn named_color_code(color: NamedColor) -> &'static str {
    match color {
        NamedColor::Aqua => "§b",
        NamedColor::LightPurple => "§d",
        NamedColor::Green => "§a",
        NamedColor::Gold => "§6",
        NamedColor::Red => "§c",
        NamedColor::Yellow => "§e",
        NamedColor::Gray => "§7",
        NamedColor::DarkGray => "§8",
        _ => "§f",
    }
}

async fn make_cat_item(item_id: &str, name: &str, color: NamedColor) -> ItemStack {
    let item = ItemStack::new(item_id, 1);
    let legacy_name = format!("§r{cc}§l{name}", cc = named_color_code(color));
    item.set_custom_name(Some(TextComponent::text(&legacy_name)))
        .await;

    item.set_lore(vec![
        TextComponent::text("──────────")
            .color_named(color)
            .bold(true)
            .italic(false),
    ])
    .await;

    item
}

async fn make_pane(item_id: &str) -> ItemStack {
    let item = ItemStack::new(item_id, 1);
    item.set_custom_name(Some(TextComponent::text(" "))).await;
    item
}

async fn make_item(
    registry_key: &str,
    name: &str,
    color: NamedColor,
    lore: &[(String, NamedColor)],
    glint: bool,
) -> ItemStack {
    make_item_colored_lore(registry_key, name, color, lore, glint).await
}

async fn make_item_colored_lore(
    registry_key: &str,
    name: &str,
    color: NamedColor,
    lore: &[(String, NamedColor)],
    glint: bool,
) -> ItemStack {
    let item = ItemStack::new(registry_key, 1);
    let title = TextComponent::text(name)
        .color_named(color)
        .bold(true)
        .italic(false);
    item.set_custom_name(Some(title)).await;

    if !lore.is_empty() {
        let lore_components: Vec<TextComponent> = lore
            .iter()
            .map(|(line, c)| TextComponent::text(line).color_named(*c).italic(false))
            .collect();
        item.set_lore(lore_components).await;
    }

    if glint {
        item.set_enchantment_glint_override(Some(true)).await;
    }
    item
}

fn play_ui_click(caller: &Player) {
    if config::get().play_gui_sounds {
        caller.play_custom_sound("minecraft:ui.button.click", SoundCategory::Ui, 0.5, 1.0);
    }
}

struct GuiClickHandler;

impl EventHandler<InventoryClickEvent> for GuiClickHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, InventoryClickEvent>) {
        if !sessions::has_any() {
            return;
        }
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
            play_ui_click(&caller);
            sessions::clear_session(&caller_uuid);
            caller.close_inventory().await;
            return;
        }

        match session {
            SessionKind::PlayerPicker { page, targets, inv } => {
                if raw_slot == 45 && page > 0 {
                    play_ui_click(&caller);
                    let (new_page, new_targets) =
                        fill_picker_in_inv(&inv, &caller, &server, page - 1).await;
                    sessions::set_picker_state(&caller_uuid, new_page, new_targets);
                    return;
                }
                if raw_slot == 53 {
                    play_ui_click(&caller);
                    let (new_page, new_targets) =
                        fill_picker_in_inv(&inv, &caller, &server, page + 1).await;
                    sessions::set_picker_state(&caller_uuid, new_page, new_targets);
                    return;
                }
                if raw_slot == 51 {
                    play_ui_click(&caller);
                    cycle_language(&caller);
                    let (new_page, new_targets) =
                        fill_picker_in_inv(&inv, &caller, &server, page).await;
                    sessions::set_picker_state(&caller_uuid, new_page, new_targets);
                    return;
                }
                if raw_slot >= 0
                    && let Some(idx) = PICKER_SLOTS.iter().position(|&s| s == raw_slot as u32)
                    && let Some((target_uuid, target_name)) = targets.get(idx)
                {
                    play_ui_click(&caller);
                    let caller_lang = i18n::resolve_player_lang(&caller);
                    let Some(target) = server.get_player_by_uuid(*target_uuid) else {
                        caller.send_system_message(
                            text::error(&i18n::tr_args(
                                &caller_lang,
                                "troll.target_offline",
                                &[("player", target_name)],
                            )),
                            false,
                        );
                        let (new_page, new_targets) =
                            fill_picker_in_inv(&inv, &caller, &server, page).await;
                        sessions::set_picker_state(&caller_uuid, new_page, new_targets);
                        return;
                    };

                    let is_self = i18n::uuid_key(&caller_uuid) == i18n::uuid_key(target_uuid);
                    let caller_admin = caller.has_permission(PERM_ADMIN.to_string()).await;
                    if !is_self
                        && !caller_admin
                        && target.has_permission(PERM_EXEMPT.to_string()).await
                    {
                        caller.send_system_message(
                            text::error(&i18n::tr_args(
                                &caller_lang,
                                "cmd.troll.exempt",
                                &[("player", &target.get_name())],
                            )),
                            false,
                        );
                        return;
                    }

                    open_troll_gui(&caller, &target, 0).await;
                }
            }
            SessionKind::TrollTarget {
                target_uuid,
                target_name,
                page,
                inv,
            } => {
                let caller_lang = i18n::resolve_player_lang(&caller);
                let Some(target) = server.get_player_by_uuid(target_uuid) else {
                    caller.send_system_message(
                        text::error(&i18n::tr_args(
                            &caller_lang,
                            "troll.target_offline",
                            &[("player", &target_name)],
                        )),
                        false,
                    );
                    sessions::clear_session(&caller_uuid);
                    caller.close_inventory().await;
                    return;
                };

                if raw_slot == 45 {
                    play_ui_click(&caller);
                    if page == 0 {
                        // Переход к списку игроков — единственное место, где меняется заголовок
                        open_player_picker(&caller, &server, 0).await;
                    } else {
                        sessions::set_troll_page(&caller_uuid, 0);
                        fill_troll_page_in_inv(&inv, &target, 0, &caller_lang, false).await;
                    }
                    return;
                }
                if raw_slot == 53 && page == 0 {
                    play_ui_click(&caller);
                    sessions::set_troll_page(&caller_uuid, 1);
                    fill_troll_page_in_inv(&inv, &target, 1, &caller_lang, false).await;
                    return;
                }
                if raw_slot == 51 {
                    play_ui_click(&caller);
                    cycle_language(&caller);
                    let new_lang = i18n::resolve_player_lang(&caller);
                    fill_troll_page_in_inv(&inv, &target, page, &new_lang, true).await;
                    return;
                }

                let action = if raw_slot == 52 {
                    TrollAction::pick_random()
                } else if let Some(a) = TrollAction::from_slot(page, raw_slot) {
                    a
                } else {
                    return;
                };

                play_ui_click(&caller);
                trolls::execute(action, Caller::Player(&caller), &server, &target, &caller_lang)
                    .await;

                if action.meta().refreshes_gui {
                    refresh_troll_gui_in_place(&inv, &target, page, &caller_lang).await;
                }
            }
        }
    }
}

fn cycle_language(caller: &Player) {
    let current = i18n::resolve_player_lang(caller);
    let langs = i18n::available_langs();
    if !langs.is_empty() {
        let idx = langs.iter().position(|l| l == &current).unwrap_or(0);
        let next = &langs[(idx + 1) % langs.len()];
        i18n::set_player_lang(caller, Some(next));
    }
}

struct GuiCloseHandler;

impl EventHandler<InventoryCloseEvent> for GuiCloseHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryCloseEvent>) {
        if !sessions::has_any() {
            return;
        }
        let Ok(ev) = event.get() else { return };
        if ev.window_type != Some(Screen::Generic9x6) {
            return;
        }
        let uuid = ev.player.get_id();
        if sessions::take_reopening(&uuid) {
            return;
        }
        sessions::clear_session(&uuid);
    }
}

struct PlayerLeaveCleanupHandler;

impl EventHandler<PlayerLeaveEvent> for PlayerLeaveCleanupHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(ev) = event.get() else { return };
        let uuid = ev.player.get_id();
        sessions::clear_session(&uuid);
        trolls::cancel_curse(&uuid);
        trolls::remove_camera_bat(&server, &uuid);
        toggles::clear_all_for(&uuid);
        if let Some(bar) = toggles::take_bossbar(&uuid) {
            bar.remove_all().await;
        }
    }
}

struct GhostJoinHandler;

impl EventHandler<PlayerJoinEvent> for GhostJoinHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let viewers = toggles::ghost_viewer_keys();
        if viewers.is_empty() {
            return;
        }
        let Ok(ev) = event.get() else { return };
        let joined_uuid = ev.player.get_id();
        let joined_key = i18n::uuid_key(&joined_uuid);

        let Some(joined) = server.get_player_by_uuid(joined_uuid) else {
            return;
        };
        let joined_name = joined.get_name();
        drop(joined);

        for p in server.get_all_players() {
            let pkey = i18n::uuid_key(&p.get_id());
            if pkey != joined_key && viewers.contains(&pkey) {
                if let Some(target_to_hide) = server.get_player_by_name(&joined_name) {
                    p.hide_player(target_to_hide);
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
        if !ev.is_sneaking || !toggles::is_sneak_spring(&ev.player.get_id()) {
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
        if !toggles::is_chat_garble(&ev.player.get_id()) {
            return;
        }

        let lang = i18n::resolve_player_lang(&ev.player);
        ev.message = if trolls::next_rand(2) == 0 {
            ev.message.chars().rev().collect()
        } else {
            const KEYS: [&str; 4] = [
                "troll.chat_garble.phrase_1",
                "troll.chat_garble.phrase_2",
                "troll.chat_garble.phrase_3",
                "troll.chat_garble.phrase_4",
            ];
            i18n::tr(&lang, KEYS[trolls::next_rand(KEYS.len())])
        };
        let _ = event.set(ev);
    }
}

struct FakeDiamondBreakHandler;

impl EventHandler<BlockBreakEvent> for FakeDiamondBreakHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockBreakEvent>) {
        if !toggles::has_any_diamonds() {
            return;
        }
        let Ok(mut ev) = event.get() else { return };
        let Some(ref player) = ev.player else { return };

        let uuid = player.get_id();
        let pos = ev.block_pos;

        if !toggles::try_break_fake_diamond(&uuid, pos) {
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