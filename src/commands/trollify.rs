use pumpkin_plugin_api_v0_2::{
    Server, TextComponent,
    command::{
        Arg, CommandError, CommandSender, CommandSuggestion, CommandSuggestions, ConsumedArgs,
        SuggestionRequest,
    },
    commands::{CommandHandler, CommandSuggestionHandler},
    common::NamedColor,
};

use crate::{
    config, i18n,
    permissions::{PERM_ADMIN, PERM_USE},
    stats, text,
    trolls::TrollAction,
    updater::{self, UpdateStatus},
};

pub struct AboutCommand;

impl CommandHandler for AboutCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = i18n::resolve_sender_lang(&sender);
        let version = env!("CARGO_PKG_VERSION");
        let authors = env!("CARGO_PKG_AUTHORS").replace(':', ", ");

        let header = text::prefix().add_child(
            TextComponent::text(&i18n::tr_args(&lang, "about.header", &[("version", version)]))
                .color_named(NamedColor::Gold)
                .bold(true),
        );
        sender.send_message(header);
        sender.send_message(text::accent(
            &format!("  {}", i18n::tr(&lang, "about.author")),
            &authors,
        ));
        sender.send_message(text::info(&format!(
            "  {}",
            i18n::tr(&lang, "about.description")
        )));
        sender.send_message(text::info(&i18n::tr(&lang, "about.hint")));
        Ok(1)
    }
}

pub struct HelpCommand;

impl CommandHandler for HelpCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = i18n::resolve_sender_lang(&sender);
        let langs = i18n::available_langs().join(", ");
        let is_admin = sender.is_console()
            || sender.has_permission(PERM_ADMIN.to_string()).await;
        let can_use = is_admin || sender.has_permission(PERM_USE.to_string()).await;

        sender.send_message(
            text::prefix().add_child(
                TextComponent::text(&i18n::tr(&lang, "help.title"))
                    .color_named(NamedColor::Gold)
                    .bold(true),
            ),
        );

        let mut lines: Vec<(&str, String)> = Vec::new();
        if can_use {
            lines.push(("/troll", i18n::tr(&lang, "help.troll_picker")));
            lines.push(("/troll <player|all> [action|random]", i18n::tr(&lang, "help.troll")));
            lines.push(("/trollify top", i18n::tr(&lang, "help.top")));
        }
        lines.push(("/trollify [about]", i18n::tr(&lang, "help.about")));
        lines.push(("/trollify help", i18n::tr(&lang, "help.help")));
        lines.push((
            "/trollify lang <code>",
            i18n::tr_args(&lang, "help.lang", &[("langs", &langs)]),
        ));
        if is_admin {
            lines.push(("/trollify defaultlang <code>", i18n::tr(&lang, "help.defaultlang")));
            lines.push(("/trollify reload", i18n::tr(&lang, "help.reload")));
            lines.push(("/trollify checkupdate", i18n::tr(&lang, "help.checkupdate")));
        }

        for (cmd, desc) in lines {
            let line = TextComponent::text("  • ")
                .color_named(NamedColor::DarkGray)
                .add_child(TextComponent::text(cmd).color_named(NamedColor::Yellow))
                .add_child(TextComponent::text(" — ").color_named(NamedColor::DarkGray))
                .add_child(TextComponent::text(&desc).color_named(NamedColor::Gray));
            sender.send_message(line);
        }

        Ok(1)
    }
}

pub struct TopCommand;

impl CommandHandler for TopCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        if !sender.is_console() && !sender.has_permission(PERM_USE.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }

        let lang = i18n::resolve_sender_lang(&sender);
        let data = stats::snapshot();

        if data.total == 0 {
            sender.send_message(text::info(&i18n::tr(&lang, "stats.empty")));
            return Ok(1);
        }

        let total_str = data.total.to_string();
        sender.send_message(
            text::prefix().add_child(
                TextComponent::text(&i18n::tr_args(
                    &lang,
                    "stats.title",
                    &[("total", &total_str)],
                ))
                .color_named(NamedColor::Gold)
                .bold(true),
            ),
        );

        let mut targets: Vec<_> = data.by_target.into_values().collect();
        targets.sort_by_key(|a| std::cmp::Reverse(a.count));
        sender.send_message(text::info(&format!(
            "  {}",
            i18n::tr(&lang, "stats.top_targets")
        )));
        for (i, item) in targets.into_iter().take(5).enumerate() {
            sender.send_message(text::accent(
                &format!("    #{}: ", i + 1),
                &format!("{} ({})", item.name, item.count),
            ));
        }

        let mut admins: Vec<_> = data.by_admin.into_values().collect();
        admins.sort_by_key(|a| std::cmp::Reverse(a.count));
        sender.send_message(text::info(&format!(
            "  {}",
            i18n::tr(&lang, "stats.top_admins")
        )));
        for (i, item) in admins.into_iter().take(3).enumerate() {
            let line = TextComponent::text(&format!("    #{}: ", i + 1))
                .color_named(NamedColor::DarkGray)
                .add_child(TextComponent::text(&item.name).color_named(NamedColor::Aqua))
                .add_child(
                    TextComponent::text(&format!(" ({})", item.count))
                        .color_named(NamedColor::Gray),
                );
            sender.send_message(line);
        }

        let mut actions: Vec<_> = data.by_action.into_iter().collect();
        actions.sort_by_key(|a| std::cmp::Reverse(a.1));
        sender.send_message(text::info(&format!(
            "  {}",
            i18n::tr(&lang, "stats.top_actions")
        )));
        for (i, (slug, count)) in actions.into_iter().take(5).enumerate() {
            let label = TrollAction::from_slug(&slug)
                .map(|a| i18n::tr(&lang, a.meta().title_key))
                .unwrap_or(slug);
            let line = TextComponent::text(&format!("    #{}: ", i + 1))
                .color_named(NamedColor::DarkGray)
                .add_child(TextComponent::text(&label).color_named(NamedColor::Green))
                .add_child(
                    TextComponent::text(&format!(" ({count})")).color_named(NamedColor::Gray),
                );
            sender.send_message(line);
        }

        Ok(1)
    }
}

pub struct ReloadCommand;

impl CommandHandler for ReloadCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        if !sender.is_console() && !sender.has_permission(PERM_ADMIN.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }

        config::reload();
        i18n::reload();
        let lang = i18n::resolve_sender_lang(&sender);
        sender.send_message(text::success(&i18n::tr(&lang, "reload.done")));
        Ok(1)
    }
}

pub struct CheckUpdateCommand;

impl CommandHandler for CheckUpdateCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        if !sender.is_console() && !sender.has_permission(PERM_ADMIN.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }

        let lang = i18n::resolve_sender_lang(&sender);
        sender.send_message(text::info(&i18n::tr(&lang, "checkupdate.checking")));

        match updater::check_latest_release().await {
            Ok(UpdateStatus::UpToDate) => {
                let msg = i18n::tr_args(
                    &lang,
                    "checkupdate.up_to_date",
                    &[("version", env!("CARGO_PKG_VERSION"))],
                );
                sender.send_message(text::success(&msg));
            }
            Ok(UpdateStatus::Available { latest, url }) => {
                let msg = i18n::tr_args(
                    &lang,
                    "checkupdate.available",
                    &[
                        ("latest", &latest),
                        ("current", env!("CARGO_PKG_VERSION")),
                    ],
                );
                let clickable = text::prefix().add_child(
                    TextComponent::text(&msg)
                        .color_named(NamedColor::Green)
                        .underlined(true)
                        .click_open_url(&url),
                );
                sender.send_message(clickable);
            }
            Err(err) => {
                let msg = i18n::tr_args(&lang, "checkupdate.failed", &[("err", &err)]);
                sender.send_message(text::error(&msg));
            }
        }

        Ok(1)
    }
}

pub struct LangInfoCommand;

impl CommandHandler for LangInfoCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = i18n::resolve_sender_lang(&sender);
        let current = sender
            .as_player()
            .map_or_else(config::default_lang, |p| i18n::current_player_setting(&p));
        let langs = i18n::available_langs().join(", ");

        sender.send_message(text::info(&i18n::tr_args(
            &lang,
            "lang.current",
            &[("lang", &current), ("langs", &langs)],
        )));
        Ok(1)
    }
}

pub struct LangSetCommand;

impl CommandHandler for LangSetCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            let lang = i18n::resolve_sender_lang(&sender);
            return Err(CommandError::CommandFailed(text::error(&i18n::tr(
                &lang,
                "cmd.player_only",
            ))));
        };

        let current_lang = i18n::resolve_player_lang(&player);
        let code = match args.get_value("code") {
            Arg::Simple(v) => v.to_lowercase(),
            _ => return Err(CommandError::InvalidConsumption(None)),
        };

        if code == "reset" {
            i18n::set_player_lang(&player, None);
            let new_lang = i18n::resolve_player_lang(&player);
            player.send_system_message(
                text::success(&i18n::tr_args(
                    &new_lang,
                    "lang.reset",
                    &[("lang", &new_lang)],
                )),
                false,
            );
            return Ok(1);
        }

        if !i18n::is_supported_lang(&code) {
            let langs = i18n::available_langs().join(", ");
            return Err(CommandError::CommandFailed(text::error(&i18n::tr_args(
                &current_lang,
                "lang.unknown",
                &[("lang", &code), ("langs", &langs)],
            ))));
        }

        i18n::set_player_lang(&player, Some(&code));
        let new_lang = i18n::resolve_player_lang(&player);
        player.send_system_message(
            text::success(&i18n::tr_args(&new_lang, "lang.set", &[("lang", &code)])),
            false,
        );
        Ok(1)
    }
}

pub struct DefaultLangSetCommand;

impl CommandHandler for DefaultLangSetCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        if !sender.is_console() && !sender.has_permission(PERM_ADMIN.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }

        let current_lang = i18n::resolve_sender_lang(&sender);
        let code = match args.get_value("code") {
            Arg::Simple(v) => v.to_lowercase(),
            _ => return Err(CommandError::InvalidConsumption(None)),
        };

        if !i18n::is_supported_lang(&code) {
            let langs = i18n::available_langs().join(", ");
            return Err(CommandError::CommandFailed(text::error(&i18n::tr_args(
                &current_lang,
                "lang.unknown",
                &[("lang", &code), ("langs", &langs)],
            ))));
        }

        config::set_default_lang(&code);
        let new_lang = i18n::resolve_sender_lang(&sender);
        sender.send_message(text::success(&i18n::tr_args(
            &new_lang,
            "lang.default_set",
            &[("lang", &code)],
        )));
        Ok(1)
    }
}

pub struct LangSuggester {
    pub allow_reset: bool,
}

impl CommandSuggestionHandler for LangSuggester {
    async fn suggest(
        &self,
        _sender: CommandSender,
        _server: Server,
        request: SuggestionRequest,
    ) -> CommandSuggestions {
        let prefix = request.remaining.to_lowercase();
        let mut options = i18n::available_langs();
        options.push("auto".to_string());
        if self.allow_reset {
            options.push("reset".to_string());
        }

        let values = options
            .into_iter()
            .filter(|opt| opt.starts_with(&prefix))
            .map(|value| CommandSuggestion {
                value,
                tooltip: None,
            })
            .collect();

        CommandSuggestions {
            start: request.start,
            length: request.cursor.saturating_sub(request.start),
            values,
        }
    }
}
