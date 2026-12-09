//! Updates of the hub itself, through Tauri's updater: `latest.json` and the signed update in
//! the newest release of this repository. Apps the hub started keep running. Updates must be
//! signed with the key whose public half is in `tauri.conf.json`, wherever they are downloaded
//! from.
//!
//! - Windows: the NSIS installer runs without questions, and starts the new hub when it is done.
//! - macOS: the new `Raven Suite.app` (from `.app.tar.gz`) replaces the running one, and the hub
//!   starts again.
//! - Linux: the new AppImage replaces the file the hub runs from, and the hub starts again.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Where to look instead of GitHub (a local `latest.json`), for trying an update. Signatures are
/// checked all the same.
pub const URL_OVERRIDE_VAR: &str = "RAVEN_SUITE_UPDATE_URL";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HubUpdate {
    pub version: String,
    pub notes: Option<String>,
}

/// The update found by the last check, ready to install.
#[derive(Default)]
pub struct Updates(Mutex<Option<Update>>);

/// Release builds check for updates; a development build only when told where to look, so it
/// never replaces itself with an installed release.
pub fn enabled() -> bool {
    cfg!(not(debug_assertions)) || std::env::var_os(URL_OVERRIDE_VAR).is_some()
}

/// Left by a hub that exits to be updated. The installer starts the new hub with the old one's
/// command line (`--launch project` when a Start-menu shortcut started it, `--hidden` at
/// sign-in), which should not be acted on again: the new hub shows its window instead.
fn restart_marker() -> PathBuf {
    crate::paths::local_dir().join("updating")
}

/// At start: whether this start is the one after an update. Removes the marker.
pub fn take_restart_marker() -> bool {
    let path = restart_marker();
    let fresh = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < Duration::from_secs(15 * 60));
    let _ = std::fs::remove_file(&path);
    fresh
}

fn updater(app: &AppHandle) -> Result<tauri_plugin_updater::Updater, String> {
    let handle = app.clone();
    let mut builder = app.updater_builder().on_before_exit(move || {
        let marker = restart_marker();
        if let Some(dir) = marker.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&marker, b"");
        // The process ends without Tauri's clean-up, which would leave a dead icon behind.
        if let Some(tray) = handle.tray_by_id(crate::tray::ID) {
            let _ = tray.set_visible(false);
        }
    });
    if let Some(url) = std::env::var(URL_OVERRIDE_VAR).ok().filter(|u| !u.is_empty()) {
        let url = url.parse().map_err(|e| format!("{URL_OVERRIDE_VAR}: {e}"))?;
        builder = builder.endpoints(vec![url]).map_err(|e| e.to_string())?;
    }
    builder.build().map_err(|e| e.to_string())
}

/// Asks whether a newer hub is out. `None` when there is none, or when this build does not check.
pub async fn check(app: &AppHandle) -> Result<Option<HubUpdate>, String> {
    if !enabled() {
        return Ok(None);
    }
    let found = updater(app)?.check().await.map_err(|e| e.to_string())?;
    let view =
        found.as_ref().map(|u| HubUpdate { version: u.version.clone(), notes: u.body.clone() });
    *app.state::<Updates>().0.lock().unwrap() = found;
    Ok(view)
}

/// Downloads the update found by `check`, checks its signature and installs it. On Windows the
/// hub exits here and the installer starts the new version; on macOS and Linux the hub starts
/// again itself, with the marker left as the Windows installer's start would find it.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let update = app
        .state::<Updates>()
        .0
        .lock()
        .unwrap()
        .clone()
        .ok_or("There is no update of Raven Suite to install.")?;
    let result = update.download_and_install(|_, _| {}, || {}).await;
    if result.is_ok() && !cfg!(windows) {
        let marker = restart_marker();
        if let Some(dir) = marker.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&marker, b"");
        app.restart();
    }
    // Reached only when the installer did not start, or the update was not installed.
    let _ = std::fs::remove_file(restart_marker());
    result.map_err(|e| format!("Raven Suite could not update itself: {e}"))
}

#[cfg(test)]
mod tests {
    /// The release workflow checks the tag against tauri.conf.json; the hub shows Cargo's version.
    #[test]
    fn versions_agree() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let package: serde_json::Value = serde_json::from_str(include_str!("../../package.json")).unwrap();
        assert_eq!(conf["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(package["version"], env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn updates_come_from_this_repository_and_are_signed() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let updater = &conf["plugins"]["updater"];
        assert_eq!(
            updater["endpoints"][0],
            "https://github.com/ryukinouu/raven-suite/releases/latest/download/latest.json"
        );
        assert!(updater["pubkey"].as_str().is_some_and(|k| k.len() > 40));
        assert_eq!(conf["bundle"]["createUpdaterArtifacts"], true);
    }
}
