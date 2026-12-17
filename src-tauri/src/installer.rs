//! Installing apps: downloading a release asset, checking it against the SHA-256 GitHub
//! published for it, putting it in place, and remembering what was installed.
//!
//! Each app has a folder `apps\<id>` under the hub's local data folder, holding the program
//! (when the hub downloaded it) and `installed.json`, the record of what is installed and where.
//! A copy the user already had is recorded where it is and never moved, changed or deleted.
//!
//! The program is the downloaded file itself on Windows and Linux (made executable on Linux: a
//! single program file or an AppImage). On macOS an app comes as a zip holding `<Name>.app`,
//! which is unpacked with `ditto` (the way Finder does, keeping links and permissions) and is
//! the program; its record keeps the zip's checksum, which is what GitHub publishes.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::fsutil;
use crate::paths;
use crate::releases::{Asset, Release};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// Downloaded by the hub into its own folder.
    Downloaded,
    /// A copy the user pointed the hub at.
    Located,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallRecord {
    pub source: Source,
    pub path: PathBuf,
    /// Release tag, when known.
    pub tag: Option<String>,
    /// When that release was published (tells rolling `latest` builds apart).
    pub published_at: Option<String>,
    /// Lowercase hex SHA-256 of the program file.
    pub sha256: String,
    /// Seconds since 1970.
    pub installed_at: u64,
    /// The program is the app's Pro version (proversions.rs).
    #[serde(default)]
    pub pro: bool,
}

pub fn app_dir(id: &str) -> PathBuf {
    paths::local_dir().join("apps").join(id)
}

fn record_file(id: &str) -> PathBuf {
    app_dir(id).join("installed.json")
}

pub fn load(id: &str) -> Option<InstallRecord> {
    let bytes = std::fs::read(record_file(id)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn save(id: &str, record: &InstallRecord) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(record).map_err(io::Error::other)?;
    fsutil::write_atomic(&record_file(id), &bytes)
}

/// Forgets an app. A downloaded program is deleted with its folder; a located copy is left
/// alone, only the record goes.
pub fn remove(id: &str, record: &InstallRecord) -> io::Result<()> {
    let dir = app_dir(id);
    if record.source == Source::Downloaded && record.path.starts_with(&dir) {
        let removed = if is_app_bundle(&record.path) {
            std::fs::remove_dir_all(&record.path)
        } else {
            std::fs::remove_file(&record.path)
        };
        match removed {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    match std::fs::remove_file(record_file(id)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let _ = std::fs::remove_dir_all(dir.join(".download"));
    let _ = std::fs::remove_dir(&dir); // only if empty
    Ok(())
}

/// After an update: deletes the program `old` recorded if the new one went beside it under
/// another file name, as happens when an app is renamed. It would otherwise stay in the app's
/// folder for good. Only a program the hub itself downloaded into `dir` is ever deleted.
pub fn discard_replaced(dir: &Path, old: &InstallRecord, new: &InstallRecord) {
    if old.source == Source::Downloaded
        && new.source == Source::Downloaded
        && old.path.starts_with(dir)
        && paths::same_file_key(&old.path) != paths::same_file_key(&new.path)
    {
        if is_app_bundle(&old.path) {
            let _ = std::fs::remove_dir_all(&old.path);
        } else {
            let _ = std::fs::remove_file(&old.path);
        }
    }
}

pub fn hash_file(path: &Path) -> io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("The download failed. Check the internet connection and try again.")]
    Network,
    #[error("GitHub answered the download with an error (HTTP {0}).")]
    Status(u16),
    #[error("The download was incomplete ({got} of {want} bytes). Try again.")]
    Incomplete { got: u64, want: u64 },
    #[error("The downloaded file does not match the checksum GitHub published for it, so it was thrown away. Try again.")]
    Mismatch,
    #[error("The program file is in use. Close the app and try again.")]
    InUse,
    #[error("The download has no Mac app in it.")]
    NoApp,
    #[error("Could not save the app: {0}")]
    Io(#[from] io::Error),
}

/// Downloads `asset` of `release` into `dir`, checks it, and puts it in place as
/// `dir\<asset name>`, replacing an older download. `progress(received, total)` is called
/// a few times a second. The record is returned, not saved.
pub async fn download(
    client: &reqwest::Client,
    dir: &Path,
    release: &Release,
    asset: &Asset,
    mut progress: impl FnMut(u64, u64),
) -> Result<InstallRecord, InstallError> {
    let staging = dir.join(".download");
    std::fs::create_dir_all(&staging)?;
    let part = staging.join(format!("{}.part", asset.name));
    let target = dir.join(&asset.name);

    let mut response = client
        .get(&asset.download_url)
        .send()
        .await
        .map_err(|_| InstallError::Network)?;
    if !response.status().is_success() {
        return Err(InstallError::Status(response.status().as_u16()));
    }
    let total = response.content_length().unwrap_or(asset.size);

    let result: Result<String, InstallError> = async {
        let mut file = std::fs::File::create(&part)?;
        let mut hasher = Sha256::new();
        let mut received = 0u64;
        let mut last_report = Instant::now();
        progress(0, total);
        while let Some(chunk) = response.chunk().await.map_err(|_| InstallError::Network)? {
            file.write_all(&chunk)?;
            hasher.update(&chunk);
            received += chunk.len() as u64;
            if last_report.elapsed() >= Duration::from_millis(100) {
                progress(received, total);
                last_report = Instant::now();
            }
        }
        file.sync_all()?;
        progress(received, total);
        if received != asset.size {
            return Err(InstallError::Incomplete { got: received, want: asset.size });
        }
        let sha256 = hex::encode(hasher.finalize());
        if asset.sha256.as_deref().is_some_and(|want| want != sha256) {
            return Err(InstallError::Mismatch);
        }
        Ok(sha256)
    }
    .await;

    let sha256 = match result {
        Ok(h) => h,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    };
    let target = if cfg!(target_os = "macos") && is_zip(&asset.name) {
        place_app_bundle(dir, &part, unzip_with_ditto)?
    } else {
        place_file(&part, &target)?
    };
    let _ = std::fs::remove_dir(&staging);

    Ok(InstallRecord {
        source: Source::Downloaded,
        path: target,
        tag: Some(release.tag.clone()),
        published_at: release.published_at.clone(),
        sha256,
        installed_at: fsutil::now_unix(),
        pro: release.pro,
    })
}

fn is_zip(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".zip")
}

fn in_use_or(e: io::Error) -> InstallError {
    // Windows: ERROR_ACCESS_DENIED / ERROR_SHARING_VIOLATION; elsewhere ETXTBSY. The old
    // program is running.
    let busy = if cfg!(windows) { [5, 32] } else { [26, 26] };
    match e.raw_os_error() {
        Some(code) if busy.contains(&code) => InstallError::InUse,
        _ => InstallError::Io(e),
    }
}

/// Moves a checked download to `target`, over an older one. On macOS and Linux it is made
/// executable first (`rwxr-xr-x`).
fn place_file(part: &Path, target: &Path) -> Result<PathBuf, InstallError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(part, std::fs::Permissions::from_mode(0o755))?;
    }
    if let Err(e) = std::fs::rename(part, target) {
        let _ = std::fs::remove_file(part);
        return Err(in_use_or(e));
    }
    Ok(target.to_path_buf())
}

/// Unpacks a Mac app's zip with `ditto`, as Finder does: links, permissions and the app's
/// signature come out as they went in.
fn unzip_with_ditto(zip: &Path, into: &Path) -> io::Result<()> {
    let status = std::process::Command::new("/usr/bin/ditto").arg("-x").arg("-k").arg(zip).arg(into).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("ditto could not unpack the download ({status})")))
    }
}

/// The `.app` folder in an unpacked zip: at its top, or one folder down.
fn find_app(unpacked: &Path) -> Option<PathBuf> {
    let apps_in = |dir: &Path| -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && p.file_name().is_some_and(|n| n != "__MACOSX"))
            .collect();
        found.sort();
        found
    };
    let is_app = |p: &PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"));
    let top = apps_in(unpacked);
    top.iter().find(|p| is_app(p)).cloned().or_else(|| top.iter().flat_map(|d| apps_in(d)).find(is_app))
}

/// Puts the Mac app from the checked zip `zip` (in `dir/.download`) in place as
/// `dir/<Name>.app`, over an older one, which is put back if the new one cannot be moved in.
/// Files the hub downloads itself carry no quarantine mark, so the app opens without
/// Gatekeeper's question; a mark that is there all the same is taken off. The zip is deleted.
pub fn place_app_bundle(
    dir: &Path,
    zip: &Path,
    unzip: impl Fn(&Path, &Path) -> io::Result<()>,
) -> Result<PathBuf, InstallError> {
    let staging = zip.parent().unwrap_or(dir).to_path_buf();
    let unpacked = staging.join("unpacked");
    let old = staging.join("replaced");
    let _ = std::fs::remove_dir_all(&unpacked);
    let _ = std::fs::remove_dir_all(&old);
    let result = (|| {
        std::fs::create_dir_all(&unpacked)?;
        unzip(zip, &unpacked)?;
        let bundle = find_app(&unpacked).ok_or(InstallError::NoApp)?;
        let target = dir.join(bundle.file_name().ok_or(InstallError::NoApp)?);
        if target.exists() {
            std::fs::rename(&target, &old).map_err(in_use_or)?;
        }
        if let Err(e) = std::fs::rename(&bundle, &target) {
            if old.exists() {
                let _ = std::fs::rename(&old, &target);
            }
            return Err(in_use_or(e));
        }
        clear_quarantine(&target);
        Ok(target)
    })();
    let _ = std::fs::remove_dir_all(&unpacked);
    let _ = std::fs::remove_dir_all(&old);
    let _ = std::fs::remove_file(zip);
    result
}

#[cfg(target_os = "macos")]
fn clear_quarantine(app: &Path) {
    let _ = std::process::Command::new("/usr/bin/xattr")
        .args(["-d", "-r", "com.apple.quarantine"])
        .arg(app)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

#[cfg(not(target_os = "macos"))]
fn clear_quarantine(_app: &Path) {}

/// Whether an app's program is there: a file, or on macOS an app's `.app` folder.
pub fn present(path: &Path) -> bool {
    path.is_file() || (is_app_bundle(path) && path.join("Contents").is_dir())
}

/// A Mac app: a folder whose name ends in `.app`.
pub fn is_app_bundle(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")) && path.is_dir()
}

/// What a copy the user already has is recognised by: the SHA-256 of the program file, or of a
/// Mac app's `Contents/Info.plist` (a release's checksum is its zip's, which an unpacked app
/// never matches; such a copy is recognised by its version instead, `bundle_version`).
pub fn fingerprint(path: &Path) -> io::Result<String> {
    if is_app_bundle(path) {
        hash_file(&path.join("Contents").join("Info.plist"))
    } else {
        hash_file(path)
    }
}

/// A Mac app's version (`CFBundleShortVersionString` in its `Info.plist`).
pub fn bundle_version(path: &Path) -> Option<String> {
    if !is_app_bundle(path) {
        return None;
    }
    plist_version(&std::fs::read_to_string(path.join("Contents").join("Info.plist")).ok()?)
}

/// `CFBundleShortVersionString` from an `Info.plist` in XML, as PyInstaller and Tauri write it.
pub fn plist_version(text: &str) -> Option<String> {
    let after = &text[text.find("<key>CFBundleShortVersionString</key>")? + 37..];
    let value = after.trim_start().strip_prefix("<string>")?;
    let value = value[..value.find("</string>")?].trim();
    (!value.is_empty()).then(|| value.to_string())
}

/// Whether `release` differs from what is installed. Compared by checksum when GitHub gives
/// one (the only way to notice a new build behind the same tag), else by tag.
///
/// An app's two builds carry the same tags. A Pro version stays when Pro is off, until a
/// newer version is out: it is the same program with its Pro features locked. With Pro on,
/// the Pro version takes the other build's place.
pub fn update_available(installed: &InstallRecord, release: &Release) -> bool {
    let another_tag = installed.tag.as_deref() != Some(release.tag.as_str());
    match &release.asset {
        Some(_) if installed.pro && !release.pro => another_tag,
        Some(asset) => match &asset.sha256 {
            Some(sha) => *sha != installed.sha256,
            None => another_tag || installed.pro != release.pro,
        },
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(sha: &str, tag: Option<&str>) -> InstallRecord {
        InstallRecord {
            source: Source::Downloaded,
            path: PathBuf::from(r"C:\x\X.exe"),
            tag: tag.map(String::from),
            published_at: None,
            sha256: sha.into(),
            installed_at: 0,
            pro: false,
        }
    }

    fn release(tag: &str, sha: Option<&str>, has_asset: bool) -> Release {
        Release {
            tag: tag.into(),
            published_at: None,
            prerelease: false,
            html_url: String::new(),
            asset: has_asset.then(|| Asset {
                name: "X.exe".into(),
                size: 1,
                download_url: String::new(),
                sha256: sha.map(String::from),
            }),
            pro: false,
        }
    }

    #[test]
    fn update_detection() {
        let installed = record("aa", Some("latest"));
        // A new build behind the same rolling tag.
        assert!(update_available(&installed, &release("latest", Some("bb"), true)));
        assert!(!update_available(&installed, &release("latest", Some("aa"), true)));
        // No checksum published: fall back to the tag.
        assert!(!update_available(&installed, &release("latest", None, true)));
        assert!(update_available(&installed, &release("v2", None, true)));
        // Nothing to install.
        assert!(!update_available(&installed, &release("v2", Some("bb"), false)));
    }

    /// An app's two builds have the same tags and different checksums.
    #[test]
    fn the_pro_version_takes_the_other_builds_place_and_stays_when_pro_is_off() {
        let pro = |tag: &str, sha: Option<&str>| Release { pro: true, ..release(tag, sha, true) };
        let base = record("aa", Some("v1"));
        let with_pro = InstallRecord { pro: true, ..record("pp", Some("v1")) };

        // Pro is on: the Pro version of the same tag replaces the other build, once.
        assert!(update_available(&base, &pro("v1", Some("pp"))));
        assert!(update_available(&base, &pro("v1", None)), "also when no checksum is given");
        assert!(!update_available(&with_pro, &pro("v1", Some("pp"))));
        assert!(!update_available(&with_pro, &pro("v1", None)));
        assert!(update_available(&with_pro, &pro("v2", Some("qq"))));

        // Pro is off: an installed Pro version stays until a newer version is out.
        assert!(!update_available(&with_pro, &release("v1", Some("aa"), true)));
        assert!(!update_available(&with_pro, &release("v1", None, true)));
        assert!(update_available(&with_pro, &release("v2", Some("bb"), true)));
        assert!(!update_available(&with_pro, &release("v2", Some("bb"), false)), "nothing to install");
    }

    #[test]
    fn a_record_from_before_pro_versions_is_the_other_build() {
        let old = r#"{ "source": "downloaded", "path": "X.exe", "tag": "v1", "publishedAt": null,
                       "sha256": "aa", "installedAt": 5 }"#;
        let read: InstallRecord = serde_json::from_str(old).unwrap();
        assert!(!read.pro);
        let kept = InstallRecord { pro: true, ..read };
        let again: InstallRecord = serde_json::from_str(&serde_json::to_string(&kept).unwrap()).unwrap();
        assert!(again.pro);
    }

    #[test]
    fn an_update_under_a_new_name_takes_the_old_program_away() {
        let dir = scratch("renamed");
        let at = |name: &str, source: Source| {
            std::fs::write(dir.join(name), b"MZ").unwrap();
            InstallRecord { source, path: dir.join(name), ..record("aa", None) }
        };
        let old = at("Old-Name.exe", Source::Downloaded);
        let new = at("New-Name.exe", Source::Downloaded);
        discard_replaced(&dir, &old, &new);
        assert!(!old.path.exists() && new.path.is_file());

        // The same file, however it is spelled, is the new program: it stays. (Only Windows
        // ignores case in file names.)
        if cfg!(windows) {
            let respelled = InstallRecord { path: dir.join("NEW-NAME.EXE"), ..new.clone() };
            discard_replaced(&dir, &respelled, &new);
            assert!(new.path.is_file());
        }

        // A copy the user pointed the hub at is theirs, wherever it is.
        let theirs = at("Theirs.exe", Source::Located);
        discard_replaced(&dir, &theirs, &new);
        let elsewhere = scratch("renamed-elsewhere");
        std::fs::write(elsewhere.join("Old-Name.exe"), b"MZ").unwrap();
        let outside = InstallRecord { path: elsewhere.join("Old-Name.exe"), ..old.clone() };
        discard_replaced(&dir, &outside, &new);
        assert!(theirs.path.is_file() && outside.path.is_file());

        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::remove_dir_all(&elsewhere).unwrap();
    }

    #[test]
    fn hashes_files() {
        let dir = std::env::temp_dir().join(format!("raven-hash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("abc.txt");
        std::fs::write(&file, b"abc").unwrap();
        assert_eq!(
            hash_file(&file).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Serves `body` once over HTTP on a local port, claiming `claimed_len` bytes.
    fn serve_once(body: &'static [u8], claimed_len: usize) -> String {
        use std::io::{BufRead, BufReader};
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/X.exe", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 2 {
                line.clear();
            }
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {claimed_len}\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body);
        });
        url
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("raven-dl-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn served(url: String, size: u64, sha: Option<&str>) -> (Release, Asset) {
        let asset = Asset { name: "X.exe".into(), size, download_url: url, sha256: sha.map(String::from) };
        let mut rel = release("project-v1.0.0", None, false);
        rel.asset = Some(asset.clone());
        (rel, asset)
    }

    const BODY: &[u8] = b"MZ pretend program";

    fn body_sha() -> String {
        hex::encode(Sha256::digest(BODY))
    }

    #[tokio::test]
    async fn download_checks_and_installs() {
        let dir = scratch("ok");
        std::fs::write(dir.join("X.exe"), b"older build").unwrap();
        let (rel, asset) = served(serve_once(BODY, BODY.len()), BODY.len() as u64, Some(&body_sha()));
        let mut last = (0, 0);
        let rec = download(&reqwest::Client::new(), &dir, &rel, &asset, |r, t| last = (r, t))
            .await
            .unwrap();
        assert_eq!(rec.path, dir.join("X.exe"));
        assert_eq!(std::fs::read(&rec.path).unwrap(), BODY, "the older build was replaced");
        assert_eq!(rec.sha256, body_sha());
        assert_eq!(rec.tag.as_deref(), Some("project-v1.0.0"));
        assert_eq!(last, (BODY.len() as u64, BODY.len() as u64));
        assert!(!dir.join(".download").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn download_with_the_wrong_checksum_is_thrown_away() {
        let dir = scratch("bad");
        std::fs::write(dir.join("X.exe"), b"older build").unwrap();
        let wrong = "0".repeat(64);
        let (rel, asset) = served(serve_once(BODY, BODY.len()), BODY.len() as u64, Some(&wrong));
        let err = download(&reqwest::Client::new(), &dir, &rel, &asset, |_, _| {}).await.unwrap_err();
        assert!(matches!(err, InstallError::Mismatch), "{err}");
        assert_eq!(std::fs::read(dir.join("X.exe")).unwrap(), b"older build", "old copy untouched");
        assert!(!dir.join(".download").join("X.exe.part").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn short_download_is_refused() {
        let dir = scratch("short");
        // GitHub says the file is longer than what arrives.
        let (rel, asset) = served(serve_once(BODY, BODY.len()), BODY.len() as u64 + 10, None);
        let err = download(&reqwest::Client::new(), &dir, &rel, &asset, |_, _| {}).await.unwrap_err();
        assert!(matches!(err, InstallError::Incomplete { .. }), "{err}");
        assert!(!dir.join("X.exe").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A stand-in for ditto: "unpacks" a Mac app with the given folder name.
    fn fake_unzip(name: &'static str) -> impl Fn(&Path, &Path) -> io::Result<()> {
        move |_zip, into| {
            let exe = into.join(name).join("Contents").join("MacOS");
            std::fs::create_dir_all(&exe)?;
            std::fs::write(exe.join("program"), b"new")?;
            std::fs::write(into.join(name).join("Contents").join("Info.plist"), PLIST)
        }
    }

    const PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
	<key>CFBundleExecutable</key>
	<string>PSP-Journal</string>
	<key>CFBundleShortVersionString</key>
	<string>1.2.0</string>
</dict>
</plist>"#;

    #[test]
    fn a_mac_app_is_unpacked_into_place() {
        let dir = scratch("mac");
        let staging = dir.join(".download");
        std::fs::create_dir_all(&staging).unwrap();
        // An older copy, which the new one replaces.
        std::fs::create_dir_all(dir.join("PSP-Journal.app").join("Contents")).unwrap();
        std::fs::write(dir.join("PSP-Journal.app").join("Contents").join("old"), b"old").unwrap();
        let zip = staging.join("PSP-Journal-macos.zip.part");
        std::fs::write(&zip, b"PK").unwrap();

        let app = place_app_bundle(&dir, &zip, fake_unzip("PSP-Journal.app")).unwrap();
        assert_eq!(app, dir.join("PSP-Journal.app"));
        assert!(present(&app) && is_app_bundle(&app));
        assert!(app.join("Contents").join("MacOS").join("program").is_file());
        assert!(!app.join("Contents").join("old").exists(), "the older copy is gone");
        assert!(!zip.exists() && !staging.join("unpacked").exists() && !staging.join("replaced").exists());
        assert_eq!(bundle_version(&app).as_deref(), Some("1.2.0"));
        assert_eq!(fingerprint(&app).unwrap(), hex::encode(Sha256::digest(PLIST)));

        // A zip without an app is refused, and what was installed stays.
        std::fs::write(&zip, b"PK").unwrap();
        let none = |_: &Path, into: &Path| std::fs::write(into.join("README.txt"), b"x");
        assert!(matches!(place_app_bundle(&dir, &zip, none), Err(InstallError::NoApp)));
        assert!(app.join("Contents").join("MacOS").join("program").is_file());

        // An update under another name takes the whole older app folder away.
        let old = InstallRecord { path: app.clone(), ..record("aa", None) };
        std::fs::create_dir_all(dir.join("PSP-Journal 2.app").join("Contents")).unwrap();
        let new = InstallRecord { path: dir.join("PSP-Journal 2.app"), ..record("bb", None) };
        discard_replaced(&dir, &old, &new);
        assert!(!app.exists() && present(&new.path));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_app_one_folder_down_is_found_too() {
        let dir = scratch("mac-nested");
        let unpacked = dir.join("u");
        std::fs::create_dir_all(unpacked.join("__MACOSX")).unwrap();
        std::fs::create_dir_all(unpacked.join("PSP-Manager").join("PSP-Manager.app")).unwrap();
        assert_eq!(find_app(&unpacked), Some(unpacked.join("PSP-Manager").join("PSP-Manager.app")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn versions_from_info_plists() {
        assert_eq!(plist_version(PLIST).as_deref(), Some("1.2.0"));
        assert_eq!(plist_version("<dict></dict>"), None);
        assert_eq!(plist_version("<key>CFBundleShortVersionString</key> <string> </string>"), None);
    }

    #[cfg(unix)]
    #[test]
    fn programs_are_made_executable() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("exec");
        let part = dir.join("X.part");
        std::fs::write(&part, b"\x7fELF").unwrap();
        let program = place_file(&part, &dir.join("PSP-Journal-linux-x86_64")).unwrap();
        assert_eq!(std::fs::metadata(&program).unwrap().permissions().mode() & 0o777, 0o755);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn record_round_trip() {
        let r = record("aa", Some("v1"));
        let text = serde_json::to_string(&r).unwrap();
        assert!(text.contains("\"source\":\"downloaded\""));
        assert!(text.contains("\"publishedAt\""));
        assert_eq!(serde_json::from_str::<InstallRecord>(&text).unwrap(), r);
    }
}
