use pumpkin_plugin_api_v0_2::{
    Context, Plugin, PluginMetadata, Result, permissions as cap_perms, register_plugin,
};
use tracing::info;

mod commands;
mod gui;
mod i18n;
mod permissions;
mod sessions;
mod text;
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
            authors: vec!["zhevonez".into()],
            description: "Trollify Pumpkin WASM plugin".into(),
            dependencies: vec![],
            permissions: vec![
                cap_perms::FS_READ_DATA.into(),
                cap_perms::FS_WRITE_DATA.into(),
                cap_perms::HTTP_OUTBOUND.into(),
            ],
        }
    }

    async fn on_load(&self, context: Context) -> Result<()> {
        i18n::init(&context.get_data_folder());
        permissions::register(&context)?;
        commands::register(&context);
        gui::register_events(&context);

        info!("+------------------------------------------+");
        info!("|  _____          _ _ _  __               |");
        info!("| |_   _| __ ___ | | (_)/ _|_   _          |");
        info!("|   | || '__/ _ \\| | | | |_| | | |         |");
        info!("|   | || | | (_) | | | |  _| |_| |         |");
        info!("|   |_||_|  \\___/|_|_|_|_|  \\__, |         |");
        info!("|                           |___/          |");
        info!("|  Version : v{:<29}|", env!("CARGO_PKG_VERSION"));
        info!("|  Runtime : Pumpkin WASM API v0.2 (WASI3) |");
        info!("|  Modules : i18n GUI-9x6 Scheduler HTTP   |");
        info!("+------------------------------------------+");

        Ok(())
    }

    async fn on_unload(&self, _context: Context) -> Result<()> {
        trolls::cancel_all_curses();
        info!("Trollify (API v0.2) unloaded!");
        Ok(())
    }
}

register_plugin!(TrollifyPlugin);