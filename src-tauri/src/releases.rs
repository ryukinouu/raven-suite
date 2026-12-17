//! Asking GitHub about releases. Answers are cached with their ETag: asking again costs nothing
//! against GitHub's 60-requests-an-hour limit when nothing changed, and when GitHub cannot be
//! reached the last answer is used (marked stale).

use std::path::PathBuf;
use std::time::Duration;

use reqwest::header::{ACCEPT, ETAG, IF_NONE_MATCH};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalog::{AppEntry, Pick};
use crate::fsutil;

const API: &str = "https://api.github.com";

/// GitHub's API address. Debug builds can be pointed elsewhere with RAVEN_SUITE_GITHUB_API,
/// e.g. at `tools/fake-releases.mjs`, which serves local builds the way GitHub would.
fn api() -> String {
    #[cfg(debug_assertions)]
    if let Ok(base) = std::env::var("RAVEN_SUITE_GITHUB_API") {
        return base.trim_end_matches('/').to_string();
    }
    API.to_string()
}

/// A release, reduced to what the hub needs, with the app's asset picked out.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub tag: String,
    pub published_at: Option<String>,
    pub prerelease: bool,
    pub html_url: String,
    /// `None` if the release has no file of the catalog's asset name (for this system).
    pub asset: Option<Asset>,
    /// The app's Pro version, which the licence service hands out (proversions.rs). Its
    /// asset has no address until one is asked for, at the moment of installing.
    #[serde(default)]
    pub pro: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Asset {
    pub name: String,
    pub size: u64,
    pub download_url: String,
    /// Lowercase hex SHA-256 from GitHub's `digest` field (assets uploaded before mid-2025
    /// have none).
    pub sha256: Option<String>,
}

/// A release as GitHub's API describes it.
#[derive(Debug, Clone, Deserialize)]
pub struct GhRelease {
    pub tag_name: String,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
    pub html_url: String,
    #[serde(default)]
    pub assets: Vec<GhAsset>,
}

/// The newest published release (not a draft or pre-release) whose tag starts with `prefix`.
pub fn newest_with_prefix<'a>(releases: &'a [GhRelease], prefix: &str) -> Option<&'a GhRelease> {
    releases
        .iter()
        .filter(|r| !r.draft && !r.prerelease && r.tag_name.starts_with(prefix))
        // ISO 8601 times in UTC sort as text.
        .max_by(|a, b| a.published_at.cmp(&b.published_at))
}

#[derive(Debug, Clone, Deserialize)]
pub struct GhAsset {
    pub name: String,
    pub size: u64,
    pub browser_download_url: String,
    #[serde(default)]
    pub digest: Option<String>,
}

/// `"sha256:<64 hex digits>"` → the hex digits, lowercase.
pub fn parse_digest(digest: &str) -> Option<String> {
    let hex = digest.strip_prefix("sha256:")?;
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| hex.to_ascii_lowercase())
}

impl GhRelease {
    pub fn to_release(&self, asset_name: &str) -> Release {
        let asset = self
            .assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(asset_name))
            .map(|a| Asset {
                name: a.name.clone(),
                size: a.size,
                download_url: a.browser_download_url.clone(),
                sha256: a.digest.as_deref().and_then(parse_digest),
            });
        Release {
            tag: self.tag_name.clone(),
            published_at: self.published_at.clone(),
            prerelease: self.prerelease,
            html_url: self.html_url.clone(),
            asset,
            pro: false,
        }
    }
}

/// The release among `releases` that published a file with this SHA-256, if any: how the hub
/// tells which version a copy the user already had is.
pub fn identify<'a>(releases: &'a [GhRelease], sha256: &str) -> Option<&'a GhRelease> {
    releases.iter().find(|r| {
        r.assets
            .iter()
            .any(|a| a.digest.as_deref().and_then(parse_digest).as_deref() == Some(sha256))
    })
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum FetchError {
    #[error("No release has been published yet.")]
    NotFound,
    #[error("GitHub is turning away too many requests from this network; try again later.")]
    RateLimited,
    #[error("Could not reach GitHub. Check the internet connection.")]
    Network,
    #[error("GitHub answered with an error (HTTP {0}).")]
    Status(u16),
    #[error("GitHub's answer could not be read: {0}")]
    Parse(String),
}

/// A value, and whether it came from the cache because GitHub could not be asked.
pub struct Fetched<T> {
    pub value: T,
    pub stale: bool,
}

#[derive(Serialize, Deserialize)]
struct CacheEntry {
    etag: Option<String>,
    body: Value,
}

pub struct Github {
    client: reqwest::Client,
    cache_dir: PathBuf,
}

impl Github {
    pub fn new(client: reqwest::Client, cache_dir: PathBuf) -> Self {
        Self { client, cache_dir }
    }

    /// The release the catalog says to install for this app, with this system's program picked
    /// out of it.
    pub async fn release(&self, app: &AppEntry) -> Result<Fetched<Release>, FetchError> {
        let repo = &app.release.repo;
        let api = api();
        let (url, key) = match &app.release.pick {
            Pick::Prefix { prefix } => {
                let list = self.list(repo).await?;
                let releases: Vec<GhRelease> = serde_json::from_value(list.value)
                    .map_err(|e| FetchError::Parse(e.to_string()))?;
                let gh = newest_with_prefix(&releases, prefix).ok_or(FetchError::NotFound)?;
                return Ok(Fetched { value: gh.to_release(app.asset().unwrap_or_default()), stale: list.stale });
            }
            Pick::Named(_) => (format!("{api}/repos/{repo}/releases/latest"), format!("release-{}", app.id)),
            Pick::Tag { tag } => {
                (format!("{api}/repos/{repo}/releases/tags/{tag}"), format!("release-{}", app.id))
            }
        };
        let got = self.get_cached(&url, &key).await?;
        let gh: GhRelease =
            serde_json::from_value(got.value).map_err(|e| FetchError::Parse(e.to_string()))?;
        Ok(Fetched { value: gh.to_release(app.asset().unwrap_or_default()), stale: got.stale })
    }

    /// Up to the 100 newest releases of the app's repository.
    pub async fn all_releases(&self, app: &AppEntry) -> Result<Vec<GhRelease>, FetchError> {
        let got = self.list(&app.release.repo).await?;
        serde_json::from_value(got.value).map_err(|e| FetchError::Parse(e.to_string()))
    }

    /// The release list of a repository, cached once for all the apps released there.
    async fn list(&self, repo: &str) -> Result<Fetched<Value>, FetchError> {
        let url = format!("{}/repos/{repo}/releases?per_page=100", api());
        self.get_cached(&url, &format!("releases-{}", repo.replace('/', "--"))).await
    }

    async fn get_cached(&self, url: &str, key: &str) -> Result<Fetched<Value>, FetchError> {
        let path = self.cache_dir.join("github").join(format!("{key}.json"));
        let cached: Option<CacheEntry> = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        let use_cache = |err: FetchError, cached: Option<CacheEntry>| match cached {
            Some(c) => Ok(Fetched { value: c.body, stale: true }),
            None => Err(err),
        };

        let mut request = self
            .client
            .get(url)
            .timeout(Duration::from_secs(20))
            .header(ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(etag) = cached.as_ref().and_then(|c| c.etag.as_deref()) {
            request = request.header(IF_NONE_MATCH, etag);
        }
        let response = match request.send().await {
            Ok(r) => r,
            Err(_) => return use_cache(FetchError::Network, cached),
        };
        match response.status() {
            StatusCode::NOT_MODIFIED => {
                return match cached {
                    Some(c) => Ok(Fetched { value: c.body, stale: false }),
                    None => Err(FetchError::Status(304)),
                }
            }
            StatusCode::NOT_FOUND => {
                let _ = std::fs::remove_file(&path);
                return Err(FetchError::NotFound);
            }
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
                return use_cache(FetchError::RateLimited, cached)
            }
            s if !s.is_success() => return use_cache(FetchError::Status(s.as_u16()), cached),
            _ => {}
        }
        let etag = response
            .headers()
            .get(ETAG)
            .and_then(|v| v.to_str().ok())
            .map(String::from);
        let body: Value = match response.json().await {
            Ok(v) => v,
            Err(e) => return use_cache(FetchError::Parse(e.to_string()), cached),
        };
        let entry = CacheEntry { etag, body };
        if let Ok(bytes) = serde_json::to_vec(&entry) {
            let _ = fsutil::write_atomic(&path, &bytes);
        }
        Ok(Fetched { value: entry.body, stale: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEX: &str = "191ade2c5482122f44c2497236c4757631c88bddce3d91a7eaac5410b529d8a5";

    fn sample() -> GhRelease {
        serde_json::from_value(serde_json::json!({
            "tag_name": "v0.2.0",
            "published_at": "2026-12-07T06:57:01Z",
            "prerelease": false,
            "html_url": "https://github.com/ryukinouu/PSP-Projector/releases/tag/v0.2.0",
            "assets": [
                { "name": "PSP-Projector.exe", "size": 487936,
                  "browser_download_url": "https://example.invalid/PSP-Projector.exe",
                  "digest": format!("sha256:{}", HEX.to_uppercase()) },
                { "name": "psp-projector.prx", "size": 25202,
                  "browser_download_url": "https://example.invalid/psp-projector.prx" }
            ],
            "unrelated": true
        }))
        .unwrap()
    }

    #[test]
    fn digests() {
        assert_eq!(parse_digest(&format!("sha256:{HEX}")).as_deref(), Some(HEX));
        assert_eq!(parse_digest(&format!("sha256:{}", HEX.to_uppercase())).as_deref(), Some(HEX));
        assert_eq!(parse_digest(HEX), None);
        assert_eq!(parse_digest("sha256:abc"), None);
        assert_eq!(parse_digest(&format!("sha512:{HEX}")), None);
    }

    #[test]
    fn picks_the_catalog_asset() {
        let r = sample().to_release("psp-projector.EXE");
        let asset = r.asset.unwrap();
        assert_eq!(asset.name, "PSP-Projector.exe");
        assert_eq!(asset.sha256.as_deref(), Some(HEX));
        assert_eq!(r.tag, "v0.2.0");
        assert!(sample().to_release("Missing.exe").asset.is_none());
        let prx = sample().to_release("psp-projector.prx").asset.unwrap();
        assert_eq!(prx.sha256, None);
    }

    fn tagged(tag: &str, published: &str, prerelease: bool, draft: bool) -> GhRelease {
        GhRelease {
            tag_name: tag.into(),
            published_at: Some(published.into()),
            prerelease,
            draft,
            html_url: String::new(),
            assets: vec![],
        }
    }

    #[test]
    fn newest_release_by_prefix() {
        let list = vec![
            tagged("read-latest", "2026-12-09T00:00:00Z", true, false),
            tagged("project-v0.1.0", "2026-12-06T04:42:26Z", false, false),
            tagged("project-v0.3.0", "2026-12-10T00:00:00Z", false, true), // draft
            tagged("project-v0.2.0", "2026-12-07T06:57:01Z", false, false),
            tagged("project-v0.4.0-rc1", "2026-12-11T00:00:00Z", true, false),
            tagged("projectx-v9", "2026-12-12T00:00:00Z", false, false),
        ];
        let pick = |p: &str| newest_with_prefix(&list, p).map(|r| r.tag_name.as_str());
        assert_eq!(pick("project-"), Some("project-v0.2.0"));
        assert_eq!(pick("connect-"), None);
        // Pre-releases are only reached through a fixed tag.
        assert_eq!(pick("read-"), None);
    }

    #[test]
    fn identifies_a_copy_by_its_hash() {
        let list = vec![sample()];
        assert_eq!(identify(&list, HEX).map(|r| r.tag_name.as_str()), Some("v0.2.0"));
        assert!(identify(&list, &"0".repeat(64)).is_none());
    }
}
