//! The hub's own settings, in `settings.json` in its settings folder (`%APPDATA%\Raven Suite` on
//! Windows; paths.rs). Fields missing from the file (an older hub wrote it) take their defaults;
//! an unreadable file means all defaults. The names stay as Windows gave them: on macOS and
//! Linux `startWithWindows` is starting at login, and `startMenu` the app-menu entries (Linux).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths;

pub const DEFAULT_SEARCH_SHORTCUT: &str = "Ctrl+Alt+R";

/// The window's themes and fonts, by the names the window's styles know them by
/// (src/lib/appearance.ts has the same lists). The first of each is what everyone starts with.
pub const THEMES: [&str; 9] = ["dark", "light", "pink", "sepia", "forest", "dusk", "night", "contrast", "mono"];
pub const FONTS: [&str; 7] = ["default", "serif", "sans", "classic", "slab", "rounded", "dyslexic"];
/// The themes everyone can wear. The other themes, and the fonts, come with Pro.
pub const FREE_THEMES: [&str; 3] = ["dark", "light", "contrast"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Closing the window leaves the hub running in the notification area.
    pub keep_in_tray: bool,
    /// Start in the notification area when the user signs in (to Windows, or macOS or Linux).
    pub start_with_windows: bool,
    /// The key combination that opens search from anywhere; `None` for none.
    pub search_shortcut: Option<String>,
    /// Shortcuts to the installed apps in the Start menu.
    pub start_menu: bool,
    /// The window's theme and font: one of Pro's extras, worn while Pro is on. The choice stays
    /// here while it is not, so it is back when Pro is.
    pub theme: String,
    pub font: String,
    /// Discord is told what is being played on the PSP (presence.rs).
    pub discord_presence: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            keep_in_tray: true,
            start_with_windows: false,
            search_shortcut: Some(DEFAULT_SEARCH_SHORTCUT.to_string()),
            start_menu: true,
            theme: THEMES[0].to_string(),
            font: FONTS[0].to_string(),
            discord_presence: true,
        }
    }
}

impl Settings {
    /// The same settings with a theme or font this hub does not know (a newer hub's, or a
    /// damaged file's) put back to the first.
    pub fn tidy(mut self) -> Self {
        if !THEMES.contains(&self.theme.as_str()) {
            self.theme = THEMES[0].to_string();
        }
        if !FONTS.contains(&self.font.as_str()) {
            self.font = FONTS[0].to_string();
        }
        self
    }
}

pub fn file() -> PathBuf {
    paths::roaming_dir().join("settings.json")
}

pub fn load_from(path: &Path) -> Settings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
        .unwrap_or_default()
        .tidy()
}

pub fn save_to(path: &Path, settings: &Settings) -> std::io::Result<()> {
    let json = serde_json::to_vec_pretty(settings).map_err(std::io::Error::other)?;
    crate::fsutil::write_atomic(path, &json)
}

pub fn load() -> Settings {
    load_from(&file())
}

pub fn save(settings: &Settings) -> std::io::Result<()> {
    save_to(&file(), settings)
}

/// Checks a key combination the window recorded (e.g. `Ctrl+Alt+Space`): it must parse, and it
/// must hold Ctrl, Alt or Windows, so that typing never triggers it.
pub fn check_shortcut(text: &str) -> Result<(), String> {
    use tauri_plugin_global_shortcut::{Modifiers, Shortcut};
    use crate::platform::Os;
    let os = Os::current();
    let shortcut: Shortcut = text
        .parse()
        .map_err(|_| format!("{text} is not a key combination {} knows.", os.name()))?;
    if !shortcut.mods.intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER) {
        return Err(match os {
            Os::Windows => "Use Ctrl, Alt or the Windows key in the combination.",
            Os::Macos => "Use Control, Option or Command in the combination.",
            Os::Linux => "Use Ctrl, Alt or the Super key in the combination.",
        }
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("raven-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("settings.json")
    }

    #[test]
    fn missing_or_damaged_file_means_defaults() {
        let path = scratch("missing");
        assert_eq!(load_from(&path), Settings::default());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(load_from(&path), Settings::default());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn saves_and_loads() {
        let path = scratch("roundtrip");
        let settings = Settings {
            keep_in_tray: false,
            start_with_windows: true,
            search_shortcut: None,
            start_menu: false,
            theme: "pink".into(),
            font: "dyslexic".into(),
            discord_presence: false,
        };
        save_to(&path, &settings).unwrap();
        assert_eq!(load_from(&path), settings);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"searchShortcut\": null"), "{text}");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn missing_fields_take_defaults_and_unknown_ones_are_ignored() {
        let path = scratch("partial");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{ "keepInTray": false, "fromTheFuture": 1 }"#).unwrap();
        let s = load_from(&path);
        assert!(!s.keep_in_tray);
        assert_eq!(s.search_shortcut.as_deref(), Some(DEFAULT_SEARCH_SHORTCUT));
        assert!(s.start_menu && !s.start_with_windows);
        // What an older hub's file does not have: Raven Suite's own look, and Discord told.
        assert_eq!((s.theme.as_str(), s.font.as_str()), ("dark", "default"));
        assert!(s.discord_presence);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn an_unknown_theme_or_font_becomes_the_first() {
        let path = scratch("look");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{ "theme": "neon", "font": "slab" }"#).unwrap();
        let s = load_from(&path);
        assert_eq!((s.theme.as_str(), s.font.as_str()), ("dark", "slab"));
        std::fs::write(&path, r#"{ "theme": "night", "font": "comic" }"#).unwrap();
        let s = load_from(&path);
        assert_eq!((s.theme.as_str(), s.font.as_str()), ("night", "default"));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn shortcuts_need_a_real_modifier() {
        assert!(check_shortcut(DEFAULT_SEARCH_SHORTCUT).is_ok());
        assert!(check_shortcut("Ctrl+Shift+K").is_ok());
        assert!(check_shortcut("Super+Alt+R").is_ok());
        assert!(check_shortcut("Shift+K").is_err());
        assert!(check_shortcut("K").is_err());
        assert!(check_shortcut("Ctrl+Nonsense").is_err());
    }
}
