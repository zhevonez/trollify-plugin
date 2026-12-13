use pumpkin_plugin_api_v0_2::{
    Context, Plugin, PluginMetadata, Result,
    logging::{LogLevel, log},
    permissions as cap_perms, register_plugin, scheduler,
};
use tracing::info;

mod commands;
mod config;
mod gui;
mod i18n;
mod nbt_wire;
mod permissions;
mod sessions;
mod stats;
mod text;
mod toggles;
mod trolls;
mod updater;

struct TrollifyPlugin;

impl Plugin for TrollifyPlugin {
    fn new() -> Self {
        Self
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "Trollify".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            authors: env!("CARGO_PKG_AUTHORS")
                .split(':')
                .filter(|s| !s.is_empty())
                .map(Into::into)
                .collect(),
            description: env!("CARGO_PKG_DESCRIPTION").into(),
            dependencies: vec![],
            permissions: vec![
                cap_perms::FS_READ_DATA.into(),
                cap_perms::FS_WRITE_DATA.into(),
                cap_perms::HTTP_OUTBOUND.into(),
            ],
        }
    }

    async fn on_load(&self, context: Context) -> Result<()> {
        let data_dir = context.get_data_folder();
        config::init(&data_dir);
        i18n::init(&data_dir);
        stats::init(&data_dir);
        permissions::register(&context)?;
        commands::register(&context).await;
        gui::register_events(&context);

        // Отложенное сохранение stats.json каждые 15 секунд (300 тиков)
        scheduler::schedule_repeating_task(300, 300, |_server| async {
            stats::flush_if_dirty();
        });

        let ver_line = format!("|  Version : v{:<29}|", env!("CARGO_PKG_VERSION"));
        let banner = [
            "+------------------------------------------+",
            "|  _____          _ _ _  __                |",
            "| |_   _| __ ___ | | (_)/ _|_   _          |",
            "|   | || '__/ _ \\| | | | |_| | | |         |",
            "|   | || | | (_) | | | |  _| |_| |         |",
            "|   |_||_|  \\___/|_|_|_|_|  \\__, |         |",
            "|                           |___/          |",
            &ver_line,
            "|  Runtime : Pumpkin WASM API v0.2 (WASI3) |",
            "|  Status  : Pumpkin 0.3.0 (26.4) Ready    |",
            "+------------------------------------------+",
        ];
        for line in banner {
            log(LogLevel::Info, line);
        }

        Ok(())
    }

    async fn on_unload(&self, context: Context) -> Result<()> {
        let server = context.get_server();
        trolls::cleanup_on_unload(&server).await;
        info!("Trollify (API v0.2) unloaded cleanly!");
        Ok(())
    }
}

register_plugin!(TrollifyPlugin);
