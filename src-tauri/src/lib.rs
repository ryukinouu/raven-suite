//! Raven Suite: a hub that finds, installs, updates and launches the PSP tools.
//! See README.md at the repository root for how the parts fit together.

pub mod autostart;
pub mod catalog;
pub mod cli;
mod commands;
pub mod desktop;
pub mod frame;
pub mod fsutil;
pub mod hub;
pub mod installer;
pub mod paths;
pub mod processes;
pub mod releases;
pub mod settings;
pub mod startmenu;
pub mod tray;
pub mod update;
pub mod win;

use tauri::{Manager, WindowEvent};
use tauri_plugin_global_shortcut::ShortcutState;

pub fn run() {
    let args = cli::parse(std::env::args());
    tauri::Builder::default()
        // First: a later start of the hub hands its command line to this one and exits.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            desktop::handle_args(app, &cli::parse(argv));
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        desktop::open_search(app);
                    }
                })
                .build(),
        )
        .setup(move |app| {
            app.manage(tray::TrayState::default());
            app.manage(update::Updates::default());
            app.manage(desktop::Desktop::new(settings::load()));
            app.manage(hub::Hub::new()?);
            // After an update, the old hub's command line is not acted on again.
            let args = if update::take_restart_marker() { cli::Args::default() } else { args };
            frame::apply(app.handle());
            desktop::startup(app.handle(), &args)?;
            hub::start_background(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                desktop::on_close_requested(window, api);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::check_updates,
            commands::install_app,
            commands::locate_app,
            commands::remove_app,
            commands::launch_app,
            commands::close_app,
            commands::reveal_app,
            commands::open_releases,
            commands::open_website,
            commands::get_settings,
            commands::set_settings,
            commands::take_ui_requests,
            commands::install_hub_update,
        ])
        .run(tauri::generate_context!())
        .expect("Raven Suite could not start");
}
