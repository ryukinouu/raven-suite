//! The hub's place on the desktop: its window, the notification-area icon, the search shortcut,
//! the Start-menu shortcuts (Linux: app-menu entries), starting at sign-in, and requests for the
//! window that come from outside it (a shortcut, the tray menu, a second start of the hub, a
//! `ravensuite://` link).
//!
//! On Linux some of these depend on the desktop. Wayland lets no program grab keys for the whole
//! desktop, so the search shortcut is not offered there (the desktop's own keyboard settings can
//! run `raven-suite --search` instead). The tray icon needs a desktop that shows them (GNOME
//! needs an extension); without one, closing the window quits the hub instead of hiding it.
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
use crate::platform::{self, Os};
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
    /// The system the hub runs on, for the page's words (Start menu, menu bar, app menu).
    pub platform: Os,
    /// Whether the hub's icon is shown in the notification area (the menu bar on macOS). False
    /// on a Linux desktop that shows no tray icons: closing the window then quits the hub.
    pub tray: bool,
    /// Why search keys cannot work here at all (a Wayland desktop), if they cannot; the
    /// desktop's own keyboard settings can run `search_command` instead.
    pub search_keys_unavailable: Option<String>,
    /// The command that opens the hub with search ready.
    pub search_command: Option<String>,
}

pub struct Desktop {
    settings: Mutex<Settings>,
    shortcut_error: Mutex<Option<String>>,
    requests: Mutex<Vec<UiRequest>>,
    /// The Start-menu shortcuts last made (and whether the setting was on), to skip work when
    /// nothing changed.
    start_menu: Mutex<Option<(bool, Vec<startmenu::Wanted>)>>,
}

/// Whether this copy of the hub may change the Start menu and the start-up list. A development
/// build does so only under `RAVEN_SUITE_HOME` (where both are scratch copies), so that trying
/// a build never leaves shortcuts to it behind.
pub fn system_integration() -> bool {
    cfg!(not(debug_assertions)) || paths::is_overridden()
}

/// Names the keys as this system does: the parser's "Super" is the Windows key on Windows and
/// Command on a Mac, where Alt is Option.
pub fn shortcut_label(shortcut: &str) -> String {
    shortcut_label_for(Os::current(), shortcut)
}

pub fn shortcut_label_for(os: Os, shortcut: &str) -> String {
    let name = |part: &str| -> String {
        match (os, part) {
            (Os::Windows, "Super") => "Win".into(),
            (Os::Macos, "Super") => "Cmd".into(),
            (Os::Macos, "Alt") => "Option".into(),
            _ => part.into(),
        }
    };
    shortcut.split('+').map(name).collect::<Vec<_>>().join("+")
}

/// Why search keys cannot work on this desktop, if they cannot.
pub fn search_keys_unavailable() -> Option<String> {
    platform::is_wayland().then(|| {
        "Wayland desktops do not let programs set keys for the whole desktop. Add a shortcut in your desktop's keyboard settings that runs the command below.".to_string()
    })
}

/// Whether the hub's tray icon is on screen: always on Windows and macOS; on Linux when it was
/// made and the desktop shows tray icons (a StatusNotifier host, which KDE and most panels
/// have, and GNOME with its AppIndicator extension).
pub fn tray_shown(app: &AppHandle) -> bool {
    if Os::current() != Os::Linux {
        return true;
    }
    app.tray_by_id(tray::ID).is_some() && status_notifier_host()
}

#[cfg(target_os = "linux")]
pub fn status_notifier_host() -> bool {
    let ask = || -> zbus::Result<bool> {
        let bus = zbus::blocking::Connection::session()?;
        let proxy = zbus::blocking::fdo::DBusProxy::new(&bus)?;
        Ok(proxy.name_has_owner("org.kde.StatusNotifierWatcher".try_into()?)?)
    };
    ask().unwrap_or(false)
}

#[cfg(not(target_os = "linux"))]
pub fn status_notifier_host() -> bool {
    true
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

    pub fn view(&self, app: &AppHandle) -> SettingsView {
        let unavailable = search_keys_unavailable();
        SettingsView {
            settings: self.settings(),
            shortcut_error: if unavailable.is_some() { None } else { self.shortcut_error.lock().unwrap().clone() },
            system_integration: system_integration(),
            platform: Os::current(),
            tray: tray_shown(app),
            search_command: platform::hub_program()
                .map(|hub| format!("{} --search", crate::desktop_entry::exec_arg(&hub.to_string_lossy()))),
            search_keys_unavailable: unavailable,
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

/// Closing the window keeps the hub in the notification area, if the user wants that and the
/// icon is there to bring it back with.
pub fn on_close_requested(window: &Window, api: &tauri::CloseRequestApi) {
    let app = window.app_handle();
    let keep = app.try_state::<Desktop>().is_some_and(|d| d.settings().keep_in_tray) && tray_shown(app);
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

/// Links the system handed to the hub (`ravensuite://…`: on Windows the installer registers the
/// scheme, on macOS the app's Info.plist, on Linux `register_link_handler`). Any of them shows
/// the window; an activation link also opens the Pro page.
pub fn open_links(app: &AppHandle, urls: &[tauri::Url]) {
    if urls.is_empty() {
        return;
    }
    show_main(app);
    for url in urls.iter().filter(|url| crate::pro::is_activation_link(url)) {
        request(app, UiRequest::Activate { key: crate::pro::link_key(url) });
    }
}

/// Opens a folder in the file manager. On Linux through `xdg-open` with a clean environment
/// (`platform::open_on_desktop`).
pub fn open_path(app: &AppHandle, path: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let _ = app;
        platform::open_on_desktop(&path.to_string_lossy())
    }
    #[cfg(not(target_os = "linux"))]
    {
        use tauri_plugin_opener::OpenerExt;
        app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
    }
}

/// Opens a web address in the browser, as `open_path` does a folder.
pub fn open_url(app: &AppHandle, url: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let _ = app;
        platform::open_on_desktop(url)
    }
    #[cfg(not(target_os = "linux"))]
    {
        use tauri_plugin_opener::OpenerExt;
        app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
    }
}

// ---- search shortcut --------------------------------------------------------------------------

/// Registers `shortcut` (and nothing else) with the system. Not on Wayland, which does not
/// allow it (see `search_keys_unavailable`): the setting is kept for an X11 session.
fn register_shortcut(app: &AppHandle, shortcut: Option<&str>) -> Result<(), String> {
    let manager = app.global_shortcut();
    let _ = manager.unregister_all();
    let Some(text) = shortcut else { return Ok(()) };
    if search_keys_unavailable().is_some() {
        return settings::check_shortcut(text);
    }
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
        .filter(|a| a.status == Status::Available && a.not_yet_on.is_none())
        .filter(|a| matches!(a.install_state, InstallState::Installed))
        .filter_map(|a| {
            Some(startmenu::Wanted {
                id: a.id.clone(),
                product: a.product.clone(),
                description: a.tagline.clone(),
                icon: PathBuf::from(&a.installed.as_ref()?.path),
                accent: a.accent.clone(),
                glyph: a.glyph.clone(),
            })
        })
        .collect()
}

/// The hub's own icon, for its app-menu entry on Linux (where no installer makes one).
#[cfg(target_os = "linux")]
const HUB_ICON: &[u8] = include_bytes!("../icons/128x128@2x.png");

fn sync_start_menu(app: &AppHandle, snapshot: &Snapshot) {
    let Some(desktop) = app.try_state::<Desktop>() else { return };
    // Nor while the hub removes itself: its shortcuts must not come back.
    if !system_integration() || Os::current() == Os::Macos || crate::uninstall::started() {
        return;
    }
    let on = desktop.settings().start_menu;
    let wanted = if on { wanted_shortcuts(snapshot) } else { Vec::new() };
    {
        let mut last = desktop.start_menu.lock().unwrap();
        if last.as_ref() == Some(&(on, wanted.clone())) {
            return;
        }
        *last = Some((on, wanted.clone()));
    }
    let Some(hub) = platform::hub_program() else { return };
    // COM and file work, away from the caller (often the UI thread).
    std::thread::spawn(move || {
        #[cfg(windows)]
        let result = {
            let _ = on;
            startmenu::sync(&paths::start_menu_dir(), &hub, &wanted)
        };
        #[cfg(target_os = "linux")]
        let result = startmenu::sync_desktop_entries(
            &paths::start_menu_dir(),
            &paths::local_dir().join("icons"),
            &hub,
            &wanted,
            on.then_some(HUB_ICON),
        );
        #[cfg(target_os = "macos")]
        let result: Result<(), String> = {
            let _ = (on, hub, wanted);
            Ok(())
        };
        if let Err(e) = result {
            eprintln!("Start menu: {e}");
        }
    });
}

/// Makes this copy of the hub the handler of `ravensuite://` links on Linux, at every start of
/// a release build, so that the handler follows the AppImage if it moves: a hidden desktop
/// entry, `raven-suite-handler.desktop`, made the default for the scheme with `xdg-mime`. (The
/// deep-link plugin can do the same, but runs those tools with the AppImage's libraries.)
#[cfg(target_os = "linux")]
fn register_link_handler() {
    if cfg!(debug_assertions) || paths::is_overridden() {
        return;
    }
    let Some(hub) = platform::hub_program() else { return };
    std::thread::spawn(move || {
        let folder = paths::start_menu_dir();
        let entry = startmenu::link_handler_entry(&hub);
        let path = folder.join(startmenu::LINK_HANDLER);
        if std::fs::read_to_string(&path).ok().as_deref() != Some(entry.as_str()) {
            if let Err(e) = crate::fsutil::write_atomic(&path, entry.as_bytes()) {
                eprintln!("ravensuite:// links: {e}");
                return;
            }
        }
        let run = |program: &str, args: &[&str]| {
            let mut command = std::process::Command::new(program);
            command.args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            platform::clean_command(&mut command);
            command.status().is_ok_and(|s| s.success())
        };
        run("update-desktop-database", &[&folder.to_string_lossy()]);
        if !run("xdg-mime", &["default", startmenu::LINK_HANDLER, "x-scheme-handler/ravensuite"]) {
            eprintln!("ravensuite:// links: xdg-mime could not make Raven Suite their handler");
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
    #[cfg(target_os = "linux")]
    register_link_handler();
    let snapshot = app.state::<Hub>().snapshot();
    tray::create(app, &snapshot)?;
    sync_start_menu(app, &snapshot);
    // Started hidden with no tray icon to show the window again (a Linux desktop without one):
    // the hub stays in the background, and starting it again from the app menu shows it.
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
    look_allowed(&old, &new, app.state::<Hub>().pro_active())?;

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
    if new.discord_presence != old.discord_presence {
        app.state::<crate::presence::Presence>().wake();
    }
    Ok(desktop.view(app))
}

/// Whether the look in `new` may be saved: a theme and font the window has. Dark, Light and
/// High contrast and the system's font are everyone's; another theme or font is changed to only
/// while Pro is on (they are Pro's thank-you; the rest of the settings are everyone's).
fn look_allowed(old: &Settings, new: &Settings, pro_active: bool) -> Result<(), String> {
    if !settings::THEMES.contains(&new.theme.as_str()) {
        return Err(format!("Raven Suite has no theme called \u{201c}{}\u{201d}.", new.theme));
    }
    if !settings::FONTS.contains(&new.font.as_str()) {
        return Err(format!("Raven Suite has no font called \u{201c}{}\u{201d}.", new.font));
    }
    let theme_open = pro_active || new.theme == old.theme || settings::FREE_THEMES.contains(&new.theme.as_str());
    let font_open = pro_active || new.font == old.font || new.font == settings::FONTS[0];
    if !theme_open {
        return Err("This theme is part of Raven Suite Pro.".to_string());
    }
    if !font_open {
        return Err("The fonts are part of Raven Suite Pro.".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::testing::{app_view, snapshot};
    use crate::hub::InstalledView;
    use crate::installer::Source;

    #[test]
    fn the_look_changes_only_with_pro_and_only_to_what_there_is() {
        let old = Settings::default();
        let look = |theme: &str, font: &str| Settings { theme: theme.into(), font: font.into(), ..Settings::default() };
        assert!(look_allowed(&old, &look("pink", "serif"), true).is_ok());
        assert_eq!(
            look_allowed(&old, &look("pink", "default"), false).unwrap_err(),
            "This theme is part of Raven Suite Pro."
        );
        assert_eq!(
            look_allowed(&old, &look("dark", "rounded"), false).unwrap_err(),
            "The fonts are part of Raven Suite Pro."
        );
        // Dark, Light and High contrast are everyone's, and so is going back to the system's font.
        for theme in settings::FREE_THEMES {
            assert!(look_allowed(&old, &look(theme, "default"), false).is_ok(), "{theme}");
        }
        assert!(look_allowed(&look("pink", "serif"), &look("light", "default"), false).is_ok());
        assert!(look_allowed(&look("pink", "serif"), &look("light", "serif"), false).is_ok());
        assert!(look_allowed(&old, &look("neon", "default"), true).unwrap_err().contains("neon"));
        assert!(look_allowed(&old, &look("dark", "comic"), true).unwrap_err().contains("comic"));
        // Without Pro, every other setting still saves: the look only has to stay as it was,
        // also a look chosen while Pro was on.
        let other = Settings { keep_in_tray: false, discord_presence: false, ..Settings::default() };
        assert!(look_allowed(&old, &other, false).is_ok());
        let kept = look("night", "slab");
        assert!(look_allowed(&kept, &Settings { start_menu: false, ..kept.clone() }, false).is_ok());
    }

    #[test]
    fn labels_the_keys_as_each_system_does() {
        assert_eq!(shortcut_label_for(Os::Windows, "Ctrl+Alt+Space"), "Ctrl+Alt+Space");
        assert_eq!(shortcut_label_for(Os::Windows, "Super+Shift+R"), "Win+Shift+R");
        assert_eq!(shortcut_label_for(Os::Macos, "Super+Alt+R"), "Cmd+Option+R");
        assert_eq!(shortcut_label_for(Os::Linux, "Super+Alt+R"), "Super+Alt+R");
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
                pro: false,
            });
            a
        };
        let mut soon = installed("connect", "Connect", r"C:\c.exe");
        soon.status = Status::ComingSoon;
        let mut elsewhere = installed("later", "Later", r"C:\l.exe");
        elsewhere.not_yet_on = Some("Linux".into());
        let mut missing = installed("gone", "Gone", r"C:\g.exe");
        missing.install_state = InstallState::Missing;
        let wanted = wanted_shortcuts(&snapshot(vec![
            installed("project", "Project", r"C:\p.exe"),
            app_view("read", "Read"),
            soon,
            elsewhere,
            missing,
        ]));
        assert_eq!(
            wanted,
            vec![startmenu::Wanted {
                id: "project".into(),
                product: "Project product".into(),
                description: "Project tagline".into(),
                icon: PathBuf::from(r"C:\p.exe"),
                accent: None,
                glyph: None,
            }]
        );
    }
}
