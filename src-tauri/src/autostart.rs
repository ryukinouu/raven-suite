//! Start with Windows: the value "Raven Suite" under
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, starting the hub in the notification area.
//! Under `RAVEN_SUITE_HOME` a harmless key of its own is used instead, so tests never touch it.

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
