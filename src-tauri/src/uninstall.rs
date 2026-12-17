//! Removing Raven Suite from the computer: the Uninstall button in the settings.
//!
//! On Windows the installer's own uninstaller does the work (`uninstall.exe` beside the hub,
//! the one Windows' list of installed apps starts): the hub starts it and exits. It removes the
//! hub, its shortcuts and its start-up entry, and with `/DELETEAPPDATA` also the apps the hub
//! downloaded, its caches and its settings (windows/hooks.nsh).
//!
//! macOS and Linux have no installer, so the hub removes what it made itself: its own program
//! (the app goes to the Trash, the AppImage file is deleted; a running program can remove its
//! own file there), the entry that starts it at login, on Linux its app-menu entries and its
//! `ravensuite://` handler, and if asked the apps it downloaded with its caches and settings.
//!
//! Either way the apps' own settings and files stay, and nothing on a PSP is touched.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::AppHandle;

use crate::hub::{Hub, Snapshot};
use crate::installer::Source;
use crate::platform::Os;
use crate::{autostart, desktop, paths, startmenu};

/// The uninstaller the Windows installer leaves beside the hub's program.
pub const UNINSTALLER: &str = "uninstall.exe";

static STARTED: AtomicBool = AtomicBool::new(false);

/// True once the hub has begun to remove itself: nothing puts its shortcuts back after that.
pub fn started() -> bool {
    STARTED.load(Ordering::SeqCst)
}

/// How this copy of the hub is on the computer, which decides how it is removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Installed {
    /// Put there by the Windows installer: its uninstaller.
    Uninstaller(PathBuf),
    /// A macOS app: its bundle, `Raven Suite.app`.
    Bundle(PathBuf),
    /// A Linux AppImage: the file.
    AppImage(PathBuf),
}

/// Finds how the hub that runs as `exe` can be removed (`appimage` is `$APPIMAGE`, the file an
/// AppImage runs from), or says why it cannot remove itself.
pub fn installed(os: Os, exe: &Path, appimage: Option<&Path>) -> Result<Installed, String> {
    match os {
        Os::Windows => exe
            .parent()
            .map(|folder| folder.join(UNINSTALLER))
            .filter(|file| file.is_file())
            .map(Installed::Uninstaller)
            .ok_or_else(|| {
                "This copy of Raven Suite was not put here by its installer, so there is nothing to \
                 uninstall. To remove it, delete its folder."
                    .to_string()
            }),
        Os::Macos => {
            if autostart::unfit_place(exe).is_some() {
                return Err("Raven Suite runs from its disk image or from where it was downloaded, and \
                            cannot remove itself from there. Quit it and delete it yourself."
                    .into());
            }
            bundle_of(exe)
                .map(Installed::Bundle)
                .ok_or_else(|| "This copy of Raven Suite is not an app, so it cannot remove itself.".to_string())
        }
        Os::Linux => appimage
            .filter(|file| file.is_file())
            .map(|file| Installed::AppImage(file.to_path_buf()))
            .ok_or_else(|| {
                "This copy of Raven Suite does not run from its AppImage file, so it cannot remove itself."
                    .to_string()
            }),
    }
}

/// The app bundle a program runs from: `/Applications/Raven Suite.app` for
/// `/Applications/Raven Suite.app/Contents/MacOS/raven-suite`.
pub fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    let fits = macos.file_name()? == "MacOS" && contents.file_name()? == "Contents" && bundle.extension()? == "app";
    fits.then(|| bundle.to_path_buf())
}

/// The uninstaller's switches: `/P` shows its progress and asks nothing (the hub has asked
/// already), `/DELETEAPPDATA` is its "Delete the application data" box, ticked.
pub fn uninstaller_args(remove_data: bool) -> Vec<&'static str> {
    let mut args = vec!["/P"];
    if remove_data {
        args.push("/DELETEAPPDATA");
    }
    args
}

/// Why Raven Suite cannot be removed right now, if it cannot: an app is being installed, or the
/// apps are to go too and one that the hub downloaded is running (its program is in use).
pub fn blocker(snapshot: &Snapshot, remove_data: bool) -> Option<String> {
    if let Some(app) = snapshot.apps.iter().find(|a| a.busy) {
        return Some(format!("{} is being installed. Try again when that is done.", app.name));
    }
    if !remove_data {
        return None;
    }
    let running: Vec<&str> = snapshot
        .apps
        .iter()
        .filter(|a| a.running && a.installed.as_ref().is_some_and(|i| i.source == Source::Downloaded))
        .map(|a| a.name.as_str())
        .collect();
    match running.as_slice() {
        [] => None,
        [one] => Some(format!("Close {one} first.")),
        [first @ .., last] => Some(format!("Close {} and {last} first.", first.join(", "))),
    }
}

/// Whether this user can remove things from `folder`: tried with a file of the hub's own.
pub fn can_change(folder: &Path) -> bool {
    let probe = folder.join(format!(".raven-suite-{}", std::process::id()));
    let made = std::fs::File::create(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    made
}

/// Deletes a file or a folder with everything in it. Nothing there is not an error.
pub fn remove_all(path: &Path) -> std::io::Result<()> {
    let result = match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => std::fs::remove_dir_all(path),
        Ok(_) => std::fs::remove_file(path),
        Err(e) => Err(e),
    };
    match result {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Puts `item` in the Trash folder `trash` under a name nothing there has yet (`Raven Suite.app`,
/// `Raven Suite 2.app`, …) and returns where it went. Without a Trash, or when the item cannot
/// be moved there (another disk, a Trash the hub may not write to), it is deleted: `None`.
pub fn discard(item: &Path, trash: Option<&Path>) -> std::io::Result<Option<PathBuf>> {
    if let (Some(trash), Some(name)) = (trash.filter(|t| t.is_dir()), item.file_name()) {
        let name = Path::new(name);
        let stem = name.file_stem().unwrap_or(name.as_os_str()).to_string_lossy().into_owned();
        let extension = name.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let free = (1..=99)
            .map(|n| if n == 1 { trash.join(name) } else { trash.join(format!("{stem} {n}{extension}")) })
            .find(|candidate| std::fs::symlink_metadata(candidate).is_err());
        if let Some(to) = free {
            if std::fs::rename(item, &to).is_ok() {
                return Ok(Some(to));
            }
        }
    }
    remove_all(item).map(|()| None)
}

/// The folders the hub's window (its web view) keeps for itself on macOS and Linux, named after
/// the hub's identifier. They go with the hub's settings. (On Windows the uninstaller removes
/// its own.)
pub fn webview_places(os: Os, home: &Path, var: impl Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    const ID: &str = autostart::AGENT_LABEL;
    let xdg = |name: &str, fallback: &[&str]| {
        var(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| fallback.iter().fold(home.to_path_buf(), |p, part| p.join(part)))
            .join(ID)
    };
    match os {
        Os::Windows => Vec::new(),
        Os::Macos => {
            let library = home.join("Library");
            vec![
                library.join("Application Support").join(ID),
                library.join("Caches").join(ID),
                library.join("WebKit").join(ID),
                library.join("HTTPStorages").join(ID),
                library.join("Saved Application State").join(format!("{ID}.savedState")),
                library.join("Preferences").join(format!("{ID}.plist")),
            ]
        }
        Os::Linux => vec![
            xdg("XDG_DATA_HOME", &[".local", "share"]),
            xdg("XDG_CACHE_HOME", &[".cache"]),
            xdg("XDG_CONFIG_HOME", &[".config"]),
        ],
    }
}

/// Removes the hub's entries from a Linux desktop: the app menu's (the apps' and its own, with
/// their icons) and the hidden one that opens `ravensuite://` links. Other programs' entries in
/// `folder` stay.
pub fn remove_desktop_entries(folder: &Path, icons: &Path, hub: &Path) {
    if let Err(e) = startmenu::sync_desktop_entries(folder, icons, hub, &[], None) {
        eprintln!("Uninstall: {e}");
    }
    let _ = std::fs::remove_file(folder.join(startmenu::LINK_HANDLER));
}

/// Removes Raven Suite from this computer; with `remove_data`, also the apps it downloaded, its
/// caches and its settings. On success the hub exits, so the window only ever hears an error.
pub fn run(app: &AppHandle, hub: &Hub, remove_data: bool) -> Result<(), String> {
    if !desktop::system_integration() {
        return Err("This is a development build of Raven Suite: nothing is installed that could be removed.".into());
    }
    let exe = std::env::current_exe().map_err(|e| format!("Raven Suite could not tell where it is: {e}"))?;
    let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from);
    let how = installed(Os::current(), &exe, appimage.as_deref())?;
    if let Some(reason) = blocker(&hub.snapshot_now(), remove_data) {
        return Err(reason);
    }
    STARTED.store(true, Ordering::SeqCst);
    if let Err(e) = remove(&how, remove_data) {
        STARTED.store(false, Ordering::SeqCst);
        return Err(e);
    }
    app.exit(0);
    Ok(())
}

fn remove(how: &Installed, remove_data: bool) -> Result<(), String> {
    match how {
        Installed::Uninstaller(file) => {
            // Started away from the hub's folder, which the uninstaller is about to remove.
            std::process::Command::new(file)
                .args(uninstaller_args(remove_data))
                .current_dir(std::env::temp_dir())
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map(drop)
                .map_err(|e| format!("Raven Suite's uninstaller could not start: {e}"))
        }
        Installed::Bundle(program) | Installed::AppImage(program) => {
            let cannot = |why: String| {
                format!("Raven Suite could not remove {}: {why}. Quit it and delete it yourself.", program.display())
            };
            // The program first: when it cannot go, nothing else has changed.
            if !program.parent().is_some_and(can_change) {
                return Err(cannot("its folder cannot be changed".into()));
            }
            let trash = match how {
                Installed::Bundle(_) => dirs::home_dir().map(|home| home.join(".Trash")),
                _ => None,
            };
            discard(program, trash.as_deref()).map_err(|e| cannot(e.to_string()))?;
            remove_system_entries(program);
            if remove_data {
                remove_data_folders();
            }
            Ok(())
        }
    }
}

/// macOS and Linux: the entry that starts the hub at login, and on Linux its desktop entries.
fn remove_system_entries(hub: &Path) {
    if let Err(e) = autostart::set(false) {
        eprintln!("Uninstall: {e}");
    }
    if Os::current() != Os::Linux {
        return;
    }
    let folder = paths::start_menu_dir();
    remove_desktop_entries(&folder, &paths::local_dir().join("icons"), hub);
    let mut command = std::process::Command::new("update-desktop-database");
    command.arg(&folder).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    crate::platform::clean_command(&mut command);
    let _ = command.status();
}

/// macOS and Linux: the apps the hub downloaded and its caches, its settings, and the window's
/// own folders. What cannot be removed stays; the hub is gone by then.
fn remove_data_folders() {
    let mut places = vec![paths::local_dir(), paths::roaming_dir()];
    // Under RAVEN_SUITE_HOME (tests and trials) the window's folders are still the real ones.
    if !paths::is_overridden() {
        if let Some(home) = dirs::home_dir() {
            places.extend(webview_places(Os::current(), &home, |name| std::env::var(name).ok()));
        }
    }
    for place in places {
        if let Err(e) = remove_all(&place) {
            eprintln!("Uninstall: {}: {e}", place.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::testing::{app_view, snapshot};
    use crate::hub::InstalledView;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("raven-uninstall-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn windows_uses_the_uninstaller_beside_the_hub() {
        let dir = scratch("windows");
        let exe = dir.join("raven-suite.exe");
        let error = installed(Os::Windows, &exe, None).unwrap_err();
        assert!(error.contains("not put here by its installer"), "{error}");
        std::fs::write(dir.join(UNINSTALLER), b"").unwrap();
        assert_eq!(installed(Os::Windows, &exe, None), Ok(Installed::Uninstaller(dir.join(UNINSTALLER))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_uninstaller_asks_nothing_and_takes_the_data_only_when_told() {
        assert_eq!(uninstaller_args(false), ["/P"]);
        assert_eq!(uninstaller_args(true), ["/P", "/DELETEAPPDATA"]);
    }

    #[test]
    fn a_mac_app_is_removed_as_its_bundle() {
        let exe = Path::new("/Applications/Raven Suite.app/Contents/MacOS/raven-suite");
        assert_eq!(
            installed(Os::Macos, exe, None),
            Ok(Installed::Bundle(PathBuf::from("/Applications/Raven Suite.app")))
        );
        // A development build is no bundle.
        let error = installed(Os::Macos, Path::new("/Users/me/raven-suite/target/debug/raven-suite"), None);
        assert!(error.unwrap_err().contains("not an app"));
        // Run from the disk image, or from a hidden copy of the download: not really there.
        for elsewhere in [
            "/Volumes/Raven Suite/Raven Suite.app/Contents/MacOS/raven-suite",
            "/private/var/folders/ab/T/AppTranslocation/1234/d/Raven Suite.app/Contents/MacOS/raven-suite",
        ] {
            let error = installed(Os::Macos, Path::new(elsewhere), None).unwrap_err();
            assert!(error.contains("delete it yourself"), "{error}");
        }
    }

    #[test]
    fn a_linux_hub_is_removed_as_its_appimage_file() {
        let dir = scratch("linux");
        let file = dir.join("Raven Suite.AppImage");
        let exe = Path::new("/tmp/.mount_RavenXYZ/usr/bin/raven-suite");
        assert!(installed(Os::Linux, exe, None).is_err());
        assert!(installed(Os::Linux, exe, Some(&file)).is_err(), "the file is gone");
        std::fs::write(&file, b"").unwrap();
        assert_eq!(installed(Os::Linux, exe, Some(&file)), Ok(Installed::AppImage(file.clone())));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_is_removed_while_an_app_installs_or_a_downloaded_app_runs() {
        let downloaded = |id: &str, name: &str, source: Source| {
            let mut app = app_view(id, name);
            app.running = true;
            app.installed = Some(InstalledView {
                source,
                path: "program".into(),
                tag: None,
                version: None,
                published_at: None,
                installed_at: 0,
                pro: false,
            });
            app
        };
        let quiet = snapshot(vec![app_view("read", "Read")]);
        assert_eq!(blocker(&quiet, true), None);

        let mut installing = app_view("project", "Project");
        installing.busy = true;
        let busy = snapshot(vec![installing]);
        assert_eq!(blocker(&busy, false).as_deref(), Some("Project is being installed. Try again when that is done."));

        // A running app only matters when its program goes too, and only the hub's own copy.
        let one = snapshot(vec![downloaded("read", "Read", Source::Downloaded), downloaded("own", "Own", Source::Located)]);
        assert_eq!(blocker(&one, false), None);
        assert_eq!(blocker(&one, true).as_deref(), Some("Close Read first."));
        let three = snapshot(vec![
            downloaded("read", "Read", Source::Downloaded),
            downloaded("manage", "Manage", Source::Downloaded),
            downloaded("control", "Control", Source::Downloaded),
        ]);
        assert_eq!(blocker(&three, true).as_deref(), Some("Close Read, Manage and Control first."));
    }

    #[test]
    fn the_program_goes_to_the_trash_under_a_free_name_or_is_deleted() {
        let dir = scratch("discard");
        let trash = dir.join("Trash");
        std::fs::create_dir_all(&trash).unwrap();
        let bundle = |folder: &str| {
            let bundle = dir.join(folder).join("Raven Suite.app");
            std::fs::create_dir_all(bundle.join("Contents").join("MacOS")).unwrap();
            std::fs::write(bundle.join("Contents").join("MacOS").join("raven-suite"), b"program").unwrap();
            bundle
        };

        let first = bundle("one");
        assert_eq!(discard(&first, Some(&trash)).unwrap(), Some(trash.join("Raven Suite.app")));
        assert!(!first.exists());
        assert!(trash.join("Raven Suite.app").join("Contents").join("MacOS").join("raven-suite").is_file());

        // An earlier one is already in the Trash: the next gets a number, as the Finder gives.
        let second = bundle("two");
        assert_eq!(discard(&second, Some(&trash)).unwrap(), Some(trash.join("Raven Suite 2.app")));
        assert!(!second.exists());

        // No Trash (Linux), or one that is not there: deleted.
        let third = bundle("three");
        assert_eq!(discard(&third, None).unwrap(), None);
        assert!(!third.exists());
        let file = dir.join("Raven Suite.AppImage");
        std::fs::write(&file, b"program").unwrap();
        assert_eq!(discard(&file, Some(&dir.join("no-trash"))).unwrap(), None);
        assert!(!file.exists());

        // Gone already: nothing to do.
        assert_eq!(discard(&file, None).unwrap(), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_can_be_changed_when_a_file_can_be_made_in_it() {
        let dir = scratch("change");
        assert!(can_change(&dir));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "the trial file is gone again");
        assert!(!can_change(&dir.join("not-there")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_hubs_desktop_entries_go_and_other_programs_stay() {
        let dir = scratch("entries");
        let folder = dir.join("applications");
        let icons = dir.join("icons");
        let hub = Path::new("/home/me/Raven Suite.AppImage");
        let read = startmenu::Wanted {
            id: "read".into(),
            product: "PSP-Journal".into(),
            description: "Stories on the PSP".into(),
            icon: PathBuf::new(),
            accent: Some("#f0716a".into()),
            glyph: Some("book".into()),
        };
        startmenu::sync_desktop_entries(&folder, &icons, hub, &[read], Some(&b"png"[..])).unwrap();
        std::fs::write(folder.join(startmenu::LINK_HANDLER), startmenu::link_handler_entry(hub)).unwrap();
        std::fs::write(folder.join("other.desktop"), "[Desktop Entry]\nName=Other\n").unwrap();
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 4);

        remove_desktop_entries(&folder, &icons, hub);
        let left: Vec<String> =
            std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(left, ["other.desktop"]);
        assert!(!icons.exists(), "the entries' icons went with them");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_web_views_folders_are_named_after_the_hubs_identifier() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(conf["identifier"], autostart::AGENT_LABEL);

        let home = Path::new("/home/me");
        let none = |_: &str| None;
        assert!(webview_places(Os::Windows, home, none).is_empty());
        let mac = webview_places(Os::Macos, Path::new("/Users/me"), none);
        assert!(mac.contains(&PathBuf::from("/Users/me/Library/WebKit/io.github.ryukinouu.ravensuite")));
        assert!(mac.contains(&PathBuf::from("/Users/me/Library/Caches/io.github.ryukinouu.ravensuite")));
        assert_eq!(
            webview_places(Os::Linux, home, none),
            [
                PathBuf::from("/home/me/.local/share/io.github.ryukinouu.ravensuite"),
                PathBuf::from("/home/me/.cache/io.github.ryukinouu.ravensuite"),
                PathBuf::from("/home/me/.config/io.github.ryukinouu.ravensuite"),
            ]
        );
        // A folder the user moved counts when it is a whole path (which starts with a drive here).
        let big = if cfg!(windows) { "C:/big/cache" } else { "/big/cache" };
        let moved = |name: &str| (name == "XDG_CACHE_HOME").then(|| big.to_string());
        assert_eq!(webview_places(Os::Linux, home, moved)[1], Path::new(big).join("io.github.ryukinouu.ravensuite"));
    }

    #[test]
    fn removing_takes_files_and_whole_folders_and_does_not_mind_nothing() {
        let dir = scratch("remove");
        let folder = dir.join("Raven Suite");
        std::fs::create_dir_all(folder.join("apps").join("read")).unwrap();
        std::fs::write(folder.join("apps").join("read").join("program"), b"x").unwrap();
        remove_all(&folder).unwrap();
        assert!(!folder.exists());
        remove_all(&folder).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
