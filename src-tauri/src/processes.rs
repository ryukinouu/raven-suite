//! Starting apps, telling which are running, and finding their windows.
//!
//! An app counts as running when a process runs its program, whoever started it. That matters
//! for PSP-Journal: as a PyInstaller one-file program it runs as two processes (a bootloader and
//! the real app, both from the same file), and on Windows the window belongs to the second.
//!
//! What "runs its program" means on each system:
//! - Windows and Linux: the process's executable is the program file. A Linux AppImage runs as
//!   two processes: the AppImage's own runtime, whose executable is the AppImage file, and the
//!   app, whose executable is inside the AppImage's mount and whose `APPIMAGE` variable names
//!   the file. Both count.
//! - macOS: the process's executable is inside the app's `.app` folder.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::catalog::WindowMatch;
use crate::paths;

/// Whether a process runs `target`, by what the system says about it: its executable (`exe`,
/// Linux's `" (deleted)"` mark for a file replaced since included), and for a Linux AppImage the
/// file its `APPIMAGE` variable names. Paths are compared as `paths::same_file_key` gives them.
pub fn runs_target(exe: Option<&str>, appimage: Option<&str>, target: &str) -> bool {
    let exe = exe.map(|e| e.strip_suffix(" (deleted)").unwrap_or(e));
    let bundle = target.to_ascii_lowercase().ends_with(".app");
    exe.is_some_and(|e| e == target || (bundle && e.starts_with(&format!("{target}/"))))
        || appimage.is_some_and(|a| a == target)
}

/// For each `(app id, program path)`, the processes running that program (sorted IDs).
/// Apps that are not running are absent.
pub fn running(targets: &[(String, PathBuf)]) -> HashMap<String, Vec<u32>> {
    let mut out: HashMap<String, Vec<u32>> = HashMap::new();
    if targets.is_empty() {
        return out;
    }
    imp::scan(targets, &mut out);
    for pids in out.values_mut() {
        pids.sort_unstable();
        pids.dedup();
    }
    out
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::win;

    pub fn scan(targets: &[(String, PathBuf)], out: &mut HashMap<String, Vec<u32>>) {
        // The process list only has file names; look at full paths only for names that match.
        let mut by_name: HashMap<String, Vec<(&str, String)>> = HashMap::new();
        for (id, exe) in targets {
            if let Some(name) = exe.file_name() {
                by_name
                    .entry(name.to_string_lossy().to_lowercase())
                    .or_default()
                    .push((id.as_str(), paths::same_file_key(exe)));
            }
        }
        for (pid, name) in win::processes() {
            let Some(candidates) = by_name.get(&name.to_lowercase()) else { continue };
            let Some(image) = win::image_path(pid) else { continue };
            let key = paths::same_file_key(&image);
            for (id, want) in candidates {
                if *want == key {
                    out.entry((*id).to_string()).or_default().push(pid);
                }
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;

    /// The file an AppImage's process says it runs from (its `APPIMAGE` variable). Only asked
    /// of processes that run from inside an AppImage.
    fn appimage_of(pid: &str, exe: &str) -> Option<String> {
        if !exe.contains("/.mount_") && !exe.contains("/appimage_extracted_") {
            return None;
        }
        let environ = std::fs::read(format!("/proc/{pid}/environ")).ok()?;
        environ
            .split(|&b| b == 0)
            .find_map(|var| var.strip_prefix(b"APPIMAGE="))
            .map(|path| paths::same_file_key(Path::new(&*String::from_utf8_lossy(path))))
    }

    pub fn scan(targets: &[(String, PathBuf)], out: &mut HashMap<String, Vec<u32>>) {
        let wanted: Vec<(&str, String)> =
            targets.iter().map(|(id, exe)| (id.as_str(), paths::same_file_key(exe))).collect();
        let Ok(entries) = std::fs::read_dir("/proc") else { return };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid) = name.to_str().filter(|n| n.bytes().all(|b| b.is_ascii_digit())) else { continue };
            let Ok(exe) = std::fs::read_link(entry.path().join("exe")) else { continue };
            let exe = exe.to_string_lossy().into_owned();
            let mut appimage = None;
            for (id, target) in &wanted {
                let hit = runs_target(Some(&exe), None, target) || {
                    let found = appimage.get_or_insert_with(|| appimage_of(pid, &exe));
                    runs_target(None, found.as_deref(), target)
                };
                if hit {
                    out.entry((*id).to_string()).or_default().push(pid.parse().unwrap_or(0));
                }
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;

    /// Every process ID, from the kernel's list.
    fn all_pids() -> Vec<i32> {
        // SAFETY: with a null buffer, proc_listallpids returns how many processes there are;
        // the second call fills at most the buffer's size in bytes and returns the number of
        // IDs it wrote.
        unsafe {
            let count = libc::proc_listallpids(std::ptr::null_mut(), 0);
            if count <= 0 {
                return Vec::new();
            }
            let mut pids = vec![0i32; count as usize + 64];
            let size = (pids.len() * std::mem::size_of::<i32>()) as i32;
            let written = libc::proc_listallpids(pids.as_mut_ptr().cast(), size);
            pids.truncate(written.max(0) as usize);
            pids
        }
    }

    fn path_of(pid: i32) -> Option<String> {
        let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: the buffer is writable for its length, which is passed with it.
        let len = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
        (len > 0).then(|| String::from_utf8_lossy(&buf[..len as usize]).into_owned())
    }

    pub fn scan(targets: &[(String, PathBuf)], out: &mut HashMap<String, Vec<u32>>) {
        let wanted: Vec<(&str, String)> =
            targets.iter().map(|(id, exe)| (id.as_str(), paths::same_file_key(exe))).collect();
        for pid in all_pids().into_iter().filter(|&p| p > 0) {
            let Some(exe) = path_of(pid) else { continue };
            for (id, target) in &wanted {
                if runs_target(Some(&exe), None, target) {
                    out.entry((*id).to_string()).or_default().push(pid as u32);
                }
            }
        }
    }
}

// ---- windows ----------------------------------------------------------------------------------

#[cfg(windows)]
pub use crate::win::TopWindow;

#[cfg(windows)]
fn matches(w: &TopWindow, m: &WindowMatch) -> bool {
    m.class.as_ref().is_none_or(|c| w.class.eq_ignore_ascii_case(c))
        && m.title.as_ref().is_none_or(|t| w.title == *t)
}

/// Picks the app's main window from its processes' top-level windows: a visible one the
/// catalog describes, else any visible one with a title.
#[cfg(windows)]
pub fn pick_main_window(windows: &[TopWindow], m: &WindowMatch) -> Option<TopWindow> {
    let described = m.class.is_some() || m.title.is_some();
    windows
        .iter()
        .find(|w| w.visible && described && matches(w, m))
        .or_else(|| windows.iter().find(|w| w.visible && !w.title.is_empty()))
        .cloned()
}

#[cfg(windows)]
pub fn main_window(pids: &[u32], m: &WindowMatch) -> Option<TopWindow> {
    pick_main_window(&crate::win::top_windows(pids), m)
}

/// The X11 window (as `wmctrl -lp` lists them: id, desktop, process ID, host, title) of the
/// first of `pids` that has one.
pub fn wmctrl_window(listing: &str, pids: &[u32]) -> Option<String> {
    listing.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let id = fields.next()?;
        let _desktop = fields.next()?;
        let pid: u32 = fields.next()?.parse().ok()?;
        pids.contains(&pid).then(|| id.to_string())
    })
}

/// Brings the app's window to the front. False if that could not be done:
/// - Windows: the window the catalog describes, restored if minimised.
/// - macOS: the app is activated, as clicking it in the Dock would.
/// - Linux: on X11 (and for X11 windows on Wayland) through `wmctrl`, when it is installed.
///   Wayland lets no program raise another's window.
pub fn focus(pids: &[u32], m: &WindowMatch, program: &Path) -> bool {
    #[cfg(windows)]
    {
        let _ = program;
        main_window(pids, m).is_some_and(|w| crate::win::bring_to_front(w.hwnd))
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (pids, m);
        crate::installer::is_app_bundle(program)
            && Command::new("/usr/bin/open").arg("-a").arg(program).status().is_ok_and(|s| s.success())
    }
    #[cfg(target_os = "linux")]
    {
        let _ = (m, program);
        let Ok(listing) = Command::new("wmctrl").arg("-lp").stderr(Stdio::null()).output() else {
            return false;
        };
        let Some(window) = wmctrl_window(&String::from_utf8_lossy(&listing.stdout), pids) else {
            return false;
        };
        Command::new("wmctrl").args(["-i", "-a", &window]).status().is_ok_and(|s| s.success())
    }
}

/// Asks the app to close: on Windows its window, as its close button would, so that the app
/// saves its settings and exits (false if it has no window); on macOS and Linux with the
/// termination signal (SIGTERM), which apps take as a request to quit. An AppImage's own
/// runtime process is left to end with the app, as it does: ending it first would take the
/// app's files away from under it.
pub fn close(pids: &[u32], m: &WindowMatch, program: &Path) -> bool {
    #[cfg(windows)]
    {
        let _ = program;
        main_window(pids, m).is_some_and(|w| crate::win::request_close(w.hwnd))
    }
    #[cfg(unix)]
    {
        let _ = m;
        let appimage = program.to_string_lossy().to_ascii_lowercase().ends_with(".appimage");
        let runtime = |pid: u32| {
            appimage
                && std::fs::read_link(format!("/proc/{pid}/exe"))
                    .is_ok_and(|exe| paths::same_file_key(&exe) == paths::same_file_key(program))
        };
        let apps: Vec<u32> = pids.iter().copied().filter(|&p| !runtime(p)).collect();
        let targets = if apps.is_empty() { pids.to_vec() } else { apps };
        let mut sent = false;
        for pid in targets {
            // SAFETY: kill(2) with a process ID and a signal number; nothing is borrowed.
            sent |= unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) } == 0;
        }
        sent
    }
}

/// Starts a program on its own: not tied to the hub's console, process group or lifetime, so
/// closing the hub leaves it running. Returns the process ID (on macOS, for an app, that of
/// `open`, which starts it). On macOS and Linux the program gets the hub's environment without
/// what the hub set for itself or got from its AppImage (`platform::clean_command`).
pub fn launch(exe: &Path, args: &[String]) -> std::io::Result<u32> {
    #[cfg(target_os = "macos")]
    if crate::installer::is_app_bundle(exe) {
        // Through Launch Services, as a double-click does: the app gets its Dock icon and is
        // brought to the front.
        let mut command = Command::new("/usr/bin/open");
        command.arg("-a").arg(exe);
        if !args.is_empty() {
            command.arg("--args").args(args);
        }
        return spawn_detached(command);
    }
    let mut command = Command::new(exe);
    command.args(args);
    if let Some(dir) = exe.parent() {
        command.current_dir(dir);
    }
    spawn_detached(command)
}

fn spawn_detached(mut command: Command) -> std::io::Result<u32> {
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
        Ok(command.spawn()?.id())
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // A process group of its own: a Ctrl+C or a closed terminal meant for the hub does not
        // reach the app.
        command.process_group(0);
        crate::platform::clean_command(&mut command);
        let mut child = command.spawn()?;
        let pid = child.id();
        // Collected when it exits, so that it does not linger as a zombie while the hub runs.
        std::thread::spawn(move || child.wait());
        Ok(pid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    fn w(class: &str, title: &str, visible: bool) -> TopWindow {
        TopWindow { hwnd: 1, pid: 1, class: class.into(), title: title.into(), visible }
    }

    #[cfg(windows)]
    #[test]
    fn main_window_prefers_the_described_one() {
        let windows = vec![
            w("IME", "Default IME", false),
            w("TkChild", "helper", true),
            w("TkTopLevel", "PSP-Journal", true),
        ];
        let m = WindowMatch { class: None, title: Some("PSP-Journal".into()) };
        assert_eq!(pick_main_window(&windows, &m).unwrap().title, "PSP-Journal");

        let m = WindowMatch { class: Some("psp-projector.window".into()), title: None };
        let windows = vec![w("Other", "x", true), w("PSP-Projector.Window", "PSP-Projector", true)];
        assert_eq!(pick_main_window(&windows, &m).unwrap().class, "PSP-Projector.Window");
    }

    #[cfg(windows)]
    #[test]
    fn main_window_falls_back_to_any_titled_visible_window() {
        let windows = vec![w("IME", "Default IME", false), w("Foo", "", true), w("Bar", "Renamed", true)];
        let m = WindowMatch { class: None, title: Some("PSP-Journal".into()) };
        assert_eq!(pick_main_window(&windows, &m).unwrap().title, "Renamed");
        assert!(pick_main_window(&[w("IME", "Default IME", false)], &m).is_none());
    }

    #[test]
    fn finds_its_own_process() {
        let me = std::env::current_exe().unwrap();
        let nowhere = std::env::temp_dir().join("raven-no-such-program");
        let found = running(&[("me".into(), me), ("nope".into(), nowhere)]);
        assert_eq!(found.get("me"), Some(&vec![std::process::id()]));
        assert!(!found.contains_key("nope"));
    }

    #[test]
    fn what_counts_as_running_a_program() {
        let journal = "/home/me/.local/share/Raven Suite/apps/read/PSP-Journal-linux-x86_64";
        assert!(runs_target(Some(journal), None, journal));
        // Replaced by an update while it ran: still that app.
        assert!(runs_target(Some(&format!("{journal} (deleted)")), None, journal));
        assert!(!runs_target(Some("/usr/bin/python3"), None, journal));

        // An AppImage: its runtime runs the file; the app runs inside the mount and names it.
        let manager = "/home/me/.local/share/Raven Suite/apps/manage/PSP-Manager-linux-x86_64.AppImage";
        assert!(runs_target(Some(manager), None, manager));
        assert!(runs_target(Some("/tmp/.mount_PSP-MaXy12/usr/bin/psp-manager"), Some(manager), manager));
        assert!(!runs_target(Some("/tmp/.mount_PSP-MaXy12/usr/bin/psp-manager"), Some("/other.AppImage"), manager));

        // A Mac app: anything run from inside its folder.
        let app = "/Users/me/Library/Application Support/Raven Suite/apps/read/PSP-Journal.app";
        assert!(runs_target(Some(&format!("{app}/Contents/MacOS/PSP-Journal")), None, app));
        assert!(!runs_target(Some(&format!("{app}x/Contents/MacOS/PSP-Journal")), None, app));
        // A plain program is not a folder: a path below it is not it.
        assert!(!runs_target(Some(&format!("{journal}/x")), None, journal));
    }

    #[test]
    fn finds_an_x11_window_by_process() {
        let listing = "0x02a00003  0 4242   host PSP-Journal\n0x03200007 -1 999    host Desktop\n";
        assert_eq!(wmctrl_window(listing, &[4242]).as_deref(), Some("0x02a00003"));
        assert_eq!(wmctrl_window(listing, &[1, 4243]), None);
        assert_eq!(wmctrl_window("garbage\n", &[4242]), None);
    }
}
