//! Shortcuts to the installed apps where the system lists its programs. Each starts the app
//! through the hub (`raven-suite --launch <id>`), so that a second copy is never started and a
//! clash over the PSP's USB connection is asked about first, and each shows the app's own icon.
//!
//! - Windows: `Start Menu\Programs\Raven Suite\<Product>.lnk`. Shortcuts are recognised by their
//!   `--launch` argument: any other file in the folder (such as the hub's own shortcut, made by
//!   its installer) is left alone.
//! - Linux: desktop entries in `~/.local/share/applications` (`raven-suite-app-<id>.desktop`),
//!   which every desktop's app menu lists, and one for the hub itself (`raven-suite.desktop`),
//!   which has no installer to make one. Their icons are the apps' tiles, drawn from the
//!   catalog's colour and glyph, as the hub shows them. Entries are recognised by their
//!   `X-Raven-Suite-App` key.
//! - macOS: none; the apps are started from the hub and its menu-bar icon.

use std::path::{Path, PathBuf};

use crate::desktop_entry;

pub const LAUNCH_ARG: &str = "--launch";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub id: String,
    /// The shortcut's name: the product's own name, which is what people search for.
    pub product: String,
    pub description: String,
    /// The app's program, for its icon (Windows).
    pub icon: PathBuf,
    /// The app's colour and glyph, for the icon drawn on Linux.
    pub accent: Option<String>,
    pub glyph: Option<String>,
}

pub fn arguments_for(id: &str) -> String {
    format!("{LAUNCH_ARG} {id}")
}

/// A file name Windows accepts, from a product name.
pub fn file_name(product: &str) -> String {
    let clean: String = product
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() { '-' } else { c })
        .collect();
    format!("{}.lnk", clean.trim().trim_end_matches('.'))
}

#[cfg(windows)]
pub use shell_links::{icon_changed, sync};

// ---- Linux: desktop entries -----------------------------------------------------------------

/// The key that marks the entries this hub made, with the app's id.
const APP_KEY: &str = "X-Raven-Suite-App";
/// The hub's own entry.
pub const HUB_ENTRY: &str = "raven-suite.desktop";

pub fn entry_file_name(id: &str) -> String {
    format!("raven-suite-app-{id}.desktop")
}

/// The desktop entry that starts an app through the hub.
pub fn app_entry(hub: &Path, app: &Wanted, icon: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={}\n\
         Comment={}\n\
         Exec={} {LAUNCH_ARG} {}\n\
         Icon={}\n\
         Terminal=false\n\
         Categories=Utility;\n\
         {APP_KEY}={}\n",
        desktop_entry::value(&app.product),
        desktop_entry::value(&app.description),
        desktop_entry::exec_arg(&hub.to_string_lossy()),
        app.id,
        desktop_entry::value(&icon.to_string_lossy()),
        app.id,
    )
}

/// The desktop entry of the hub itself.
pub fn hub_entry(hub: &Path, icon: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Raven Suite\n\
         Comment=Install, update and start the PSP tools\n\
         Exec={}\n\
         Icon={}\n\
         Terminal=false\n\
         Categories=Utility;\n\
         StartupWMClass=raven-suite\n\
         {APP_KEY}=\n",
        desktop_entry::exec_arg(&hub.to_string_lossy()),
        desktop_entry::value(&icon.to_string_lossy()),
    )
}

/// The hidden desktop entry that opens `ravensuite://` links with the hub (desktop.rs). The
/// deep-link plugin would make one of the same name.
pub const LINK_HANDLER: &str = "raven-suite-handler.desktop";

pub fn link_handler_entry(hub: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Raven Suite\n\
         Exec={} %u\n\
         Terminal=false\n\
         NoDisplay=true\n\
         MimeType=x-scheme-handler/ravensuite;\n",
        desktop_entry::exec_arg(&hub.to_string_lossy()),
    )
}

/// The 24×24 drawing of a glyph, as `src/lib/Icon.svelte` has it (the hub's own icons).
pub fn glyph_paths(name: &str) -> Option<Vec<&'static str>> {
    const DRAWINGS: &str = include_str!("../../src/lib/Icon.svelte");
    let start = DRAWINGS
        .lines()
        .position(|l| l.trim_start().starts_with(&format!("{name}: [")) || l.trim_start().starts_with(&format!("'{name}': [")))?;
    let mut out = Vec::new();
    for line in DRAWINGS.lines().skip(start) {
        let mut rest = line.split_once('[').map_or(line, |(_, r)| r);
        while let Some(open) = rest.find('\'') {
            let after = &rest[open + 1..];
            let close = after.find('\'')?;
            out.push(&after[..close]);
            rest = &after[close + 1..];
        }
        if line.contains(']') {
            break;
        }
    }
    (!out.is_empty()).then_some(out)
}

fn rgb(hex: &str) -> Option<[f64; 3]> {
    let hex = hex.strip_prefix('#').filter(|h| h.len() == 6)?;
    let c = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok().map(f64::from);
    Some([c(0)?, c(2)?, c(4)?])
}

fn mix(c: [f64; 3], with: f64, amount: f64) -> String {
    let v = |x: f64| (x * (1.0 - amount) + with * amount).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", v(c[0]), v(c[1]), v(c[2]))
}

/// An app's icon as the hub draws its tile (AppIcon.svelte): its glyph, or its initial, in the
/// theme's ink on a rounded square shaded from its colour.
pub fn icon_svg(name: &str, accent: Option<&str>, glyph: Option<&str>) -> String {
    let base = accent.and_then(rgb).unwrap_or([139.0, 92.0, 246.0]);
    let (light, dark) = (mix(base, 255.0, 0.24), mix(base, 0.0, 0.26));
    let drawing = match glyph.and_then(glyph_paths) {
        Some(paths) => {
            let paths: String = paths.iter().map(|d| format!(r#"<path d="{d}"/>"#)).collect();
            format!(
                r##"<g transform="translate(65.6 65.6) scale(5.2)" fill="none" stroke="#07080c" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">{paths}</g>"##
            )
        }
        None => {
            let letter: String = name.trim().chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            let letter = letter.replace('&', "&amp;").replace('<', "&lt;");
            format!(
                r##"<text x="128" y="128" text-anchor="middle" dominant-baseline="central" font-family="sans-serif" font-weight="650" font-size="106" fill="#07080c">{letter}</text>"##
            )
        }
    };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256"><defs><linearGradient id="tile" x1="0.15" y1="0" x2="0.85" y2="1"><stop offset="0" stop-color="{light}"/><stop offset="1" stop-color="{dark}"/></linearGradient></defs><rect x="8" y="8" width="240" height="240" rx="67.2" fill="url(#tile)"/>{drawing}</svg>
"##
    )
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if std::fs::read(path).ok().as_deref() == Some(bytes) {
        return Ok(());
    }
    crate::fsutil::write_atomic(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Makes `folder` hold exactly the wanted apps' desktop entries, all starting `hub`, with their
/// icons in `icons`, and the hub's own entry when `with_hub` (its icon is `hub_icon`, written
/// beside the others). Entries that did not change are not rewritten; other files in the folder
/// are left alone.
pub fn sync_desktop_entries(
    folder: &Path,
    icons: &Path,
    hub: &Path,
    wanted: &[Wanted],
    with_hub: Option<&[u8]>,
) -> Result<(), String> {
    let mut keep = Vec::new();
    if !wanted.is_empty() || with_hub.is_some() {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        std::fs::create_dir_all(icons).map_err(|e| format!("{}: {e}", icons.display()))?;
    }
    for app in wanted {
        let icon = icons.join(format!("{}.svg", app.id));
        write_if_changed(&icon, icon_svg(&app.product, app.accent.as_deref(), app.glyph.as_deref()).as_bytes())?;
        let path = folder.join(entry_file_name(&app.id));
        write_if_changed(&path, app_entry(hub, app, &icon).as_bytes())?;
        keep.push(path);
    }
    if let Some(png) = with_hub {
        let icon = icons.join("raven-suite.png");
        write_if_changed(&icon, png)?;
        let path = folder.join(HUB_ENTRY);
        write_if_changed(&path, hub_entry(hub, &icon).as_bytes())?;
        keep.push(path);
    }
    // Remove this hub's entries that are no longer wanted, and their icons.
    if let Ok(entries) = std::fs::read_dir(folder) {
        for entry in entries.flatten() {
            let path = entry.path();
            let is_entry = path.extension().is_some_and(|e| e == "desktop");
            if !is_entry || keep.contains(&path) {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            if let Some(id) = desktop_entry::get(&text, APP_KEY) {
                let _ = std::fs::remove_file(&path);
                let icon = if id.is_empty() { "raven-suite.png".to_string() } else { format!("{id}.svg") };
                let _ = std::fs::remove_file(icons.join(icon));
            }
        }
    }
    let _ = std::fs::remove_dir(icons); // only succeeds if it is empty
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_safe() {
        assert_eq!(file_name("PSP-Projector"), "PSP-Projector.lnk");
        assert_eq!(file_name("A/B: C?"), "A-B- C-.lnk");
        assert_eq!(file_name("Dots..."), "Dots.lnk");
    }

    fn wanted(id: &str, product: &str, glyph: Option<&str>) -> Wanted {
        Wanted {
            id: id.into(),
            product: product.into(),
            description: format!("{product} through Raven Suite"),
            icon: PathBuf::new(),
            accent: Some("#f0716a".into()),
            glyph: glyph.map(String::from),
        }
    }

    #[test]
    fn glyphs_are_the_hubs_drawings() {
        let book = glyph_paths("book").unwrap();
        assert_eq!(book.len(), 3);
        assert!(book[0].starts_with("M12 6.5C10.2"));
        // Drawn over several lines in Icon.svelte.
        assert_eq!(glyph_paths("folder").unwrap().len(), 1);
        assert_eq!(glyph_paths("arrow-up").unwrap(), ["M12 19V5", "M6 11l6-6 6 6"]);
        assert!(glyph_paths("no-such-glyph").is_none());
        for glyph in ["cast", "book", "players", "folder"] {
            assert!(glyph_paths(glyph).is_some(), "{glyph}");
        }
    }

    #[test]
    fn icons_are_the_apps_tiles() {
        let svg = icon_svg("PSP-Journal", Some("#f0716a"), Some("book"));
        assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        // The accent, lightened and darkened as the hub's tile is.
        assert!(svg.contains(r##"stop-color="#f4938e""##), "{svg}");
        assert!(svg.contains(r##"stop-color="#b2544e""##), "{svg}");
        assert_eq!(svg.matches("<path ").count(), 3);
        let letter = icon_svg("Xyz", None, Some("unknown"));
        assert!(letter.contains(">X</text>") && !letter.contains("<path "));
    }

    #[test]
    fn entries_start_the_app_through_the_hub() {
        let hub = Path::new("/home/me/Apps/RavenSuite-linux-x86_64.AppImage");
        let entry = app_entry(hub, &wanted("read", "PSP-Journal", Some("book")), Path::new("/icons/read.svg"));
        assert_eq!(desktop_entry::get(&entry, "Name"), Some("PSP-Journal"));
        assert_eq!(desktop_entry::get(&entry, "Exec"), Some("/home/me/Apps/RavenSuite-linux-x86_64.AppImage --launch read"));
        assert_eq!(desktop_entry::get(&entry, "Icon"), Some("/icons/read.svg"));
        assert_eq!(desktop_entry::get(&entry, APP_KEY), Some("read"));
        let links = link_handler_entry(hub);
        assert_eq!(desktop_entry::get(&links, "Exec"), Some("/home/me/Apps/RavenSuite-linux-x86_64.AppImage %u"));
        assert_eq!(desktop_entry::get(&links, "MimeType"), Some("x-scheme-handler/ravensuite;"));
        assert_eq!(desktop_entry::get(&links, APP_KEY), None, "not one of the app entries that sync removes");
        let own = hub_entry(Path::new("/home/me/My Apps/Raven.AppImage"), Path::new("/icons/raven-suite.png"));
        assert_eq!(desktop_entry::get(&own, "Exec"), Some(r#""/home/me/My Apps/Raven.AppImage""#));
        assert_eq!(desktop_entry::get(&own, APP_KEY), Some(""));
    }

    #[test]
    fn makes_updates_and_removes_desktop_entries() {
        let root = std::env::temp_dir().join(format!("raven-desktop-entries-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (folder, icons) = (root.join("applications"), root.join("icons"));
        let hub = Path::new("/home/me/hub.AppImage");
        let png: &[u8] = b"\x89PNG";
        sync_desktop_entries(&folder, &icons, hub, &[wanted("read", "PSP-Journal", Some("book")), wanted("manage", "PSP-Manager", Some("folder"))], Some(png)).unwrap();
        assert!(folder.join("raven-suite-app-read.desktop").is_file());
        assert!(folder.join("raven-suite-app-manage.desktop").is_file());
        assert!(folder.join(HUB_ENTRY).is_file());
        assert!(icons.join("read.svg").is_file() && icons.join("raven-suite.png").is_file());

        // Another program's entry stays (the deep-link handler's, say); ours for removed apps go.
        let foreign = folder.join("raven-suite-handler.desktop");
        std::fs::write(&foreign, "[Desktop Entry]\nName=Raven Suite\nMimeType=x-scheme-handler/ravensuite\n").unwrap();
        sync_desktop_entries(&folder, &icons, hub, &[wanted("read", "PSP-Journal", Some("book"))], Some(png)).unwrap();
        assert!(!folder.join("raven-suite-app-manage.desktop").exists() && !icons.join("manage.svg").exists());
        assert!(folder.join("raven-suite-app-read.desktop").is_file() && foreign.is_file());

        // Switched off: all of ours go, the icons' folder with them.
        sync_desktop_entries(&folder, &icons, hub, &[], None).unwrap();
        assert!(!folder.join("raven-suite-app-read.desktop").exists() && !folder.join(HUB_ENTRY).exists());
        assert!(!icons.exists() && foreign.is_file());
        std::fs::remove_dir_all(&root).unwrap();
    }
}

// ---- Windows: shell links ---------------------------------------------------------------------

#[cfg(windows)]
mod shell_links {
    use std::path::{Path, PathBuf};

    use super::{arguments_for, file_name, Wanted, LAUNCH_ARG};

    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED, STGM_READ,
    };
    use windows::Win32::UI::Shell::{
        IShellLinkW, SHChangeNotify, ShellLink, SHCNE_UPDATEITEM, SHCNF_FLUSHNOWAIT, SHCNF_PATHW,
    };

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Link {
        pub target: PathBuf,
        pub arguments: String,
        pub icon: PathBuf,
        pub description: String,
    }

    /// COM for the current thread, for as long as the guard lives. If the thread already uses COM
    /// in another mode (RPC_E_CHANGED_MODE), COM is still usable and is left as it was.
    struct Com(bool);

    impl Com {
        fn init() -> Self {
            // SAFETY: plain COM initialisation of the current thread.
            Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
        }
    }

    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: balances the successful CoInitializeEx (S_OK or S_FALSE) above.
                unsafe { CoUninitialize() };
            }
        }
    }

    fn shell_link() -> windows::core::Result<IShellLinkW> {
        // SAFETY: creates the system's ShellLink object in this process.
        unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
    }

    fn from_wide(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    fn write_link(path: &Path, link: &Link) -> windows::core::Result<()> {
        let shell = shell_link()?;
        // SAFETY: COM calls on a live IShellLinkW with valid NUL-terminated strings.
        unsafe {
            shell.SetPath(&HSTRING::from(link.target.as_os_str()))?;
            shell.SetArguments(&HSTRING::from(link.arguments.as_str()))?;
            shell.SetIconLocation(&HSTRING::from(link.icon.as_os_str()), 0)?;
            shell.SetDescription(&HSTRING::from(link.description.as_str()))?;
            if let Some(dir) = link.target.parent() {
                shell.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
            }
            shell.cast::<IPersistFile>()?.Save(&HSTRING::from(path.as_os_str()), true)
        }
    }

    fn read_link(path: &Path) -> windows::core::Result<Link> {
        let shell = shell_link()?;
        let mut target = vec![0u16; 1024];
        let mut arguments = vec![0u16; 1024];
        let mut icon = vec![0u16; 1024];
        let mut description = vec![0u16; 1024];
        let mut icon_index = 0;
        // SAFETY: COM calls on a live IShellLinkW; every buffer is writable for its length.
        unsafe {
            shell.cast::<IPersistFile>()?.Load(&HSTRING::from(path.as_os_str()), STGM_READ)?;
            shell.GetPath(&mut target, std::ptr::null_mut(), 0)?;
            shell.GetArguments(&mut arguments)?;
            shell.GetIconLocation(&mut icon, &mut icon_index)?;
            shell.GetDescription(&mut description)?;
        }
        Ok(Link {
            target: PathBuf::from(from_wide(&target)),
            arguments: from_wide(&arguments),
            icon: PathBuf::from(from_wide(&icon)),
            description: from_wide(&description),
        })
    }

    /// Tells Windows that the file at `path` is no longer what it was.
    fn changed(path: &Path) {
        let wide = HSTRING::from(path.as_os_str());
        // SAFETY: SHCNF_PATHW takes a NUL-terminated UTF-16 path, which `wide` is for the whole
        // call. The notice is posted, not waited for.
        unsafe {
            SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW | SHCNF_FLUSHNOWAIT, Some(wide.as_ptr().cast()), None)
        };
    }

    /// For after an app's program was replaced by a newer one, whose icon may be another: has
    /// Windows read the icon again. Windows remembers a program's icon by the program's path, and
    /// the Start menu its own picture of a shortcut for as long as the shortcut does not change, so
    /// without this an update goes on showing the old icon there. `shortcut` is the app's
    /// Start-menu shortcut, if this hub makes one; it is written again as it is.
    pub fn icon_changed(program: &Path, shortcut: Option<&Path>) {
        changed(program);
        let Some(shortcut) = shortcut.filter(|s| s.is_file()) else { return };
        let _com = Com::init();
        if let Ok(link) = read_link(shortcut) {
            if write_link(shortcut, &link).is_ok() {
                changed(shortcut);
            }
        }
    }

    /// Makes the folder hold exactly the wanted apps' shortcuts, all starting `hub`. Unchanged
    /// shortcuts are not rewritten. The folder is removed when nothing is left in it.
    pub fn sync(folder: &Path, hub: &Path, wanted: &[Wanted]) -> Result<(), String> {
        let _com = Com::init();
        let mut keep = Vec::new();
        if !wanted.is_empty() {
            std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        }
        for app in wanted {
            let path = folder.join(file_name(&app.product));
            let link = Link {
                target: hub.to_path_buf(),
                arguments: arguments_for(&app.id),
                icon: app.icon.clone(),
                description: app.description.clone(),
            };
            if read_link(&path).ok().as_ref() != Some(&link) {
                write_link(&path, &link).map_err(|e| format!("{}: {e}", path.display()))?;
            }
            keep.push(path);
        }
        // Remove this hub's shortcuts for apps that are no longer wanted.
        if let Ok(entries) = std::fs::read_dir(folder) {
            for entry in entries.flatten() {
                let path = entry.path();
                let is_link = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
                if !is_link || keep.contains(&path) {
                    continue;
                }
                let ours = read_link(&path)
                    .is_ok_and(|l| l.arguments.split_whitespace().next() == Some(LAUNCH_ARG));
                if ours {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        let _ = std::fs::remove_dir(folder); // only succeeds if it is empty
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn scratch(name: &str) -> PathBuf {
            let dir = std::env::temp_dir()
                .join(format!("raven-startmenu-{name}-{}", std::process::id()))
                .join("Raven Suite");
            let _ = std::fs::remove_dir_all(dir.parent().unwrap());
            dir
        }

        fn wanted(id: &str, product: &str) -> Wanted {
            Wanted {
                id: id.into(),
                product: product.into(),
                description: format!("{product} through Raven Suite"),
                icon: std::env::current_exe().unwrap(),
                accent: None,
                glyph: None,
            }
        }

        #[test]
        fn makes_updates_and_removes_shortcuts() {
            let _com = Com::init(); // for reading the shortcuts back here
            let folder = scratch("sync");
            let hub = std::env::current_exe().unwrap();
            sync(&folder, &hub, &[wanted("project", "PSP-Projector"), wanted("read", "PSP-Journal")]).unwrap();

            let link = read_link(&folder.join("PSP-Projector.lnk")).unwrap();
            assert_eq!(link.target, hub);
            assert_eq!(link.arguments, "--launch project");
            assert_eq!(link.icon, std::env::current_exe().unwrap());
            assert_eq!(link.description, "PSP-Projector through Raven Suite");
            assert!(folder.join("PSP-Journal.lnk").is_file());

            // A shortcut that is not the hub's (no --launch) stays, ours for removed apps go.
            let foreign = folder.join("Raven Suite.lnk");
            write_link(
                &foreign,
                &Link { target: hub.clone(), arguments: String::new(), icon: hub.clone(), description: String::new() },
            )
            .unwrap();
            sync(&folder, &hub, &[wanted("read", "PSP-Journal")]).unwrap();
            assert!(!folder.join("PSP-Projector.lnk").exists());
            assert!(folder.join("PSP-Journal.lnk").is_file());
            assert!(foreign.is_file());

            // Nothing wanted: ours go, the folder stays for the foreign one.
            sync(&folder, &hub, &[]).unwrap();
            assert!(!folder.join("PSP-Journal.lnk").exists());
            assert!(foreign.is_file());
            std::fs::remove_file(&foreign).unwrap();
            sync(&folder, &hub, &[]).unwrap();
            assert!(!folder.exists(), "an empty folder is removed");
            let _ = std::fs::remove_dir_all(folder.parent().unwrap());
        }

        #[test]
        fn a_replaced_program_has_its_shortcut_written_again_as_it_was() {
            let _com = Com::init();
            let folder = scratch("icon");
            let hub = std::env::current_exe().unwrap();
            sync(&folder, &hub, &[wanted("project", "PSP-Projector")]).unwrap();
            let shortcut = folder.join("PSP-Projector.lnk");
            let before = read_link(&shortcut).unwrap();
            let age = |p: &Path| std::fs::metadata(p).unwrap().modified().unwrap();
            let written = age(&shortcut);
            std::thread::sleep(std::time::Duration::from_millis(30));

            icon_changed(&hub, Some(&shortcut));
            assert_eq!(read_link(&shortcut).unwrap(), before);
            assert!(age(&shortcut) > written, "the shortcut was not written again");

            // No shortcut (the Start menu is switched off, or there is none yet): none is made.
            let absent = folder.join("PSP-Connect.lnk");
            icon_changed(&hub, Some(&absent));
            icon_changed(&hub, None);
            assert!(!absent.exists());
            let _ = std::fs::remove_dir_all(folder.parent().unwrap());
        }
    }
}
