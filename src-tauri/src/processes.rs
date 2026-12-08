//! Starting apps, telling which are running, and finding their windows.
//!
//! An app counts as running when a process runs its program file, whoever started it. That
//! matters for PSP-Journal: as a PyInstaller one-file program it runs as two processes (a
//! bootloader and the real app, both from the same file), and the window belongs to the second.

use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::catalog::WindowMatch;
use crate::paths;
use crate::win::{self, TopWindow};

/// For each `(app id, program path)`, the processes running that program (sorted IDs).
/// Apps that are not running are absent.
pub fn running(targets: &[(String, PathBuf)]) -> HashMap<String, Vec<u32>> {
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
    let mut out: HashMap<String, Vec<u32>> = HashMap::new();
    if by_name.is_empty() {
        return out;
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
    for pids in out.values_mut() {
        pids.sort_unstable();
    }
    out
}

fn matches(w: &TopWindow, m: &WindowMatch) -> bool {
    m.class.as_ref().is_none_or(|c| w.class.eq_ignore_ascii_case(c))
        && m.title.as_ref().is_none_or(|t| w.title == *t)
}

/// Picks the app's main window from its processes' top-level windows: a visible one the
/// catalog describes, else any visible one with a title.
pub fn pick_main_window(windows: &[TopWindow], m: &WindowMatch) -> Option<TopWindow> {
    let described = m.class.is_some() || m.title.is_some();
    windows
        .iter()
        .find(|w| w.visible && described && matches(w, m))
        .or_else(|| windows.iter().find(|w| w.visible && !w.title.is_empty()))
        .cloned()
}

pub fn main_window(pids: &[u32], m: &WindowMatch) -> Option<TopWindow> {
    pick_main_window(&win::top_windows(pids), m)
}

/// Brings the app's window to the front. False if it has no window (yet).
pub fn focus(pids: &[u32], m: &WindowMatch) -> bool {
    main_window(pids, m).is_some_and(|w| win::bring_to_front(w.hwnd))
}

/// Asks the app's window to close. False if it has no window.
pub fn close(pids: &[u32], m: &WindowMatch) -> bool {
    main_window(pids, m).is_some_and(|w| win::request_close(w.hwnd))
}

/// Starts a program on its own: not tied to the hub's console or lifetime, so closing the hub
/// leaves it running. Returns the process ID.
pub fn launch(exe: &Path, args: &[String]) -> std::io::Result<u32> {
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    let mut command = Command::new(exe);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    if let Some(dir) = exe.parent() {
        command.current_dir(dir);
    }
    Ok(command.spawn()?.id())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(class: &str, title: &str, visible: bool) -> TopWindow {
        TopWindow { hwnd: 1, pid: 1, class: class.into(), title: title.into(), visible }
    }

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
        let found = running(&[("me".into(), me), ("nope".into(), PathBuf::from(r"C:\no\such.exe"))]);
        assert_eq!(found.get("me"), Some(&vec![std::process::id()]));
        assert!(!found.contains_key("nope"));
    }
}
