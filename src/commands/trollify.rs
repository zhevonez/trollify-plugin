use pumpkin_plugin_api_v0_2::{
    Server, TextComponent,
    command::{
        Arg, CommandError, CommandSender, CommandSuggestion, CommandSuggestions, ConsumedArgs,
        SuggestionRequest,
    },
    commands::{CommandHandler, CommandSuggestionHandler},
    common::NamedColor,
};

use crate::{i18n, permissions::PERM_ADMIN, text};
use crate::updater::{self, UpdateStatus};
use crate::stats;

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
        let author = env!("CARGO_PKG_AUTHORS");

        let header = text::prefix().add_child(
            TextComponent::text(&i18n::tr_args(&lang, "about.header", &[("version", version)]))
                .color_named(NamedColor::Gold)
                .bold(true),
        );
        sender.send_message(header);
        sender.send_message(text::info(&format!(
            "  {}",
            i18n::tr_args(&lang, "about.author", &[("author", author)])
        )));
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

        sender.send_message(
            text::prefix().add_child(
                TextComponent::text(&i18n::tr(&lang, "help.title"))
                    .color_named(NamedColor::Gold)
                    .bold(true),
            ),
        );

        let lines = [
            ("/troll <player>", i18n::tr(&lang, "help.troll")),
            ("/trollify [about]", i18n::tr(&lang, "help.about")),
            ("/trollify help", i18n::tr(&lang, "help.help")),
            (
                "/trollify lang <code>",
                i18n::tr_args(&lang, "help.lang", &[("langs", &langs)]),
            ),
            ("/trollify top", i18n::tr(&lang, "help.top")),
            ("/trollify defaultlang <code>", i18n::tr(&lang, "help.defaultlang")),
            ("/trollify checkupdate", i18n::tr(&lang, "help.checkupdate")),
        ];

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
        targets.sort_by(|a, b| b.count.cmp(&a.count));

        sender.send_message(text::info(&format!(
            "  {}",
            i18n::tr(&lang, "stats.top_targets")
        )));
        for (i, item) in targets.into_iter().take(5).enumerate() {
            let line = TextComponent::text(&format!("    #{}: ", i + 1))
                .color_named(NamedColor::DarkGray)
                .add_child(TextComponent::text(&item.name).color_named(NamedColor::Yellow))
                .add_child(
                    TextComponent::text(&format!(" ({})", item.count))
                        .color_named(NamedColor::Gray),
                );
            sender.send_message(line);
        }

        let mut admins: Vec<_> = data.by_admin.into_values().collect();
        admins.sort_by(|a, b| b.count.cmp(&a.count));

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
        if !sender.is_console()
            && !sender.has_permission(PERM_ADMIN.to_string()).await
        {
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
            .map_or_else(i18n::default_lang, |p| i18n::current_player_setting(&p));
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
        if !sender.is_console()
            && !sender.has_permission(PERM_ADMIN.to_string()).await
        {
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

        i18n::set_default_lang(&code);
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