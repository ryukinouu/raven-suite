//! The window's frame in the colours of the theme inside it: the title bar and border (Windows
//! 11), whether the system draws its own parts light or dark (macOS and Linux draw the title
//! bar themselves), and what shows before the page has loaded.

use tauri::{AppHandle, Manager};

/// What a theme gives the frame: its `--ink-0`, `--text-2` and `--ink-4` (src/theme.css and
/// src/themes.css; the tests keep these in step) as `0xRRGGBB`, and whether it is ink on paper.
struct Frame {
    theme: &'static str,
    caption: u32,
    text: u32,
    border: u32,
    light: bool,
}

/// In the order of settings.rs's `THEMES`: Raven Suite's own look comes first.
const FRAMES: [Frame; 9] = [
    Frame { theme: "dark", caption: 0x07080c, text: 0xadb3c4, border: 0x1e2330, light: false },
    Frame { theme: "light", caption: 0xeae6dc, text: 0x404450, border: 0xdfdbd1, light: true },
    Frame { theme: "pink", caption: 0xffdbe7, text: 0x633b52, border: 0xf7cfde, light: true },
    Frame { theme: "sepia", caption: 0xebdbbc, text: 0x55412f, border: 0xdfcdaa, light: true },
    Frame { theme: "forest", caption: 0xd0e0c4, text: 0x314939, border: 0xc8d9be, light: true },
    Frame { theme: "dusk", caption: 0x1a1626, text: 0xb8accd, border: 0x342c4a, light: false },
    Frame { theme: "night", caption: 0x000000, text: 0xa29179, border: 0x1a1610, light: false },
    Frame { theme: "contrast", caption: 0x000000, text: 0xe0e0e0, border: 0x2a2a2a, light: false },
    Frame { theme: "mono", caption: 0x080808, text: 0xadadad, border: 0x2b2b2b, light: false },
];

fn frame(theme: &str) -> &'static Frame {
    FRAMES.iter().find(|f| f.theme == theme).unwrap_or(&FRAMES[0])
}

/// The theme the window wears: the one chosen in Settings when it is one of everyone's or Pro
/// is on, Raven Suite's own otherwise (src/lib/appearance.ts decides the same for the page).
pub fn worn(chosen: &str, pro_active: bool) -> &str {
    if pro_active || crate::settings::FREE_THEMES.contains(&chosen) { chosen } else { FRAMES[0].theme }
}

/// Colours the main window's frame for a theme; one this hub does not know gets Raven Suite's
/// own. Call once the window exists, and again when the theme changes.
pub fn apply(app: &AppHandle, theme: &str) {
    let Some(window) = app.get_webview_window("main") else { return };
    let frame = frame(theme);
    // Light or dark: the system's own parts of the window, such as the title bar's buttons.
    let _ = window.set_theme(Some(if frame.light { tauri::Theme::Light } else { tauri::Theme::Dark }));
    let [_, r, g, b] = frame.caption.to_be_bytes();
    let _ = window.set_background_color(Some(tauri::window::Color(r, g, b, 255)));
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        crate::win::tint_frame(hwnd.0 as isize, frame.caption, frame.text, frame.border);
    }
    #[cfg(not(windows))]
    let _ = (frame.text, frame.border);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A colour, `--name: #rrggbb;` or `--name: #rgb;`, in a piece of a stylesheet.
    fn colour(css: &str, name: &str) -> u32 {
        let start = css.find(&format!("{name}: #")).unwrap_or_else(|| panic!("{name} is not there"));
        let hex: String = css[start + name.len() + 3..].chars().take_while(char::is_ascii_hexdigit).collect();
        let hex = match hex.len() {
            3 => hex.chars().flat_map(|c| [c, c]).collect(),
            6 => hex,
            _ => panic!("{name} is #{hex}"),
        };
        u32::from_str_radix(&hex, 16).unwrap()
    }

    /// A theme's own block in themes.css.
    fn block<'a>(css: &'a str, theme: &str) -> &'a str {
        let open = format!("[data-theme='{theme}'] {{");
        let start = css.find(&open).unwrap_or_else(|| panic!("themes.css has no {theme}"));
        let rest = &css[start..];
        &rest[..rest.find('}').unwrap()]
    }

    #[test]
    fn every_theme_has_its_frame() {
        let themes: Vec<&str> = FRAMES.iter().map(|f| f.theme).collect();
        assert_eq!(themes, crate::settings::THEMES);
    }

    #[test]
    fn the_frames_have_the_themes_colours() {
        let css = include_str!("../../src/themes.css");
        for frame in &FRAMES {
            let theme = block(css, frame.theme);
            assert_eq!(colour(theme, "--ink-0"), frame.caption, "{}", frame.theme);
            assert_eq!(colour(theme, "--text-2"), frame.text, "{}", frame.theme);
            assert_eq!(colour(theme, "--ink-4"), frame.border, "{}", frame.theme);
            assert_eq!(theme.contains("color-scheme: light"), frame.light, "{}", frame.theme);
        }
        // Raven Suite's own look is also what the window has before any theme is named.
        let own = include_str!("../../src/theme.css");
        assert_eq!(colour(own, "--ink-0"), FRAMES[0].caption);
        assert_eq!(colour(own, "--text-2"), FRAMES[0].text);
        assert_eq!(colour(own, "--ink-4"), FRAMES[0].border);
    }

    #[test]
    fn an_unknown_theme_gets_raven_suites_own_frame() {
        assert_eq!(frame("neon").theme, "dark");
        assert_eq!(frame("pink").caption, 0xffdbe7);
    }

    #[test]
    fn everyones_themes_are_always_worn_and_the_others_while_pro_is_on() {
        assert_eq!(worn("pink", true), "pink");
        assert_eq!(worn("pink", false), "dark");
        for theme in crate::settings::FREE_THEMES {
            assert_eq!(worn(theme, false), theme);
            assert!(crate::settings::THEMES.contains(&theme));
        }
        assert_eq!(crate::settings::FREE_THEMES[0], FRAMES[0].theme);
    }

    /// What shows before the page has loaded is Raven Suite's own colour; a supporter's theme
    /// replaces it as the hub starts.
    #[test]
    fn the_empty_window_has_the_themes_colour() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let window = &conf["app"]["windows"][0];
        assert_eq!(window["backgroundColor"], format!("#{:06x}", FRAMES[0].caption));
        assert_eq!(window["theme"], "Dark");
    }
}
