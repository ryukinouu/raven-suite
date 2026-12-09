//! The window's title bar and border, coloured like the interface inside them (Windows 11; macOS
//! and Linux draw their own).

use tauri::AppHandle;
#[cfg(windows)]
use tauri::Manager;

// The theme's `--ink-0`, `--text-2` and `--ink-4` (src/theme.css), as `0xRRGGBB`.
// (Used on Windows only; the tests check them, and the window's background, everywhere.)
#[cfg_attr(not(windows), allow(dead_code))]
const CAPTION: u32 = 0x07080c;
#[cfg_attr(not(windows), allow(dead_code))]
const TEXT: u32 = 0xadb3c4;
#[cfg_attr(not(windows), allow(dead_code))]
const BORDER: u32 = 0x1e2330;

/// Colours the main window's frame. Call once the window exists.
#[cfg(windows)]
pub fn apply(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if let Ok(hwnd) = window.hwnd() {
            crate::win::tint_frame(hwnd.0 as isize, CAPTION, TEXT, BORDER);
        }
    }
}

#[cfg(not(windows))]
pub fn apply(_app: &AppHandle) {}

#[cfg(test)]
mod tests {
    use super::*;

    /// A colour of the theme, `--name: #rrggbb;`, as a number.
    fn theme(name: &str) -> u32 {
        let css = include_str!("../../src/theme.css");
        let start = css.find(&format!("{name}: #")).unwrap_or_else(|| panic!("{name} is not in theme.css"));
        let hex = &css[start + name.len() + 3..][..6];
        u32::from_str_radix(hex, 16).unwrap()
    }

    #[test]
    fn the_frame_has_the_themes_colours() {
        assert_eq!(theme("--ink-0"), CAPTION);
        assert_eq!(theme("--text-2"), TEXT);
        assert_eq!(theme("--ink-4"), BORDER);
    }

    /// What shows before the page has loaded is the same colour as the page.
    #[test]
    fn the_empty_window_has_the_themes_colour() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let window = &conf["app"]["windows"][0];
        assert_eq!(window["backgroundColor"], format!("#{CAPTION:06x}"));
        assert_eq!(window["theme"], "Dark");
    }
}
