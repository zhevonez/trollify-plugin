use pumpkin_plugin_api_v0_2::{
    Player, Server,
    command::{
        Arg, CommandError, CommandSender, CommandSuggestion, CommandSuggestions, ConsumedArgs,
        SuggestionRequest,
    },
    commands::{CommandHandler, CommandSuggestionHandler},
};

use crate::{gui, i18n, text};

pub struct TrollUsageHandler;

impl CommandHandler for TrollUsageHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = i18n::resolve_sender_lang(&sender);
        let key = if sender.as_player().is_none() {
            "cmd.player_only"
        } else {
            "cmd.troll.usage"
        };
        Err(CommandError::CommandFailed(text::error(&i18n::tr(&lang, key))))
    }
}

pub struct TrollTargetHandler;

impl CommandHandler for TrollTargetHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let caller_lang = i18n::resolve_sender_lang(&sender);
        let Some(caller) = sender.as_player() else {
            return Err(CommandError::CommandFailed(text::error(&i18n::tr(
                &caller_lang,
                "cmd.player_only",
            ))));
        };

        let target_name = match args.get_value("player") {
            Arg::Simple(name) => name,
            _ => return Err(CommandError::InvalidConsumption(None)),
        };

        let Some(target) = find_online_player(&server, &target_name) else {
            return Err(CommandError::CommandFailed(text::error(&i18n::tr_args(
                &caller_lang,
                "cmd.troll.not_found",
                &[("player", &target_name)],
            ))));
        };

        let resolved_name = target.get_name();
        gui::open_troll_gui(&caller, &target).await;
        caller.send_system_message(
            text::success(&i18n::tr_args(
                &caller_lang,
                "cmd.troll.opened",
                &[("player", &resolved_name)],
            )),
            false,
        );

        Ok(1)
    }
}

pub struct OnlinePlayerSuggester;

impl CommandSuggestionHandler for OnlinePlayerSuggester {
    async fn suggest(
        &self,
        _sender: CommandSender,
        server: Server,
        request: SuggestionRequest,
    ) -> CommandSuggestions {
        let prefix = request.remaining.to_lowercase();
        let values = server
            .get_all_players()
            .into_iter()
            .map(|p| p.get_name())
            .filter(|name| name.to_lowercase().starts_with(&prefix))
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

fn find_online_player(server: &Server, name: &str) -> Option<Player> {
    if let Some(exact) = server.get_player_by_name(name) {
        return Some(exact);
    }
    let needle = name.to_lowercase();
    server
        .get_all_players()
        .into_iter()
        .find(|p| p.get_name().to_lowercase() == needle)
}