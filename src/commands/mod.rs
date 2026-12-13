use pumpkin_plugin_api_v0_2::{
    Context,
    command::{ArgumentType, Command, CommandNode, StringType},
};

use crate::permissions::{PERM_ABOUT, PERM_USE};

mod troll;
mod trollify;

use troll::{
    OnlinePlayerSuggester, TrollActionCommandHandler, TrollActionSuggester,
    TrollPickerCommandHandler, TrollTargetHandler,
};
use trollify::{
    AboutCommand, CheckUpdateCommand, DefaultLangSetCommand, HelpCommand, LangInfoCommand,
    LangSetCommand, LangSuggester, ReloadCommand, TopCommand,
};

pub async fn register(context: &Context) {
    let trollify_cmd = Command::new(
        &["trollify".to_string()],
        "Trollify service commands",
    )
    .then(CommandNode::literal("about").execute(AboutCommand))
    .then(CommandNode::literal("help").execute(HelpCommand))
    .then(CommandNode::literal("top").execute(TopCommand))
    .then(CommandNode::literal("reload").execute(ReloadCommand))
    .then(CommandNode::literal("checkupdate").execute(CheckUpdateCommand))
    .then(
        CommandNode::literal("lang")
            .then(
                CommandNode::argument("code", &ArgumentType::String(StringType::SingleWord))
                    .suggest(LangSuggester { allow_reset: true })
                    .execute(LangSetCommand),
            )
            .execute(LangInfoCommand),
    )
    .then(
        CommandNode::literal("defaultlang").then(
            CommandNode::argument("code", &ArgumentType::String(StringType::SingleWord))
                .suggest(LangSuggester { allow_reset: false })
                .execute(DefaultLangSetCommand),
        ),
    )
    .execute(AboutCommand);

    context.register_command(trollify_cmd, PERM_ABOUT.to_string()).await;

    let troll_cmd = Command::new(
        &["troll".to_string()],
        "Open player picker, target GUI, or execute a troll action",
    )
    .then(
        CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
            .suggest(OnlinePlayerSuggester)
            .then(
                CommandNode::argument("action", &ArgumentType::String(StringType::SingleWord))
                    .suggest(TrollActionSuggester)
                    .execute(TrollActionCommandHandler),
            )
            .execute(TrollTargetHandler),
    )
    .execute(TrollPickerCommandHandler);

    context.register_command(troll_cmd, PERM_USE.to_string()).await;
}