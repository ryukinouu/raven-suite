//! The hub's place on the desktop: its window, the notification-area icon, the search shortcut,
//! the Start-menu shortcuts, starting with Windows, and requests for the window that come from
//! outside it (a shortcut, the tray menu, a second start of the hub, a `ravensuite://` link).
//!
//! Requests for the window are queued and announced with a `ui-request` event; the window takes
//! the queue when it starts and on every event, so a request made before it has loaded (a
//! Start-menu shortcut that started the hub) is not lost.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Window};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use crate::catalog::Status;
use crate::cli::Args;
use crate::hub::{Hub, InstallState, LaunchOutcome, Snapshot};
use crate::settings::{self, Settings};
use crate::{autostart, paths, startmenu, tray};

pub const EVENT_UI_REQUEST: &str = "ui-request";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum UiRequest {
    /// Put the cursor in the search box.
    FocusSearch,
    /// An app started from outside the window would clash with a running one: ask first.
    Confirm { id: String, resource: String, with: Vec<String> },
    /// Something the user should read, such as why an app did not start.
    Notice { text: String },
    /// A `ravensuite://activate` link was opened: show the Pro page, with the link's licence
    /// key if it carried a usable one, and ask before switching Pro on with it.
    Activate { key: Option<String> },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    #[serde(flatten)]
    pub settings: Settings,
    /// Why the search shortcut is not working, if it is not.
    pub shortcut_error: Option<String>,
    /// False in a development build, which leaves the Start menu and the start-up list alone.
    pub system_integration: bool,
}

pub struct Desktop {
    settings: Mutex<Settings>,
    shortcut_error: Mutex<Option<String>>,
    requests: Mutex<Vec<UiRequest>>,
    /// The Start-menu shortcuts last made, to skip work when nothing changed.
    start_menu: Mutex<Option<Vec<startmenu::Wanted>>>,
}

/// Whether this copy of the hub may change the Start menu and the start-up list. A development
/// build does so only under `RAVEN_SUITE_HOME` (where both are scratch copies), so that trying
/// a build never leaves shortcuts to it behind.
pub fn system_integration() -> bool {
    cfg!(not(debug_assertions)) || paths::is_overridden()
}

/// Shows "Win" for the Windows key, which the shortcut parser calls "Super".
pub fn shortcut_label(shortcut: &str) -> String {
    shortcut.split('+').map(|p| if p == "Super" { "Win" } else { p }).collect::<Vec<_>>().join("+")
}

impl Desktop {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings: Mutex::new(settings),
            shortcut_error: Mutex::new(None),
            requests: Mutex::new(Vec::new()),
            start_menu: Mutex::new(None),
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn view(&self) -> SettingsView {
        SettingsView {
            settings: self.settings(),
            shortcut_error: self.shortcut_error.lock().unwrap().clone(),
            system_integration: system_integration(),
        }
    }

    pub fn take_requests(&self) -> Vec<UiRequest> {
        std::mem::take(&mut *self.requests.lock().unwrap())
    }
}

// ---- the window ---------------------------------------------------------------------------

pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn request(app: &AppHandle, request: UiRequest) {
    if let Some(desktop) = app.try_state::<Desktop>() {
        desktop.requests.lock().unwrap().push(request);
    }
    let _ = app.emit(EVENT_UI_REQUEST, ());
}

/// Closing the window keeps the hub in the notification area, if the user wants that.
pub fn on_close_requested(window: &Window, api: &tauri::CloseRequestApi) {
    let keep = window.app_handle().try_state::<Desktop>().is_some_and(|d| d.settings().keep_in_tray);
    if keep {
        api.prevent_close();
        let _ = window.hide();
    }
}

/// Starts (or shows) an app for a shortcut or the tray menu. Only a question or a problem
/// brings the window up.
pub fn launch_from_outside(app: &AppHandle, id: &str) {
    match app.state::<Hub>().launch(app, id, None, false) {
        Ok(LaunchOutcome::Conflict { resource, with }) => {
            show_main(app);
            request(app, UiRequest::Confirm { id: id.to_string(), resource, with });
        }
        Ok(_) => {}
        Err(text) => {
            show_main(app);
            request(app, UiRequest::Notice { text });
        }
    }
}

pub fn open_search(app: &AppHandle) {
    show_main(app);
    request(app, UiRequest::FocusSearch);
}

/// What a start of the hub asks for: the first start, or a later one the running hub received.
pub fn handle_args(app: &AppHandle, args: &Args) {
    if let Some(id) = &args.launch {
        launch_from_outside(app, id);
    } else if args.search {
        open_search(app);
    } else if !args.hidden {
        show_main(app);
    }
}

/// Links that Windows handed to the hub (`ravensuite://…`; the installer registers the
/// scheme). Any of them shows the window; an activation link also opens the Pro page.
pub fn open_links(app: &AppHandle, urls: &[tauri::Url]) {
    if urls.is_empty() {
        return;
    }
    show_main(app);
    for url in urls.iter().filter(|url| crate::pro::is_activation_link(url)) {
        request(app, UiRequest::Activate { key: crate::pro::link_key(url) });
    }
}

// ---- search shortcut --------------------------------------------------------------------------

/// Registers `shortcut` (and nothing else) with Windows.
fn register_shortcut(app: &AppHandle, shortcut: Option<&str>) -> Result<(), String> {
    let manager = app.global_shortcut();
    let _ = manager.unregister_all();
    let Some(text) = shortcut else { return Ok(()) };
    settings::check_shortcut(text)?;
    manager.register(text).map_err(|_| {
        format!("{} is already in use by another program. Choose another.", shortcut_label(text))
    })
}

// ---- Start menu ---------------------------------------------------------------------------

fn wanted_shortcuts(snapshot: &Snapshot) -> Vec<startmenu::Wanted> {
    snapshot
        .apps
        .iter()
        .filter(|a| a.status == Status::Available && matches!(a.install_state, InstallState::Installed))
        .filter_map(|a| {
            Some(startmenu::Wanted {
                id: a.id.clone(),
                product: a.product.clone(),
                description: a.tagline.clone(),
                icon: PathBuf::from(&a.installed.as_ref()?.path),
            })
        })
        .collect()
}

fn sync_start_menu(app: &AppHandle, snapshot: &Snapshot) {
    let Some(desktop) = app.try_state::<Desktop>() else { return };
    if !system_integration() {
        return;
    }
    let wanted = if desktop.settings().start_menu { wanted_shortcuts(snapshot) } else { Vec::new() };
    {
        let mut last = desktop.start_menu.lock().unwrap();
        if last.as_ref() == Some(&wanted) {
            return;
        }
        *last = Some(wanted.clone());
    }
    let Ok(hub) = std::env::current_exe() else { return };
    // COM and file work, away from the caller (often the UI thread).
    std::thread::spawn(move || {
        if let Err(e) = startmenu::sync(&paths::start_menu_dir(), &hub, &wanted) {
            eprintln!("Start menu: {e}");
        }
    });
}

/// Called with every new snapshot of the apps.
pub fn on_snapshot(app: &AppHandle, snapshot: &Snapshot) {
    tray::update(app, snapshot);
    sync_start_menu(app, snapshot);
}

// ---- start-up and settings ----------------------------------------------------------------

pub fn startup(app: &AppHandle, args: &Args) -> tauri::Result<()> {
    let desktop = app.state::<Desktop>();
    let settings = desktop.settings();
    *desktop.shortcut_error.lock().unwrap() =
        register_shortcut(app, settings.search_shortcut.as_deref()).err();
    // Keep the start-up entry pointing at this copy, in case the hub moved.
    if settings.start_with_windows && system_integration() {
        if let Err(e) = autostart::set(true) {
            eprintln!("{e}");
        }
    }
    let snapshot = app.state::<Hub>().snapshot();
    tray::create(app, &snapshot)?;
    sync_start_menu(app, &snapshot);
    handle_args(app, args);
    Ok(())
}

/// Applies and saves new settings. A search shortcut Windows refuses is not taken: the old one
/// stays, and the error says why.
pub fn update_settings(app: &AppHandle, new: Settings) -> Result<SettingsView, String> {
    let desktop = app.state::<Desktop>();
    let old = desktop.settings();
    let mut new = new;
    if let Some(text) = &new.search_shortcut {
        new.search_shortcut = Some(text.trim().to_string());
    }

    if new.search_shortcut != old.search_shortcut {
        if let Err(e) = register_shortcut(app, new.search_shortcut.as_deref()) {
            *desktop.shortcut_error.lock().unwrap() =
                register_shortcut(app, old.search_shortcut.as_deref()).err();
            return Err(e);
        }
        *desktop.shortcut_error.lock().unwrap() = None;
    }
    if new.start_with_windows != old.start_with_windows && system_integration() {
        autostart::set(new.start_with_windows)?;
    }
    *desktop.settings.lock().unwrap() = new.clone();
    settings::save(&new).map_err(|e| format!("Could not save the settings: {e}"))?;
    if new.start_menu != old.start_menu {
        sync_start_menu(app, &app.state::<Hub>().snapshot());
    }
    Ok(desktop.view())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::testing::{app_view, snapshot};
    use crate::hub::InstalledView;
    use crate::installer::Source;

    #[test]
    fn labels_the_windows_key() {
        assert_eq!(shortcut_label("Ctrl+Alt+Space"), "Ctrl+Alt+Space");
        assert_eq!(shortcut_label("Super+Shift+R"), "Win+Shift+R");
    }

    #[test]
    fn shortcuts_only_for_installed_available_apps() {
        let installed = |id: &str, name: &str, path: &str| {
            let mut a = app_view(id, name);
            a.product = format!("{name} product");
            a.tagline = format!("{name} tagline");
            a.install_state = InstallState::Installed;
            a.installed = Some(InstalledView {
                source: Source::Downloaded,
                path: path.into(),
                tag: None,
                version: None,
                published_at: None,
                installed_at: 0,
            });
            a
        };
        let mut soon = installed("connect", "Connect", r"C:\c.exe");
        soon.status = Status::ComingSoon;
        let mut missing = installed("gone", "Gone", r"C:\g.exe");
        missing.install_state = InstallState::Missing;
        let wanted = wanted_shortcuts(&snapshot(vec![
            installed("project", "Project", r"C:\p.exe"),
            app_view("read", "Read"),
            soon,
            missing,
        ]));
        assert_eq!(
            wanted,
            vec![startmenu::Wanted {
                id: "project".into(),
                product: "Project product".into(),
                description: "Project tagline".into(),
                icon: PathBuf::from(r"C:\p.exe"),
            }]
        );
    }
}
