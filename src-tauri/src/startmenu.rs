//! Start-menu shortcuts for the installed apps: `Start Menu\Programs\Raven Suite\<Product>.lnk`.
//! Each starts the app through the hub (`raven-suite.exe --launch <id>`), so that a second copy
//! is never started and a clash over the PSP's USB connection is asked about first, and each
//! shows the app's own icon. Shortcuts are recognised by that argument: any other file in the
//! folder (such as the hub's own shortcut, made by its installer) is left alone.

use std::path::{Path, PathBuf};

use windows::core::{Interface, HSTRING};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::{
    IShellLinkW, SHChangeNotify, ShellLink, SHCNE_UPDATEITEM, SHCNF_FLUSHNOWAIT, SHCNF_PATHW,
};

pub const LAUNCH_ARG: &str = "--launch";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub id: String,
    /// The shortcut's name: the product's own name, which is what people search for.
    pub product: String,
    pub description: String,
    /// The app's program, for its icon.
    pub icon: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub target: PathBuf,
    pub arguments: String,
    pub icon: PathBuf,
    pub description: String,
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
        }
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(file_name("PSP-Projector"), "PSP-Projector.lnk");
        assert_eq!(file_name("A/B: C?"), "A-B- C-.lnk");
        assert_eq!(file_name("Dots..."), "Dots.lnk");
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
