//! Folders: the hub's own, and the user's folders that catalog paths refer to.
//!
//! | | Windows | macOS | Linux |
//! |---|---|---|---|
//! | Apps and caches (`local_dir`) | `%LOCALAPPDATA%\Raven Suite` | `~/Library/Application Support/Raven Suite` | `$XDG_DATA_HOME/Raven Suite` (`~/.local/share`) |
//! | Settings and Pro (`roaming_dir`) | `%APPDATA%\Raven Suite` | `~/Library/Application Support/Raven Suite` | `$XDG_CONFIG_HOME/Raven Suite` (`~/.config`) |
//!
//! Pro's entitlement is in `roaming_dir`, which docs/entitlement.md promises the apps is
//! Rust's `dirs::config_dir()` with `Raven Suite` added; a test holds the two together.

use std::path::{Path, PathBuf};

use crate::platform::Os;

/// Set this to keep everything the hub writes in one folder instead of the user's real ones.
/// The tests use it so that they never touch a real installation.
pub const HOME_OVERRIDE_VAR: &str = "RAVEN_SUITE_HOME";
const DIR_NAME: &str = "Raven Suite";

/// Data that belongs to this PC: installed apps and caches.
pub fn local_dir() -> PathBuf {
    match std::env::var_os(HOME_OVERRIDE_VAR) {
        Some(home) => PathBuf::from(home).join("local"),
        None => known_folder("LocalAppData").unwrap_or_else(std::env::temp_dir).join(DIR_NAME),
    }
}

/// Data that follows the user: settings, and Pro's entitlement and licence key (pro.rs).
pub fn roaming_dir() -> PathBuf {
    match std::env::var_os(HOME_OVERRIDE_VAR) {
        Some(home) => PathBuf::from(home).join("roaming"),
        None => known_folder("AppData").unwrap_or_else(std::env::temp_dir).join(DIR_NAME),
    }
}

pub fn cache_dir() -> PathBuf {
    local_dir().join("cache")
}

/// True when `RAVEN_SUITE_HOME` redirects the hub's data (tests and trials). The hub then also
/// keeps its Start-menu shortcuts and its start-up entry out of the real ones.
pub fn is_overridden() -> bool {
    std::env::var_os(HOME_OVERRIDE_VAR).is_some()
}

/// The folder for the apps' shortcuts: `Start Menu\Programs\Raven Suite` on Windows, the
/// desktop's application entries (`~/.local/share/applications`) on Linux. macOS has none.
pub fn start_menu_dir() -> PathBuf {
    let os = Os::current();
    match std::env::var_os(HOME_OVERRIDE_VAR) {
        Some(home) if os == Os::Linux => PathBuf::from(home).join("start-menu").join("applications"),
        Some(home) => PathBuf::from(home).join("start-menu").join(DIR_NAME),
        None if os == Os::Linux => {
            known_folder("LocalAppData").unwrap_or_else(std::env::temp_dir).join("applications")
        }
        None => known_folder("Programs").unwrap_or_else(std::env::temp_dir).join(DIR_NAME),
    }
}

/// Where start-at-login entries go on macOS (`~/Library/LaunchAgents`) and Linux
/// (`$XDG_CONFIG_HOME/autostart`). Windows keeps its entry in the registry (autostart.rs).
pub fn autostart_dir() -> PathBuf {
    match std::env::var_os(HOME_OVERRIDE_VAR) {
        Some(home) => PathBuf::from(home).join("autostart"),
        None => {
            let home = dirs::home_dir().unwrap_or_else(std::env::temp_dir);
            match Os::current() {
                Os::Macos => home.join("Library").join("LaunchAgents"),
                _ => unix_folder(Os::Linux, "AppData", &home, real_env).unwrap_or(home).join("autostart"),
            }
        }
    }
}

fn real_env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// The folder a catalog token names: `Documents`, `Pictures`, `Downloads`, `Desktop`,
/// `AppData`, `LocalAppData` or `UserProfile`. On Windows they are asked from Windows, so a
/// folder the user moved (to OneDrive, say) is found where it really is; on macOS and Linux see
/// `unix_folder`.
pub fn known_folder(token: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        crate::win::known_folder(token)
    }
    #[cfg(not(windows))]
    {
        let home = dirs::home_dir()?;
        // Linux keeps the user's own folders in ~/.config/user-dirs.dirs, which `dirs` reads.
        let linux_user_dir = match token {
            "Documents" => dirs::document_dir(),
            "Pictures" => dirs::picture_dir(),
            "Downloads" => dirs::download_dir(),
            "Desktop" => dirs::desktop_dir(),
            _ => None,
        };
        match linux_user_dir {
            Some(dir) if Os::current() == Os::Linux => Some(dir),
            _ => unix_folder(Os::current(), token, &home, real_env),
        }
    }
}

/// A catalog token's folder on macOS or Linux, for the home folder `home`:
///
/// | Token | macOS | Linux |
/// |---|---|---|
/// | `AppData` (the user's settings) | `~/Library/Application Support` | `$XDG_CONFIG_HOME`, else `~/.config` |
/// | `LocalAppData` (data of this computer) | `~/Library/Application Support` | `$XDG_DATA_HOME`, else `~/.local/share` |
/// | `Documents`, `Pictures`, `Downloads`, `Desktop` | `~/Documents`, … | the same (Linux: unless `user-dirs.dirs` says otherwise) |
/// | `UserProfile` | `~` | `~` |
///
/// An `XDG_` variable counts only when it is an absolute path, as the XDG specification and
/// Rust's `dirs` crate have it. `None` for an unknown token and for Windows.
pub fn unix_folder(
    os: Os,
    token: &str,
    home: &Path,
    var: impl Fn(&str) -> Option<String>,
) -> Option<PathBuf> {
    let xdg = |name: &str, fallback: &[&str]| {
        var(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && !p.as_os_str().is_empty())
            .unwrap_or_else(|| fallback.iter().fold(home.to_path_buf(), |p, part| p.join(part)))
    };
    let library = || home.join("Library").join("Application Support");
    Some(match (os, token) {
        (Os::Windows, _) => return None,
        (_, "UserProfile") => home.to_path_buf(),
        (_, "Documents" | "Pictures" | "Downloads" | "Desktop") => home.join(token),
        (Os::Macos, "AppData" | "LocalAppData") => library(),
        (Os::Linux, "AppData") => xdg("XDG_CONFIG_HOME", &[".config"]),
        (Os::Linux, "LocalAppData") => xdg("XDG_DATA_HOME", &[".local", "share"]),
        _ => return None,
    })
}

/// Expands the `{Token}` folder names in a catalog path, e.g. `{Pictures}\PSP-Projector`.
pub fn expand(template: &str) -> Result<PathBuf, String> {
    expand_for(Os::current(), template, known_folder)
}

/// `expand` with the folders given by `resolve`. Catalog paths are written with `\`, Windows'
/// separator; on macOS and Linux it becomes `/`.
pub fn expand_for(
    os: Os,
    template: &str,
    resolve: impl Fn(&str) -> Option<PathBuf>,
) -> Result<PathBuf, String> {
    let literal = |text: &str| if os == Os::Windows { text.to_string() } else { text.replace('\\', "/") };
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&literal(&rest[..start]));
        let after = &rest[start + 1..];
        let end = after
            .find('}')
            .ok_or_else(|| format!("unclosed {{ in \"{template}\""))?;
        let token = &after[..end];
        let folder =
            resolve(token).ok_or_else(|| format!("unknown folder {{{token}}} in \"{template}\""))?;
        out.push_str(&folder.to_string_lossy());
        rest = &after[end + 1..];
    }
    out.push_str(&literal(rest));
    Ok(PathBuf::from(out))
}

/// `expand_for` on Windows, as it always was.
pub fn expand_with(
    template: &str,
    resolve: impl Fn(&str) -> Option<PathBuf>,
) -> Result<PathBuf, String> {
    expand_for(Os::Windows, template, resolve)
}

/// A key under which two spellings of the same file compare equal: the full path, without
/// Windows' `\\?\` prefix, and on Windows (whose file names ignore case) in lowercase.
pub fn same_file_key(path: &Path) -> String {
    let full = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let text = full.to_string_lossy();
    if cfg!(windows) {
        let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
        text.to_lowercase()
    } else {
        text.into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake(token: &str) -> Option<PathBuf> {
        match token {
            "Pictures" => Some(PathBuf::from(r"C:\Users\me\OneDrive\Pictures")),
            "AppData" => Some(PathBuf::from(r"C:\Users\me\AppData\Roaming")),
            _ => None,
        }
    }

    #[test]
    fn expands_tokens() {
        assert_eq!(
            expand_with(r"{Pictures}\PSP-Projector", fake).unwrap(),
            PathBuf::from(r"C:\Users\me\OneDrive\Pictures\PSP-Projector")
        );
        assert_eq!(
            expand_with(r"{AppData}\PSP-Journal\settings.json", fake).unwrap(),
            PathBuf::from(r"C:\Users\me\AppData\Roaming\PSP-Journal\settings.json")
        );
        assert_eq!(expand_with(r"C:\plain", fake).unwrap(), PathBuf::from(r"C:\plain"));
    }

    #[test]
    fn rejects_unknown_and_unclosed_tokens() {
        assert!(expand_with(r"{Music}\x", fake).unwrap_err().contains("{Music}"));
        assert!(expand_with(r"{Pictures\x", fake).unwrap_err().contains("unclosed"));
    }

    fn no_env(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn the_folders_of_macos_and_linux() {
        let home = Path::new("/home/me");
        let linux = |token: &str| unix_folder(Os::Linux, token, home, no_env).map(|p| p.to_string_lossy().replace('\\', "/"));
        assert_eq!(linux("AppData").as_deref(), Some("/home/me/.config"));
        assert_eq!(linux("LocalAppData").as_deref(), Some("/home/me/.local/share"));
        assert_eq!(linux("Pictures").as_deref(), Some("/home/me/Pictures"));
        assert_eq!(linux("UserProfile").as_deref(), Some("/home/me"));
        assert_eq!(linux("Programs"), None);

        let mac_home = Path::new("/Users/me");
        let mac = |token: &str| unix_folder(Os::Macos, token, mac_home, no_env).map(|p| p.to_string_lossy().replace('\\', "/"));
        assert_eq!(mac("AppData").as_deref(), Some("/Users/me/Library/Application Support"));
        assert_eq!(mac("LocalAppData").as_deref(), Some("/Users/me/Library/Application Support"));
        assert_eq!(mac("Documents").as_deref(), Some("/Users/me/Documents"));
        assert_eq!(unix_folder(Os::Windows, "AppData", home, no_env), None);
    }

    #[test]
    fn xdg_folders_count_only_when_absolute() {
        let home = Path::new("/home/me");
        let set = |value: &'static str| move |name: &str| (name == "XDG_CONFIG_HOME").then(|| value.to_string());
        let config = |value| unix_folder(Os::Linux, "AppData", home, set(value)).unwrap();
        // An absolute path is used as it is (on Windows, where the tests also run, a path
        // starting with / is not absolute, so this one is checked on macOS and Linux only).
        if cfg!(unix) {
            assert_eq!(config("/data/config"), PathBuf::from("/data/config"));
        }
        assert_eq!(config("relative/config"), home.join(".config"));
        assert_eq!(config(""), home.join(".config"));
        // macOS has no XDG folders.
        let mac = unix_folder(Os::Macos, "AppData", Path::new("/Users/me"), set("/data/config")).unwrap();
        assert!(mac.ends_with("Application Support"));
    }

    #[test]
    fn catalog_paths_use_each_systems_separator() {
        let unix = |token: &str| match token {
            "AppData" => Some(PathBuf::from("/home/me/.config")),
            _ => None,
        };
        let path = expand_for(Os::Linux, r"{AppData}\PSP-Journal\settings.json", unix).unwrap();
        assert_eq!(path.to_string_lossy(), "/home/me/.config/PSP-Journal/settings.json");
        let path = expand_for(Os::Macos, r"{AppData}\PSP-Journal", unix).unwrap();
        assert_eq!(path.to_string_lossy(), "/home/me/.config/PSP-Journal");
        let path = expand_for(Os::Windows, r"{AppData}\PSP-Journal", fake).unwrap();
        assert_eq!(path, PathBuf::from(r"C:\Users\me\AppData\Roaming\PSP-Journal"));
    }

    #[test]
    fn real_known_folders_resolve() {
        for token in ["Documents", "Pictures", "AppData", "LocalAppData", "UserProfile"] {
            let path = known_folder(token).unwrap_or_else(|| panic!("{token} did not resolve"));
            assert!(path.is_absolute(), "{token}: {}", path.display());
        }
        assert!(known_folder("NoSuchFolder").is_none());
    }

    /// docs/entitlement.md tells the apps where the entitlement is: `dirs::config_dir()` with
    /// `Raven Suite` added. The hub must keep it exactly there.
    #[test]
    fn the_entitlement_folder_is_the_documented_one() {
        let roaming = known_folder("AppData").unwrap().join(DIR_NAME);
        assert_eq!(roaming, dirs::config_dir().unwrap().join("Raven Suite"));
    }

    #[test]
    fn same_file_key_ignores_case_and_prefix_on_windows() {
        let exe = std::env::current_exe().unwrap();
        if cfg!(windows) {
            let upper = PathBuf::from(exe.to_string_lossy().to_uppercase());
            assert_eq!(same_file_key(&exe), same_file_key(&upper));
            assert!(!same_file_key(&exe).starts_with(r"\\?\"));
        } else {
            assert_eq!(same_file_key(&exe), exe.canonicalize().unwrap().to_string_lossy());
        }
    }
}
