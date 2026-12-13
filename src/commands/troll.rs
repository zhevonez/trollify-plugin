use pumpkin_plugin_api_v0_2::{
    Player, Server,
    command::{
        Arg, CommandError, CommandSender, CommandSuggestion, CommandSuggestions, ConsumedArgs,
        SuggestionRequest,
    },
    commands::{CommandHandler, CommandSuggestionHandler},
};

use crate::{
    gui, i18n,
    permissions::{PERM_ADMIN, PERM_EXEMPT},
    text,
    trolls::{self, Caller, TrollAction},
};

pub struct TrollPickerCommandHandler;

impl CommandHandler for TrollPickerCommandHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let lang = i18n::resolve_sender_lang(&sender);
        let Some(caller) = sender.as_player() else {
            return Err(CommandError::CommandFailed(text::error(&i18n::tr(
                &lang,
                "cmd.player_only",
            ))));
        };

        gui::open_player_picker(&caller, &server, 0).await;
        Ok(1)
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

        check_exempt(&sender, Some(&caller), &target, &caller_lang).await?;

        let resolved_name = target.get_name();
        gui::open_troll_gui(&caller, &target, 0).await;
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

pub struct TrollActionCommandHandler;

impl CommandHandler for TrollActionCommandHandler {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let caller_lang = i18n::resolve_sender_lang(&sender);

        let target_name = match args.get_value("player") {
            Arg::Simple(name) => name,
            _ => return Err(CommandError::InvalidConsumption(None)),
        };
        let action_slug = match args.get_value("action") {
            Arg::Simple(slug) => slug,
            _ => return Err(CommandError::InvalidConsumption(None)),
        };

        let is_random = action_slug.eq_ignore_ascii_case("random");
        let parsed_action = if is_random {
            None
        } else if let Some(a) = TrollAction::from_slug(&action_slug) {
            Some(a)
        } else {
            return Err(CommandError::CommandFailed(text::error(&i18n::tr_args(
                &caller_lang,
                "cmd.troll.unknown_action",
                &[("action", &action_slug)],
            ))));
        };

        let caller_player = sender.as_player();

        if target_name.eq_ignore_ascii_case("all") || target_name == "*" {
            let mut count = 0u32;
            for target in server.get_all_players() {
                if check_exempt(&sender, caller_player.as_ref(), &target, &caller_lang)
                    .await
                    .is_err()
                {
                    continue;
                }
                let action = parsed_action.unwrap_or_else(TrollAction::pick_random);
                trolls::execute_with_notify(
                    action,
                    Caller::Sender(&sender),
                    &server,
                    &target,
                    &caller_lang,
                    false,
                )
                .await;
                count += 1;
            }

            if count == 0 {
                return Err(CommandError::CommandFailed(text::error(&i18n::tr(
                    &caller_lang,
                    "troll.mass.none",
                ))));
            }

            let action_label = match parsed_action {
                Some(a) => i18n::tr(&caller_lang, a.meta().title_key),
                None => "random".to_string(),
            };
            let count_str = count.to_string();
            sender.send_message(text::success(&i18n::tr_args(
                &caller_lang,
                "troll.mass.done",
                &[("action", &action_label), ("count", &count_str)],
            )));
            return Ok(1);
        }

        let action = parsed_action.unwrap_or_else(TrollAction::pick_random);

        let Some(target) = find_online_player(&server, &target_name) else {
            return Err(CommandError::CommandFailed(text::error(&i18n::tr_args(
                &caller_lang,
                "cmd.troll.not_found",
                &[("player", &target_name)],
            ))));
        };

        check_exempt(&sender, caller_player.as_ref(), &target, &caller_lang).await?;

        trolls::execute(
            action,
            Caller::Sender(&sender),
            &server,
            &target,
            &caller_lang,
        )
        .await;

        Ok(1)
    }
}

async fn check_exempt(
    sender: &CommandSender,
    caller_player: Option<&Player>,
    target: &Player,
    caller_lang: &str,
) -> Result<(), CommandError> {
    if sender.is_console() {
        return Ok(());
    }
    if let Some(caller) = caller_player
        && i18n::uuid_key(&caller.get_id()) == i18n::uuid_key(&target.get_id())
    {
        return Ok(());
    }
    if sender.has_permission(PERM_ADMIN.to_string()).await {
        return Ok(());
    }
    if target.has_permission(PERM_EXEMPT.to_string()).await {
        return Err(CommandError::CommandFailed(text::error(&i18n::tr_args(
            caller_lang,
            "cmd.troll.exempt",
            &[("player", &target.get_name())],
        ))));
    }
    Ok(())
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
        let mut values: Vec<CommandSuggestion> = Vec::new();
        if "all".starts_with(&prefix) {
            values.push(CommandSuggestion {
                value: "all".to_string(),
                tooltip: None,
            });
        }
        values.extend(
            server
                .get_all_players()
                .into_iter()
                .map(|p| p.get_name())
                .filter(|name| name.to_lowercase().starts_with(&prefix))
                .map(|value| CommandSuggestion {
                    value,
                    tooltip: None,
                }),
        );

        CommandSuggestions {
            start: request.start,
            length: request.cursor.saturating_sub(request.start),
            values,
        }
    }
}

pub struct TrollActionSuggester;

impl CommandSuggestionHandler for TrollActionSuggester {
    async fn suggest(
        &self,
        _sender: CommandSender,
        _server: Server,
        request: SuggestionRequest,
    ) -> CommandSuggestions {
        let prefix = request.remaining.to_lowercase();
        let mut values: Vec<CommandSuggestion> = std::iter::once("random")
            .chain(TrollAction::ALL.iter().map(|a| a.meta().slug))
            .filter(|slug| slug.starts_with(&prefix))
            .map(|slug| CommandSuggestion {
                value: slug.to_string(),
                tooltip: None,
            })
            .collect();
        values.sort_by(|a, b| a.value.cmp(&b.value));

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
