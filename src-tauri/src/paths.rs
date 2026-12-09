//! Folders: the hub's own, and the Windows known folders that catalog paths refer to.

use std::path::{Path, PathBuf};

/// Set this to keep everything the hub writes in one folder instead of %LOCALAPPDATA% and
/// %APPDATA%. The tests use it so that they never touch a real installation.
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
/// keeps its Start-menu shortcuts and its start-with-Windows entry out of the real ones.
pub fn is_overridden() -> bool {
    std::env::var_os(HOME_OVERRIDE_VAR).is_some()
}

/// `Start Menu\Programs\Raven Suite`: the folder for the apps' shortcuts.
pub fn start_menu_dir() -> PathBuf {
    match std::env::var_os(HOME_OVERRIDE_VAR) {
        Some(home) => PathBuf::from(home).join("start-menu").join(DIR_NAME),
        None => known_folder("Programs").unwrap_or_else(std::env::temp_dir).join(DIR_NAME),
    }
}

/// The folder a catalog token names: `Documents`, `Pictures`, `Downloads`, `Desktop`,
/// `AppData` (roaming), `LocalAppData` or `UserProfile`. Asked from Windows, so a folder the
/// user moved (to OneDrive, say) is found where it really is.
pub fn known_folder(token: &str) -> Option<PathBuf> {
    crate::win::known_folder(token)
}

/// Expands the `{Token}` folder names in a catalog path, e.g. `{Pictures}\PSP-Projector`.
pub fn expand(template: &str) -> Result<PathBuf, String> {
    expand_with(template, known_folder)
}

pub fn expand_with(
    template: &str,
    resolve: impl Fn(&str) -> Option<PathBuf>,
) -> Result<PathBuf, String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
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
    out.push_str(rest);
    Ok(PathBuf::from(out))
}

/// A key under which two spellings of the same file compare equal, the way Windows compares
/// them: full path, no `\\?\` prefix, case ignored.
pub fn same_file_key(path: &Path) -> String {
    let full = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let text = full.to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    text.to_lowercase()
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

    #[test]
    fn real_known_folders_resolve() {
        for token in ["Documents", "Pictures", "AppData", "LocalAppData", "UserProfile"] {
            let path = known_folder(token).unwrap_or_else(|| panic!("{token} did not resolve"));
            assert!(path.is_absolute(), "{token}: {}", path.display());
        }
        assert!(known_folder("NoSuchFolder").is_none());
    }

    #[test]
    fn same_file_key_ignores_case_and_prefix() {
        let exe = std::env::current_exe().unwrap();
        let upper = PathBuf::from(exe.to_string_lossy().to_uppercase());
        assert_eq!(same_file_key(&exe), same_file_key(&upper));
        assert!(!same_file_key(&exe).starts_with(r"\\?\"));
    }
}
