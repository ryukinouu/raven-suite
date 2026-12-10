//! The Win32 calls the hub needs: known folders, the list of processes, and top-level windows.
//! Everything unsafe lives here, behind plain Rust functions.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows_sys::core::{BOOL, GUID, PWSTR};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
    TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Registry::{
    RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_LocalAppData,
    FOLDERID_Pictures, FOLDERID_Profile, FOLDERID_Programs, FOLDERID_RoamingAppData,
    SHGetKnownFolderPath,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, PostMessageW, SetForegroundWindow, ShowWindow, GW_OWNER, SW_RESTORE, SW_SHOW,
    WM_CLOSE,
};

fn from_wide(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// See `paths::known_folder` for the tokens.
pub fn known_folder(token: &str) -> Option<PathBuf> {
    let id: &GUID = match token {
        "Documents" => &FOLDERID_Documents,
        "Pictures" => &FOLDERID_Pictures,
        "Downloads" => &FOLDERID_Downloads,
        "Desktop" => &FOLDERID_Desktop,
        "AppData" => &FOLDERID_RoamingAppData,
        "LocalAppData" => &FOLDERID_LocalAppData,
        "UserProfile" => &FOLDERID_Profile,
        "Programs" => &FOLDERID_Programs,
        _ => return None,
    };
    // SAFETY: SHGetKnownFolderPath writes a CoTaskMemAlloc'd, NUL-terminated string (or null)
    // into `raw`; it is read up to the NUL and freed exactly once.
    unsafe {
        let mut raw: PWSTR = std::ptr::null_mut();
        let hr = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut raw);
        let result = if hr >= 0 && !raw.is_null() {
            let mut len = 0;
            while *raw.add(len) != 0 {
                len += 1;
            }
            Some(PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(raw, len))))
        } else {
            None
        };
        if !raw.is_null() {
            CoTaskMemFree(raw as *const _);
        }
        result
    }
}

/// The GUID Windows gave this installation (`HKLM\SOFTWARE\Microsoft\Cryptography`, value
/// `MachineGuid`), as it is written there. Read from the registry's 64-bit view, which is where
/// it is, so that 32-bit and 64-bit programs find the same one.
pub fn machine_guid() -> Option<String> {
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let mut buf = [0u16; 128];
    let mut size = std::mem::size_of_val(&buf) as u32;
    // SAFETY: the strings are NUL-terminated UTF-16; `buf` is writable for `size` bytes, and
    // RegGetValueW NUL-terminates the REG_SZ data it puts there.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(r"SOFTWARE\Microsoft\Cryptography").as_ptr(),
            wide("MachineGuid").as_ptr(),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    let guid = from_wide(&buf);
    (status == 0 && !guid.is_empty()).then_some(guid)
}

/// Windows' name and version as Settings, About gives them, e.g. "Windows 11 Home 24H2 (build
/// 26100.2605)", from `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion`. Windows 11 still
/// calls itself Windows 10 there (`ProductName`); its build number, 22000 or later, tells them
/// apart.
pub fn windows_version() -> Option<String> {
    const KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let name = machine_string(KEY, "ProductName")?;
    let build = machine_string(KEY, "CurrentBuild").unwrap_or_default();
    let name = match build.parse::<u32>() {
        Ok(number) if number >= 22000 => name.replacen("Windows 10", "Windows 11", 1),
        _ => name,
    };
    let release = machine_string(KEY, "DisplayVersion").or_else(|| machine_string(KEY, "ReleaseId"));
    let mut text = name;
    if let Some(release) = release {
        text.push(' ');
        text.push_str(&release);
    }
    if !build.is_empty() {
        match machine_dword(KEY, "UBR") {
            Some(update) => text.push_str(&format!(" (build {build}.{update})")),
            None => text.push_str(&format!(" (build {build})")),
        }
    }
    Some(text)
}

/// A REG_SZ value under HKEY_LOCAL_MACHINE, from the registry's 64-bit view.
fn machine_string(key: &str, value: &str) -> Option<String> {
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let mut buf = [0u16; 256];
    let mut size = std::mem::size_of_val(&buf) as u32;
    // SAFETY: the strings are NUL-terminated UTF-16; `buf` is writable for `size` bytes, and
    // RegGetValueW NUL-terminates the REG_SZ data it puts there.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(key).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    let text = from_wide(&buf);
    (status == 0 && !text.is_empty()).then_some(text)
}

/// A REG_DWORD value under HKEY_LOCAL_MACHINE, from the registry's 64-bit view.
fn machine_dword(key: &str, value: &str) -> Option<u32> {
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let mut data = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: the strings are NUL-terminated UTF-16; `data` is writable for its 4 bytes.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(key).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_DWORD | RRF_SUBKEY_WOW6464KEY,
            std::ptr::null_mut(),
            (&mut data as *mut u32).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(data)
}

/// Every process: its ID and executable file name (no folder).
pub fn processes() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    // SAFETY: standard ToolHelp walk; the entry is sized before use and the handle is closed.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut entry);
        while more != 0 {
            out.push((entry.th32ProcessID, from_wide(&entry.szExeFile)));
            more = Process32NextW(snap, &mut entry);
        }
        CloseHandle(snap);
    }
    out
}

/// The full path of a process's executable, if this user may ask (true for their own processes).
pub fn image_path(pid: u32) -> Option<PathBuf> {
    // SAFETY: the buffer and its length are passed together; the handle is closed.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 32_768];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        (ok != 0).then(|| PathBuf::from(OsString::from_wide(&buf[..len as usize])))
    }
}

/// A top-level, unowned window (the kind that has a taskbar button).
#[derive(Debug, Clone)]
pub struct TopWindow {
    /// The HWND, as an integer so that it can cross threads.
    pub hwnd: isize,
    pub pid: u32,
    pub class: String,
    pub title: String,
    pub visible: bool,
}

/// The top-level windows that belong to the given processes, in Z order (front first).
pub fn top_windows(pids: &[u32]) -> Vec<TopWindow> {
    struct Walk<'a> {
        pids: &'a [u32],
        found: Vec<TopWindow>,
    }

    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: lparam is the &mut Walk passed to EnumWindows below, alive for the whole call.
        let walk = &mut *(lparam as *mut Walk);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if walk.pids.contains(&pid) && GetWindow(hwnd, GW_OWNER).is_null() {
            let mut class = [0u16; 256];
            let class_len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
            let mut title = [0u16; 512];
            let title_len = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
            walk.found.push(TopWindow {
                hwnd: hwnd as isize,
                pid,
                class: String::from_utf16_lossy(&class[..class_len.max(0) as usize]),
                title: String::from_utf16_lossy(&title[..title_len.max(0) as usize]),
                visible: IsWindowVisible(hwnd) != 0,
            });
        }
        1 // keep going
    }

    let mut walk = Walk { pids, found: Vec::new() };
    // SAFETY: `walk` outlives the synchronous EnumWindows call that uses it.
    unsafe {
        EnumWindows(Some(each), &mut walk as *mut Walk as LPARAM);
    }
    walk.found
}

/// Restores a window if it is minimised and brings it to the front. Windows only lets the
/// foreground process do this, which the hub is while the user is clicking in it.
pub fn bring_to_front(hwnd: isize) -> bool {
    let hwnd = hwnd as HWND;
    // SAFETY: plain calls on a window handle; a stale handle makes them fail, nothing worse.
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        } else if IsWindowVisible(hwnd) == 0 {
            ShowWindow(hwnd, SW_SHOW);
        }
        SetForegroundWindow(hwnd) != 0
    }
}

/// Asks a window to close, as its close button would: the app saves its settings and exits.
pub fn request_close(hwnd: isize) -> bool {
    // SAFETY: as above.
    unsafe { PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0) != 0 }
}

/// `0xRRGGBB` as a COLORREF, which is `0x00BBGGRR`.
fn colorref(rgb: u32) -> u32 {
    ((rgb & 0xff) << 16) | (rgb & 0xff00) | ((rgb >> 16) & 0xff)
}

/// Colours a window's title bar, its title text and its border (each `0xRRGGBB`). Windows 11
/// does this; older versions refuse the call and keep their own colours.
pub fn tint_frame(hwnd: isize, caption: u32, text: u32, border: u32) {
    for (attribute, rgb) in
        [(DWMWA_CAPTION_COLOR, caption), (DWMWA_TEXT_COLOR, text), (DWMWA_BORDER_COLOR, border)]
    {
        let value = colorref(rgb);
        // SAFETY: the attribute is a COLORREF, read from `value` (4 bytes) during the call.
        // A window that is gone, or a Windows that does not know the attribute, is an error
        // code, which is ignored.
        unsafe {
            DwmSetWindowAttribute(hwnd as HWND, attribute as u32, (&raw const value).cast(), 4);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn colours_become_colorrefs() {
        assert_eq!(super::colorref(0x07080c), 0x000c0807);
        assert_eq!(super::colorref(0xff0000), 0x000000ff);
    }
}
