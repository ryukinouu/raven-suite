//! The system the hub runs on, and what differs between systems beyond files and folders: their
//! names, the Linux desktop (X11 or Wayland, WebKitGTK's renderer), and the environment the
//! programs the hub starts are given.
//!
//! The rules are plain functions of the environment they are handed, so that the tests check
//! every system's on any system.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Os {
    Windows,
    Macos,
    Linux,
}

impl Os {
    pub const ALL: [Os; 3] = [Os::Windows, Os::Macos, Os::Linux];

    /// The system this hub was built for.
    pub const fn current() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Macos
        } else {
            Os::Linux
        }
    }

    /// How the catalog names it (`release.assets`, an action's `os`).
    pub fn key(self) -> &'static str {
        match self {
            Os::Windows => "windows",
            Os::Macos => "macos",
            Os::Linux => "linux",
        }
    }

    pub fn from_key(key: &str) -> Option<Os> {
        Os::ALL.into_iter().find(|os| os.key() == key)
    }

    /// How people name it.
    pub fn name(self) -> &'static str {
        match self {
            Os::Windows => "Windows",
            Os::Macos => "macOS",
            Os::Linux => "Linux",
        }
    }

    /// Where the date and time are set, for messages such as Pro's.
    pub fn settings_place(self) -> &'static str {
        match self {
            Os::Windows => "Windows",
            Os::Macos => "System Settings",
            Os::Linux => "your system's settings",
        }
    }
}

/// The program to start the hub with from outside it (app-menu entries, start at login): the
/// AppImage file when the hub runs from one (its own executable is then inside the AppImage's
/// temporary mount, gone once it exits), else the hub's executable.
pub fn hub_program() -> Option<std::path::PathBuf> {
    if cfg!(target_os = "linux") {
        let appimage = std::env::var_os("APPIMAGE").map(std::path::PathBuf::from);
        if let Some(file) = appimage.filter(|p| p.is_file()) {
            return Some(file);
        }
    }
    std::env::current_exe().ok()
}

fn real_env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// A Wayland session: Wayland's socket is set, or the session says it is one. (A program in
/// such a session can still use X11 through XWayland, but global key grabs and window
/// placement then work only among X11 windows.)
pub fn is_wayland_with(var: impl Fn(&str) -> Option<String>) -> bool {
    var("WAYLAND_DISPLAY").is_some_and(|v| !v.trim().is_empty())
        || var("XDG_SESSION_TYPE").is_some_and(|v| v.trim().eq_ignore_ascii_case("wayland"))
}

pub fn is_wayland() -> bool {
    cfg!(target_os = "linux") && is_wayland_with(real_env)
}

// ---- WebKitGTK ------------------------------------------------------------------------------

/// The WebKitGTK switches the hub sets for its own window on Linux, unless the user has set them
/// (to anything, `0` included, which keeps WebKit's default):
///
/// - `WEBKIT_DISABLE_DMABUF_RENDERER=1`, always. WebKit's DMA-BUF renderer is what leaves the
///   window blank, or makes it crash ("Error 71 (Protocol error) dispatching to Wayland
///   display"), with NVIDIA's driver and in some virtual machines, on Wayland and on X11. The
///   renderer used instead is a little slower, which a page like the hub's never shows.
/// - `WEBKIT_DISABLE_COMPOSITING_MODE=1` as well on Wayland with NVIDIA's driver, where turning
///   off the DMA-BUF renderer alone is not always enough. It costs smooth animations, so only
///   there.
pub fn webkit_settings(
    var: impl Fn(&str) -> Option<String>,
    wayland: bool,
    nvidia: bool,
) -> Vec<(&'static str, &'static str)> {
    let mut out = Vec::new();
    if var("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        out.push(("WEBKIT_DISABLE_DMABUF_RENDERER", "1"));
    }
    if wayland && nvidia && var("WEBKIT_DISABLE_COMPOSITING_MODE").is_none() {
        out.push(("WEBKIT_DISABLE_COMPOSITING_MODE", "1"));
    }
    out
}

/// The variables the hub set for itself, which the programs it starts must not inherit.
static HUB_SET: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// Sets the WebKitGTK switches above. Call first thing in `main`, before any thread or window
/// exists. Does nothing on Windows and macOS.
pub fn prepare_webview() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let nvidia = std::path::Path::new("/proc/driver/nvidia/version").exists()
        || std::path::Path::new("/sys/module/nvidia").exists();
    let settings = webkit_settings(real_env, is_wayland(), nvidia);
    for (name, value) in &settings {
        // The process has a single thread at this point (the contract of this function).
        std::env::set_var(name, value);
    }
    let _ = HUB_SET.set(settings.iter().map(|(name, _)| name.to_string()).collect());
}

// ---- the environment of the programs the hub starts -------------------------------------------

/// What to change in the environment the hub passes on to a program it starts.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ChildEnv {
    pub remove: Vec<String>,
    pub set: Vec<(String, String)>,
}

/// Variables an AppImage's start-up script sets for the hub itself; an app must not inherit
/// them, or it may load the hub's copies of GTK and its modules instead of its own or the
/// system's. Those that hold a folder inside the AppImage are found by that as well.
const APPIMAGE_ONLY: &[&str] = &[
    "APPDIR",
    "APPIMAGE",
    "ARGV0",
    "OWD",
    "APPIMAGE_GTK_THEME",
    "GDK_PIXBUF_MODULE_FILE",
    "GDK_PIXBUF_MODULEDIR",
    "GIO_MODULE_DIR",
    "GTK_DATA_PREFIX",
    "GTK_EXE_PREFIX",
    "GTK_IM_MODULE_DIR",
    "GTK_IM_MODULE_FILE",
    "GTK_PATH",
    "GSETTINGS_SCHEMA_DIR",
    "PYTHONHOME",
];

/// The environment for a program the hub starts, from the hub's own (`vars`): without what the
/// hub set for itself (`hub_set`, see `prepare_webview`), and, when the hub runs from an
/// AppImage, without the AppImage's variables and without its folders in lists such as `PATH`,
/// `LD_LIBRARY_PATH` and `XDG_DATA_DIRS`. Everything else, the user's own settings included,
/// is passed on as it is.
pub fn child_env(vars: &[(String, String)], hub_set: &[String]) -> ChildEnv {
    let mut out = ChildEnv::default();
    let get = |name: &str| vars.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str());
    for name in hub_set {
        if get(name).is_some() {
            out.remove.push(name.clone());
        }
    }
    let Some(appdir) = get("APPDIR").map(|d| d.trim_end_matches('/')).filter(|d| d.len() > 1) else {
        return out;
    };
    let inside = |entry: &str| entry == appdir || entry.starts_with(&format!("{appdir}/"));
    for (name, value) in vars {
        if out.remove.contains(name) {
            continue;
        }
        // An empty GTK_THEME is what the AppImage's GTK script leaves when no theme was asked
        // for (it sets GTK_THEME to APPIMAGE_GTK_THEME); it is never the user's.
        let empty_theme = name == "GTK_THEME" && value.is_empty();
        if APPIMAGE_ONLY.contains(&name.as_str()) || empty_theme {
            out.remove.push(name.clone());
            continue;
        }
        let entries: Vec<&str> = value.split(':').collect();
        if !entries.iter().any(|e| inside(e)) {
            continue;
        }
        let mut kept: Vec<&str> = Vec::new();
        for entry in entries {
            if !entry.is_empty() && !inside(entry) && !kept.contains(&entry) {
                kept.push(entry);
            }
        }
        if kept.is_empty() {
            out.remove.push(name.clone());
        } else {
            out.set.push((name.clone(), kept.join(":")));
        }
    }
    out
}

/// `child_env` for this process.
pub fn child_env_now() -> ChildEnv {
    let vars: Vec<(String, String)> = std::env::vars_os()
        .filter_map(|(n, v)| Some((n.into_string().ok()?, v.into_string().ok()?)))
        .collect();
    child_env(&vars, HUB_SET.get().map(Vec::as_slice).unwrap_or(&[]))
}

/// Applies `child_env_now` to a command the hub is about to run.
pub fn clean_command(command: &mut std::process::Command) {
    if cfg!(windows) {
        return;
    }
    let env = child_env_now();
    for name in &env.remove {
        command.env_remove(name);
    }
    for (name, value) in &env.set {
        command.env(name, value);
    }
}

/// Opens a folder or a web address with the desktop's own program for it, the way the opener
/// plugin would, but with a clean environment (`clean_command`): `xdg-open` run with an
/// AppImage's libraries on its path can start a browser or file manager that fails to load.
#[cfg(target_os = "linux")]
pub fn open_on_desktop(target: &str) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let mut last = String::new();
    for (program, args) in [("xdg-open", &[][..]), ("gio", &["open"][..])] {
        let mut command = Command::new(program);
        command.args(args).arg(target).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        clean_command(&mut command);
        match command.spawn() {
            Ok(mut child) => {
                // Reaped in the background; xdg-open may wait for the program it starts.
                std::thread::spawn(move || child.wait());
                return Ok(());
            }
            Err(e) => last = format!("{program}: {e}"),
        }
    }
    Err(format!("Could not open {target}: {last}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| pairs.iter().find(|(n, _)| *n == name).map(|(_, v)| v.to_string())
    }

    fn owned(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect()
    }

    #[test]
    fn systems_have_keys_and_names() {
        for os in Os::ALL {
            assert_eq!(Os::from_key(os.key()), Some(os));
        }
        assert_eq!(Os::from_key("freebsd"), None);
        assert_eq!(Os::Macos.name(), "macOS");
        assert_eq!(serde_json::to_string(&Os::Macos).unwrap(), "\"macos\"");
        // The text Windows users see stays what it was.
        assert_eq!(Os::Windows.settings_place(), "Windows");
        if cfg!(windows) {
            assert_eq!(Os::current(), Os::Windows);
        }
    }

    #[test]
    fn wayland_is_told_by_the_session() {
        assert!(is_wayland_with(env(&[("WAYLAND_DISPLAY", "wayland-0")])));
        assert!(is_wayland_with(env(&[("XDG_SESSION_TYPE", "wayland")])));
        assert!(!is_wayland_with(env(&[("XDG_SESSION_TYPE", "x11"), ("DISPLAY", ":0")])));
        assert!(!is_wayland_with(env(&[("WAYLAND_DISPLAY", "")])));
        assert!(!is_wayland_with(env(&[])));
    }

    #[test]
    fn webkit_switches_are_set_unless_the_user_chose() {
        assert_eq!(webkit_settings(env(&[]), false, false), [("WEBKIT_DISABLE_DMABUF_RENDERER", "1")]);
        assert_eq!(webkit_settings(env(&[]), true, false), [("WEBKIT_DISABLE_DMABUF_RENDERER", "1")]);
        assert_eq!(
            webkit_settings(env(&[]), true, true),
            [("WEBKIT_DISABLE_DMABUF_RENDERER", "1"), ("WEBKIT_DISABLE_COMPOSITING_MODE", "1")]
        );
        // X11 with NVIDIA: the DMA-BUF switch only.
        assert_eq!(webkit_settings(env(&[]), false, true).len(), 1);
        // The user's own choice, 0 included, stays.
        let chosen = env(&[("WEBKIT_DISABLE_DMABUF_RENDERER", "0"), ("WEBKIT_DISABLE_COMPOSITING_MODE", "0")]);
        assert!(webkit_settings(chosen, true, true).is_empty());
    }

    #[test]
    fn apps_do_not_inherit_what_the_hub_set_for_itself() {
        let vars = owned(&[("WEBKIT_DISABLE_DMABUF_RENDERER", "1"), ("HOME", "/home/me")]);
        let env = child_env(&vars, &["WEBKIT_DISABLE_DMABUF_RENDERER".into()]);
        assert_eq!(env, ChildEnv { remove: vec!["WEBKIT_DISABLE_DMABUF_RENDERER".into()], set: vec![] });
        // Set by the user, not the hub: passed on.
        assert_eq!(child_env(&vars, &[]), ChildEnv::default());
    }

    #[test]
    fn apps_do_not_inherit_the_hubs_appimage() {
        let m = "/tmp/.mount_RavenSabc123";
        let vars = owned(&[
            ("APPDIR", m),
            ("APPIMAGE", "/home/me/Apps/RavenSuite-linux-x86_64.AppImage"),
            ("ARGV0", "./RavenSuite-linux-x86_64.AppImage"),
            ("OWD", "/home/me"),
            ("PATH", &format!("{m}/usr/bin:/usr/local/bin:/usr/bin:/bin")),
            ("LD_LIBRARY_PATH", &format!("{m}/usr/lib:{m}/usr/lib/x86_64-linux-gnu")),
            ("XDG_DATA_DIRS", &format!("{m}/usr/share:/usr/share:/usr/local/share:/usr/share")),
            ("GSETTINGS_SCHEMA_DIR", &format!("{m}//usr/share/glib-2.0/schemas")),
            ("GDK_PIXBUF_MODULE_FILE", &format!("{m}/usr/lib/gdk-pixbuf-2.0/loaders.cache")),
            ("GTK_THEME", ""),
            ("HOME", "/home/me"),
            ("WAYLAND_DISPLAY", "wayland-0"),
            ("LANG", "en_CA.UTF-8"),
        ]);
        let env = child_env(&vars, &["WEBKIT_DISABLE_DMABUF_RENDERER".into()]);
        let mut removed = env.remove.clone();
        removed.sort();
        assert_eq!(
            removed,
            [
                "APPDIR",
                "APPIMAGE",
                "ARGV0",
                "GDK_PIXBUF_MODULE_FILE",
                "GSETTINGS_SCHEMA_DIR",
                "GTK_THEME",
                "LD_LIBRARY_PATH",
                "OWD"
            ]
        );
        assert_eq!(
            env.set,
            [
                ("PATH".to_string(), "/usr/local/bin:/usr/bin:/bin".to_string()),
                ("XDG_DATA_DIRS".to_string(), "/usr/share:/usr/local/share".to_string()),
            ]
        );
        // A folder that only starts like the AppImage's is not inside it.
        let near = owned(&[("APPDIR", m), ("PATH", &format!("{m}x/bin:/usr/bin"))]);
        assert_eq!(child_env(&near, &[]).set, []);
    }
}
