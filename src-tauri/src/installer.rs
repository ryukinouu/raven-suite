//! Installing apps: downloading a release asset, checking it against the SHA-256 GitHub
//! published for it, putting it in place, and remembering what was installed.
//!
//! Each app has a folder `apps\<id>` under the hub's local data folder, holding the program
//! (when the hub downloaded it) and `installed.json`, the record of what is installed and where.
//! A copy the user already had is recorded where it is and never moved, changed or deleted.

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
        match std::fs::remove_file(&record.path) {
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
        let _ = std::fs::remove_file(&old.path);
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
    if let Err(e) = std::fs::rename(&part, &target) {
        let _ = std::fs::remove_file(&part);
        // ERROR_SHARING_VIOLATION / ERROR_ACCESS_DENIED: the old program is running.
        return Err(match e.raw_os_error() {
            Some(5) | Some(32) => InstallError::InUse,
            _ => InstallError::Io(e),
        });
    }
    let _ = std::fs::remove_dir(&staging);

    Ok(InstallRecord {
        source: Source::Downloaded,
        path: target,
        tag: Some(release.tag.clone()),
        published_at: release.published_at.clone(),
        sha256,
        installed_at: fsutil::now_unix(),
    })
}

/// Whether `release` differs from what is installed. Compared by checksum when GitHub gives
/// one (the only way to notice a new build behind the same tag), else by tag.
pub fn update_available(installed: &InstallRecord, release: &Release) -> bool {
    match &release.asset {
        Some(asset) => match &asset.sha256 {
            Some(sha) => *sha != installed.sha256,
            None => installed.tag.as_deref() != Some(release.tag.as_str()),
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

        // The same file, however it is spelled, is the new program: it stays.
        let respelled = InstallRecord { path: dir.join("NEW-NAME.EXE"), ..new.clone() };
        discard_replaced(&dir, &respelled, &new);
        assert!(new.path.is_file());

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

    #[test]
    fn record_round_trip() {
        let r = record("aa", Some("v1"));
        let text = serde_json::to_string(&r).unwrap();
        assert!(text.contains("\"source\":\"downloaded\""));
        assert!(text.contains("\"publishedAt\""));
        assert_eq!(serde_json::from_str::<InstallRecord>(&text).unwrap(), r);
    }
}
