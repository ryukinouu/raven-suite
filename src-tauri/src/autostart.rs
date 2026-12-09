//! Starting with the user's session, in the notification area (`--hidden`):
//!
//! - Windows: the value "Raven Suite" under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
//! - macOS: a LaunchAgent, `~/Library/LaunchAgents/io.github.ryukinouu.ravensuite.plist`, which
//!   starts the hub at the next login.
//! - Linux: `~/.config/autostart/raven-suite.desktop`, the XDG autostart entry desktops follow.
//!
//! Under `RAVEN_SUITE_HOME` a harmless key or folder of its own is used instead, so tests never
//! touch the real ones.

use std::path::Path;

#[cfg(windows)]
pub use registry::{current, set};
#[cfg(not(windows))]
pub use files::{current, set};

/// The hub's start-at-login entry on macOS: its LaunchAgent's label and file name.
pub const AGENT_LABEL: &str = "io.github.ryukinouu.ravensuite";
/// The hub's start-at-login entry on Linux.
pub const AUTOSTART_FILE: &str = "raven-suite.desktop";

/// A LaunchAgent that starts `exe --hidden` when the user logs in.
pub fn launch_agent(exe: &Path) -> String {
    let xml = |text: &str| text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{AGENT_LABEL}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{}</string>
		<string>--hidden</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>LimitLoadToSessionType</key>
	<string>Aqua</string>
	<key>ProcessType</key>
	<string>Interactive</string>
</dict>
</plist>
"#,
        xml(&exe.to_string_lossy())
    )
}

/// An XDG autostart entry that starts `exe --hidden` when the user logs in.
pub fn autostart_entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Raven Suite\n\
         Comment=Raven Suite in the notification area\n\
         Exec={} --hidden\n\
         Terminal=false\n\
         NoDisplay=true\n\
         X-GNOME-Autostart-enabled=true\n",
        crate::desktop_entry::exec_arg(&exe.to_string_lossy())
    )
}

/// Why the hub cannot be started from `exe` at the next login, if it cannot: on macOS, an app
/// run from its disk image, or from where it was downloaded (which macOS runs from a hidden
/// copy, "App Translocation"), is somewhere else next time.
pub fn unfit_place(exe: &Path) -> Option<String> {
    let text = exe.to_string_lossy();
    (text.contains("/AppTranslocation/") || text.starts_with("/Volumes/")).then(|| {
        "Move Raven Suite to the Applications folder, open it from there, and turn this on again.".to_string()
    })
}

#[cfg(not(windows))]
mod files {
    use std::path::PathBuf;

    use super::*;
    use crate::paths;

    fn entry_file() -> PathBuf {
        let name = if cfg!(target_os = "macos") { format!("{AGENT_LABEL}.plist") } else { AUTOSTART_FILE.to_string() };
        paths::autostart_dir().join(name)
    }

    /// Adds or removes the entry for this copy of the hub. Called at every start too, so that
    /// the entry follows the hub if it moves.
    pub fn set(enabled: bool) -> Result<(), String> {
        let file = entry_file();
        if !enabled {
            return match std::fs::remove_file(&file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    Err(format!("Raven Suite could not remove its start-up entry: {e}"))
                }
                _ => Ok(()),
            };
        }
        let exe = crate::platform::hub_program().ok_or("Raven Suite could not tell where it is.")?;
        if cfg!(target_os = "macos") {
            if let Some(reason) = unfit_place(&exe) {
                return Err(reason);
            }
        }
        let text = if cfg!(target_os = "macos") { launch_agent(&exe) } else { autostart_entry(&exe) };
        if std::fs::read_to_string(&file).ok().as_deref() == Some(text.as_str()) {
            return Ok(());
        }
        crate::fsutil::write_atomic(&file, text.as_bytes())
            .map_err(|e| format!("Raven Suite could not change its start-up entry: {e}"))
    }

    /// The entry that starts the hub at login, if there is one.
    pub fn current() -> Option<String> {
        std::fs::read_to_string(entry_file()).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_launch_agent_starts_the_hub_hidden() {
        let plist = launch_agent(Path::new("/Applications/Raven Suite.app/Contents/MacOS/raven-suite"));
        assert!(plist.contains("<string>io.github.ryukinouu.ravensuite</string>"));
        assert!(plist.contains(
            "<string>/Applications/Raven Suite.app/Contents/MacOS/raven-suite</string>\n\t\t<string>--hidden</string>"
        ));
        assert!(plist.contains("<key>RunAtLoad</key>\n\t<true/>"));
        assert!(launch_agent(Path::new("/A&B/<x>")).contains("<string>/A&amp;B/&lt;x&gt;</string>"));
    }

    #[test]
    fn an_autostart_entry_starts_the_hub_hidden() {
        let entry = autostart_entry(Path::new("/home/me/Apps/RavenSuite-linux-x86_64.AppImage"));
        assert!(entry.starts_with("[Desktop Entry]\nType=Application\n"));
        assert!(entry.contains("\nExec=/home/me/Apps/RavenSuite-linux-x86_64.AppImage --hidden\n"));
        let spaced = autostart_entry(Path::new("/home/me/My Apps/Raven Suite.AppImage"));
        assert!(spaced.contains(r#"Exec="/home/me/My Apps/Raven Suite.AppImage" --hidden"#), "{spaced}");
    }

    #[test]
    fn a_mac_app_must_be_in_its_place_to_start_at_login() {
        assert!(unfit_place(Path::new("/Applications/Raven Suite.app/Contents/MacOS/raven-suite")).is_none());
        assert!(unfit_place(Path::new("/Users/me/Applications/Raven Suite.app/Contents/MacOS/raven-suite")).is_none());
        assert!(unfit_place(Path::new(
            "/private/var/folders/x/T/AppTranslocation/1234/d/Raven Suite.app/Contents/MacOS/raven-suite"
        ))
        .is_some());
        assert!(unfit_place(Path::new("/Volumes/Raven Suite/Raven Suite.app/Contents/MacOS/raven-suite")).is_some());
    }
}

/// Windows: the value "Raven Suite" under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
#[cfg(windows)]
mod registry {
    use std::path::Path;

    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
    };

    use crate::paths;

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const TEST_RUN_KEY: &str = r"Software\Raven Suite (test)\Run";
    const VALUE: &str = "Raven Suite";

    fn run_key() -> &'static str {
        if paths::is_overridden() {
            TEST_RUN_KEY
        } else {
            RUN_KEY
        }
    }

    /// What Windows runs at sign-in.
    pub fn command_line(exe: &Path) -> String {
        format!("\"{}\" --hidden", exe.display())
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn os_error(code: u32) -> String {
        std::io::Error::from_raw_os_error(code as i32).to_string()
    }

    fn write(key: &str, value: &str, data: &str) -> Result<(), String> {
        let data = wide(data);
        // SAFETY: all strings are NUL-terminated UTF-16; the size covers the terminator.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                wide(key).as_ptr(),
                wide(value).as_ptr(),
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        };
        if status == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(os_error(status))
        }
    }

    fn read(key: &str, value: &str) -> Option<String> {
        let mut buf = vec![0u16; 2048];
        let mut size = (buf.len() * 2) as u32;
        // SAFETY: buf is writable for `size` bytes; RegGetValueW NUL-terminates REG_SZ data.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                wide(key).as_ptr(),
                wide(value).as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }

    fn delete(key: &str, value: &str) -> Result<(), String> {
        // SAFETY: NUL-terminated UTF-16 strings.
        let status =
            unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(value).as_ptr()) };
        match status {
            ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
            other => Err(os_error(other)),
        }
    }

    fn set_in(key: &str, enabled: bool, exe: &Path) -> Result<(), String> {
        if enabled {
            write(key, VALUE, &command_line(exe))
        } else {
            delete(key, VALUE)
        }
    }

    /// Adds or removes the entry for this copy of the hub. Called at every start too, so that the
    /// entry follows the hub if it moves.
    pub fn set(enabled: bool) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        set_in(run_key(), enabled, &exe)
            .map_err(|e| format!("Windows did not let Raven Suite change its start-up entry: {e}"))
    }

    /// The command Windows runs at sign-in, if there is an entry.
    pub fn current() -> Option<String> {
        read(run_key(), VALUE)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn adds_reads_and_removes_the_entry() {
            let key = format!(r"Software\Raven Suite (test)\Run-{}", std::process::id());
            let exe = Path::new(r"C:\Program Files\Raven Suite\raven-suite.exe");
            set_in(&key, true, exe).unwrap();
            assert_eq!(
                read(&key, VALUE).as_deref(),
                Some(r#""C:\Program Files\Raven Suite\raven-suite.exe" --hidden"#)
            );
            set_in(&key, false, exe).unwrap();
            assert_eq!(read(&key, VALUE), None);
            // Removing what is not there is fine.
            set_in(&key, false, exe).unwrap();
            // Leave nothing behind: the per-test key, then its parent if it is empty.
            let _ = std::process::Command::new("reg")
                .args(["delete", &format!(r"HKCU\{key}"), "/f"])
                .output();
            let _ = std::process::Command::new("reg")
                .args(["delete", r"HKCU\Software\Raven Suite (test)", "/f"])
                .output();
        }
    }
}
