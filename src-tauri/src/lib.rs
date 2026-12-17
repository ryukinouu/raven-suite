//! Raven Suite: a hub that finds, installs, updates and launches the PSP tools.
//! See README.md at the repository root for how the parts fit together.

pub mod autostart;
pub mod catalog;
pub mod cli;
mod commands;
pub mod desktop;
pub mod desktop_entry;
pub mod entitlement;
pub mod frame;
pub mod fsutil;
pub mod hub;
pub mod installer;
pub mod paths;
pub mod platform;
pub mod presence;
pub mod pro;
pub mod processes;
pub mod proversions;
pub mod releases;
pub mod settings;
pub mod startmenu;
pub mod support;
pub mod tray;
pub mod uninstall;
pub mod update;
#[cfg(windows)]
pub mod win;

use tauri::{Manager, WindowEvent};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_global_shortcut::ShortcutState;

pub fn run() {
    // Linux: WebKitGTK's switches, before any thread or window exists (platform.rs).
    platform::prepare_webview();
    let args = cli::parse(std::env::args());
    let app = tauri::Builder::default()
        // First: a later start of the hub hands its command line to this one and exits. A
        // `ravensuite://` link is such a start, with the link as its one argument; the
        // deep-link plugin picks it out of the command line.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            desktop::handle_args(app, &cli::parse(argv));
        }))
        .plugin(tauri_plugin_deep_link::init())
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
            app.manage(presence::Presence::default());
            // After an update, the old hub's command line is not acted on again.
            let updated = update::take_restart_marker();
            let args = if updated { cli::Args::default() } else { args };
            let theme = app.state::<desktop::Desktop>().settings().theme;
            frame::apply(app.handle(), frame::worn(&theme, app.state::<hub::Hub>().pro_active()));
            desktop::startup(app.handle(), &args)?;
            // Links: the one that started the hub, and those a running hub is handed later.
            let links = app.handle().clone();
            app.deep_link().on_open_url(move |event| desktop::open_links(&links, &event.urls()));
            if let (false, Ok(Some(urls))) = (updated, app.deep_link().get_current()) {
                desktop::open_links(app.handle(), &urls);
            }
            hub::start_background(app.handle().clone());
            presence::start(app.handle().clone());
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
            commands::activate_pro,
            commands::renew_pro,
            commands::remove_pro,
            commands::get_pro_versions,
            commands::support_info,
            commands::send_ticket,
            commands::get_settings,
            commands::set_settings,
            commands::set_frame,
            commands::get_presence,
            commands::choose_game,
            commands::take_ui_requests,
            commands::install_hub_update,
            commands::uninstall_hub,
        ])
        .build(tauri::generate_context!())
        .expect("Raven Suite could not start");
    app.run(|_app, _event| {
        // macOS: a click on the Dock icon while the window is hidden shows it again.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = _event {
            desktop::show_main(_app);
        }
    });
}
