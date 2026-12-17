//! The commands the window can call. Each returns user-facing error text on failure.

use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::desktop::{self, Desktop, SettingsView, UiRequest};
use crate::hub::{Hub, LaunchOutcome, Snapshot};
use crate::platform::Os;
use crate::presence::{Game, Presence, PresenceView};
use crate::settings::Settings;

#[tauri::command]
pub fn get_snapshot(hub: State<'_, Hub>) -> Snapshot {
    hub.snapshot()
}

#[tauri::command]
pub async fn check_updates(app: AppHandle, hub: State<'_, Hub>) -> Result<(), String> {
    hub.refresh_catalog(&app).await;
    hub.check_releases(&app).await;
    hub.check_hub_update(&app).await;
    Ok(())
}

#[tauri::command]
pub async fn install_app(app: AppHandle, hub: State<'_, Hub>, id: String) -> Result<(), String> {
    let result = hub.install(&app, &id).await;
    hub.emit(&app);
    result
}

/// Asks the user for a copy of the app they already have. False if they cancelled.
#[tauri::command]
pub async fn locate_app(app: AppHandle, hub: State<'_, Hub>, id: String) -> Result<bool, String> {
    let entry = hub.app(&id)?;
    let mut dialog = app.dialog().file().set_title(format!("Where is {}?", entry.product));
    // Programs have no extension of their own on Linux (an AppImage has .AppImage, a one-file
    // program none), so any file is offered there.
    match Os::current() {
        Os::Windows => dialog = dialog.add_filter("Programs", &["exe"]),
        Os::Macos => dialog = dialog.add_filter("Apps", &["app"]),
        Os::Linux => {}
    }
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_file())
        .await
        .map_err(|e| e.to_string())?;
    let Some(file) = picked else { return Ok(false) };
    let path = file.into_path().map_err(|e| e.to_string())?;
    let result = hub.locate(&id, path).await;
    hub.emit(&app);
    result.map(|_| true)
}

#[tauri::command]
pub fn remove_app(app: AppHandle, hub: State<'_, Hub>, id: String) -> Result<(), String> {
    let result = hub.remove(&id);
    hub.emit(&app);
    result
}

#[tauri::command]
pub fn launch_app(
    app: AppHandle,
    hub: State<'_, Hub>,
    id: String,
    action: Option<String>,
    force: bool,
) -> Result<LaunchOutcome, String> {
    hub.launch(&app, &id, action.as_deref(), force)
}

#[tauri::command]
pub fn close_app(app: AppHandle, hub: State<'_, Hub>, id: String) -> Result<(), String> {
    hub.close(&app, &id)
}

#[tauri::command]
pub fn reveal_app(app: AppHandle, hub: State<'_, Hub>, id: String) -> Result<(), String> {
    hub.reveal(&app, &id)
}

#[tauri::command]
pub fn open_releases(app: AppHandle, hub: State<'_, Hub>, id: String) -> Result<(), String> {
    hub.open_releases(&app, &id)
}

#[tauri::command]
pub fn get_settings(app: AppHandle, desktop: State<'_, Desktop>) -> SettingsView {
    desktop.view(&app)
}

#[tauri::command]
pub fn set_settings(app: AppHandle, settings: Settings) -> Result<SettingsView, String> {
    desktop::update_settings(&app, settings)
}

/// Colours the window's frame for the theme the page wears now. Without Pro that is one of
/// everyone's themes, or Raven Suite's own, whatever is asked for.
#[tauri::command]
pub fn set_frame(app: AppHandle, hub: State<'_, Hub>, theme: String) {
    crate::frame::apply(&app, crate::frame::worn(&theme, hub.pro_active()));
}

/// What Discord is told about the game on the PSP, for Settings.
#[tauri::command]
pub fn get_presence(app: AppHandle, presence: State<'_, Presence>) -> PresenceView {
    presence.view(&app)
}

/// Chooses the game Discord shows when no app finds one; none takes the choice away.
#[tauri::command]
pub fn choose_game(app: AppHandle, presence: State<'_, Presence>, game: Option<Game>) -> Result<PresenceView, String> {
    presence.choose(&app, game)
}

/// Raven Suite's website: what the apps do and what Pro adds. GitHub sends this address on to
/// wherever the site is served (https://raven-suite.com/ since December 2026), so installed
/// hubs keep finding it if that changes.
pub const WEBSITE: &str = "https://ryukinouu.github.io/raven-suite/";
/// Where the hub's source code is.
pub const SOURCE: &str = "https://github.com/ryukinouu/raven-suite";

/// Opens Raven Suite's website in the browser. The window names a page; the addresses are
/// here, so the page cannot be made to open any other link.
#[tauri::command]
pub fn open_website(app: AppHandle, page: String) -> Result<(), String> {
    let url = match page.as_str() {
        "home" => WEBSITE.to_string(),
        "pro" => format!("{WEBSITE}#pro"),
        "source" => SOURCE.to_string(),
        _ => return Err("Raven Suite does not know that page.".into()),
    };
    desktop::open_url(&app, &url).map_err(|e| format!("Could not open the browser: {e}"))
}

/// Switches Raven Suite Pro on for this PC with a licence key: the licence service checks the
/// key, and its signed answer is verified and saved (pro.rs).
#[tauri::command]
pub async fn activate_pro(app: AppHandle, hub: State<'_, Hub>, key: String) -> Result<(), String> {
    let result = hub.activate_pro(&key).await;
    hub.emit(&app);
    result
}

/// After Pro was switched on: installs the Pro version of every app the hub installed that
/// has one out and is closed. Answers with the names of the apps that changed, and of those
/// that are open and wait for an update by hand.
#[tauri::command]
pub async fn get_pro_versions(app: AppHandle, hub: State<'_, Hub>) -> Result<crate::hub::ProSwitch, String> {
    let result = hub.get_pro_versions(&app).await;
    hub.emit(&app);
    Ok(result)
}

/// Renews Pro now with the licence key stored on this PC.
#[tauri::command]
pub async fn renew_pro(app: AppHandle, hub: State<'_, Hub>) -> Result<(), String> {
    let result = hub.renew_pro().await;
    hub.emit(&app);
    result
}

/// Takes Pro off this PC: its entitlement and the licence key are deleted.
#[tauri::command]
pub async fn remove_pro(app: AppHandle, hub: State<'_, Hub>) -> Result<(), String> {
    let result = hub.remove_pro().await;
    hub.emit(&app);
    result
}

/// What a support ticket carries from this PC: the system, the installed apps and their logs
/// (support.rs). Reads files, so it runs away from the window's thread.
#[tauri::command(async)]
pub fn support_info(hub: State<'_, Hub>) -> crate::support::SupportInfo {
    hub.support_info()
}

/// Sends a support ticket to Raven, the support desk, and returns its number (RS-XXXXXX).
#[tauri::command]
pub async fn send_ticket(hub: State<'_, Hub>, ticket: crate::support::Ticket) -> Result<String, String> {
    hub.send_ticket(ticket).await
}

/// What was asked of the window from outside it since the last call.
#[tauri::command]
pub fn take_ui_requests(desktop: State<'_, Desktop>) -> Vec<UiRequest> {
    desktop.take_requests()
}

/// Installs the newer Raven Suite found by the last check. On success the hub exits and the
/// installer starts the new version, so this only ever returns an error.
#[tauri::command]
pub async fn install_hub_update(app: AppHandle) -> Result<(), String> {
    crate::update::install(&app).await
}

/// Removes Raven Suite from this computer (uninstall.rs); with `remove_data`, also the apps it
/// downloaded, its caches and its settings. On success the hub exits, so this only ever
/// returns an error.
#[tauri::command]
pub fn uninstall_hub(app: AppHandle, hub: State<'_, Hub>, remove_data: bool) -> Result<(), String> {
    crate::uninstall::run(&app, &hub, remove_data)
}
