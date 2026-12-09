//! The icon in the notification area (the menu bar on macOS). A click opens the hub; its menu
//! starts (or shows) each installed app, opens the hub, or quits it. The tooltip says which apps
//! are running.
//!
//! On Linux the icon is an AppIndicator, drawn by the desktop's StatusNotifier host. The library
//! for it is loaded when the icon is made, and its absence would end the hub, so without it the
//! hub goes without an icon (desktop.rs then lets closing the window quit the hub). Without a
//! host, the library falls back to GTK's own tray icon, which only X11 has: on Wayland the icon
//! is made once a host appears (a panel that starts after the hub, at sign-in), and not before.

use std::sync::Mutex;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::catalog::Status;
use crate::desktop;
use crate::hub::{InstallState, Snapshot};

pub const ID: &str = "raven-suite";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Open,
    App { id: String, label: String },
    Separator,
    Quit,
}

/// The menu for the current state of the apps.
pub fn items(snapshot: &Snapshot) -> Vec<Item> {
    let apps: Vec<Item> = snapshot
        .apps
        .iter()
        .filter(|a| a.status == Status::Available && matches!(a.install_state, InstallState::Installed))
        .map(|a| Item::App {
            id: a.id.clone(),
            label: format!("{} {}", if a.running { "Open" } else { "Launch" }, a.name),
        })
        .collect();
    let mut out = vec![Item::Open];
    if !apps.is_empty() {
        out.push(Item::Separator);
        out.extend(apps);
    }
    out.extend([Item::Separator, Item::Quit]);
    out
}

pub fn tooltip(snapshot: &Snapshot) -> String {
    let running: Vec<&str> =
        snapshot.apps.iter().filter(|a| a.running).map(|a| a.name.as_str()).collect();
    match running.as_slice() {
        [] => "Raven Suite".into(),
        [one] => format!("Raven Suite: {one} is running"),
        [rest @ .., last] => format!("Raven Suite: {} and {last} are running", rest.join(", ")),
    }
}

/// What the tray shows now, so that it is only rebuilt when that changes.
#[derive(Default)]
pub struct TrayState(Mutex<Option<(Vec<Item>, String)>>);

fn build_menu(app: &AppHandle, items: &[Item]) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    for item in items {
        match item {
            Item::Open => {
                menu.append(&MenuItem::with_id(app, "open", "Open Raven Suite", true, None::<&str>)?)?
            }
            Item::App { id, label } => menu.append(&MenuItem::with_id(
                app,
                format!("app:{id}"),
                label,
                true,
                None::<&str>,
            )?)?,
            Item::Separator => menu.append(&PredefinedMenuItem::separator(app)?)?,
            Item::Quit => {
                menu.append(&MenuItem::with_id(app, "quit", "Quit Raven Suite", true, None::<&str>)?)?
            }
        }
    }
    Ok(menu)
}

fn on_menu(app: &AppHandle, id: &str) {
    match id {
        "open" => desktop::show_main(app),
        "quit" => app.exit(0),
        other => {
            if let Some(app_id) = other.strip_prefix("app:") {
                desktop::launch_from_outside(app, app_id);
            }
        }
    }
}

/// Whether the AppIndicator library the tray icon needs can be loaded (Linux).
#[cfg(target_os = "linux")]
fn indicator_library() -> bool {
    ["libayatana-appindicator3.so.1", "libappindicator3.so.1"].iter().any(|name| {
        let name = std::ffi::CString::new(*name).expect("no NUL in the name");
        // SAFETY: dlopen with a NUL-terminated name. The library stays loaded, as it will be
        // used for the icon at once.
        !unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_LAZY | libc::RTLD_GLOBAL) }.is_null()
    })
}

pub fn create(app: &AppHandle, snapshot: &Snapshot) -> tauri::Result<()> {
    #[cfg(target_os = "linux")]
    {
        if !indicator_library() {
            eprintln!("No tray icon: neither libayatana-appindicator3 nor libappindicator3 is installed.");
            return Ok(());
        }
        if crate::platform::is_wayland() && !desktop::status_notifier_host() {
            wait_for_host(app.clone());
            return Ok(());
        }
    }
    build(app, snapshot)
}

/// Makes the icon once the desktop shows tray icons, looking for two minutes.
#[cfg(target_os = "linux")]
fn wait_for_host(app: AppHandle) {
    std::thread::spawn(move || {
        for _ in 0..60 {
            std::thread::sleep(std::time::Duration::from_secs(2));
            if desktop::status_notifier_host() {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    let snapshot = handle.state::<crate::hub::Hub>().snapshot();
                    if handle.tray_by_id(ID).is_none() {
                        if let Err(e) = build(&handle, &snapshot) {
                            eprintln!("Tray icon: {e}");
                        }
                    }
                });
                return;
            }
        }
    });
}

fn build(app: &AppHandle, snapshot: &Snapshot) -> tauri::Result<()> {
    let items = items(snapshot);
    let tip = tooltip(snapshot);
    let mut builder = TrayIconBuilder::with_id(ID)
        .tooltip(&tip)
        .menu(&build_menu(app, &items)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| on_menu(app, event.id().as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                desktop::show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    *app.state::<TrayState>().0.lock().unwrap() = Some((items, tip));
    Ok(())
}

/// Brings the menu and tooltip up to date with `snapshot`, if they changed.
pub fn update(app: &AppHandle, snapshot: &Snapshot) {
    let (Some(state), Some(tray)) = (app.try_state::<TrayState>(), app.tray_by_id(ID)) else {
        return;
    };
    let items = items(snapshot);
    let tip = tooltip(snapshot);
    let mut current = state.0.lock().unwrap();
    let Some((shown_items, shown_tip)) = current.as_mut() else { return };
    if *shown_items != items {
        if let Ok(menu) = build_menu(app, &items) {
            let _ = tray.set_menu(Some(menu));
            *shown_items = items;
        }
    }
    if *shown_tip != tip {
        let _ = tray.set_tooltip(Some(&tip));
        *shown_tip = tip;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::testing::{app_view, snapshot};

    #[test]
    fn menu_lists_installed_apps_with_the_right_verb() {
        let mut project = app_view("project", "Project");
        project.install_state = InstallState::Installed;
        project.running = true;
        let mut read = app_view("read", "Read");
        read.install_state = InstallState::Installed;
        let not_installed = app_view("other", "Other");
        let mut soon = app_view("connect", "Connect");
        soon.status = Status::ComingSoon;
        soon.install_state = InstallState::Installed;

        let items = items(&snapshot(vec![project, read, not_installed, soon]));
        assert_eq!(
            items,
            vec![
                Item::Open,
                Item::Separator,
                Item::App { id: "project".into(), label: "Open Project".into() },
                Item::App { id: "read".into(), label: "Launch Read".into() },
                Item::Separator,
                Item::Quit,
            ]
        );
    }

    #[test]
    fn no_installed_apps_means_a_short_menu() {
        let items = items(&snapshot(vec![app_view("project", "Project")]));
        assert_eq!(items, vec![Item::Open, Item::Separator, Item::Quit]);
    }

    #[test]
    fn tooltip_names_running_apps() {
        let mut a = app_view("project", "Project");
        let mut b = app_view("read", "Read");
        let mut c = app_view("connect", "Connect");
        assert_eq!(tooltip(&snapshot(vec![a.clone()])), "Raven Suite");
        a.running = true;
        assert_eq!(tooltip(&snapshot(vec![a.clone(), b.clone()])), "Raven Suite: Project is running");
        b.running = true;
        c.running = true;
        assert_eq!(
            tooltip(&snapshot(vec![a, b, c])),
            "Raven Suite: Project, Read and Connect are running"
        );
    }
}
