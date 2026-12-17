//! The apps' Pro versions.
//!
//! An app with Pro features has two builds: the one everyone downloads from GitHub, and a Pro
//! build that holds the Pro features. The Pro builds are handed out by the licence service to
//! hubs that show it their entitlement: it says which Pro versions there are
//! (`POST /v1/pro/releases`) and, at the moment one is installed, where to download it
//! (`POST /v1/pro/download`), an address that works for a few minutes. Both builds have the same
//! program name, version numbers and release tags, so one takes the other's place.
//!
//! The catalog marks an app that has a Pro version (`release.pro_build`). Everything here is
//! asked only while Pro is on.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::Value;

use crate::entitlement::Sealed;
use crate::platform::Os;
use crate::releases::Asset;

/// How long the list of Pro versions is used before the service is asked again: one look at
/// all the apps asks once.
pub const LIST_AGE: Duration = Duration::from_secs(60);

/// Why a Pro version could not be found or fetched, in words for the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VersionsError {
    #[error("The licence service did not accept Pro on this PC, so the Pro version could not be fetched. Check Pro on its page.")]
    NotEntitled,
    #[error("Could not reach the licence service to get the Pro version. Check the internet connection.")]
    NoConnection,
    #[error("The licence service could not get to the Pro versions just now. Try again in a few minutes.")]
    Unreachable,
    #[error("The licence service is not working right now. Try again later.")]
    Service,
    #[error("The Pro version is not out for this system.")]
    NoRelease,
}

/// A Pro version as the service names it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProRelease {
    pub tag: String,
    #[serde(default)]
    pub published_at: Option<String>,
    /// `None` when the release has no program for this system.
    #[serde(default)]
    pub asset: Option<ProFile>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ProFile {
    pub name: String,
    pub size: u64,
    #[serde(default)]
    pub sha256: Option<String>,
}

#[derive(Deserialize)]
struct Listed {
    #[serde(default)]
    releases: HashMap<String, Value>,
}

#[derive(Deserialize)]
struct Download {
    name: String,
    size: u64,
    #[serde(default)]
    sha256: Option<String>,
    url: String,
}

struct Kept {
    at: Instant,
    /// The entitlement the list was asked with: another one asks again.
    signature: String,
    os: Os,
    releases: HashMap<String, ProRelease>,
}

pub struct ProVersions {
    service: String,
    http: reqwest::Client,
    kept: Mutex<Option<Kept>>,
}

impl ProVersions {
    pub fn new(http: reqwest::Client, service: &str) -> Self {
        Self { service: service.trim_end_matches('/').to_string(), http, kept: Mutex::new(None) }
    }

    /// Forgets the list that was read, so the next question goes to the service.
    pub fn forget(&self) {
        *self.kept.lock().unwrap() = None;
    }

    /// The newest Pro version of every app that has one out, by app id.
    pub async fn releases(&self, proof: &Sealed, os: Os) -> Result<HashMap<String, ProRelease>, VersionsError> {
        if let Some(kept) = self.kept.lock().unwrap().as_ref() {
            if kept.at.elapsed() < LIST_AGE && kept.signature == proof.signature && kept.os == os {
                return Ok(kept.releases.clone());
            }
        }
        let body = self.ask("/v1/pro/releases", serde_json::json!({ "entitlement": proof, "os": os.key() })).await?;
        let listed: Listed = serde_json::from_value(body).map_err(|_| VersionsError::Service)?;
        // Each release is read on its own: one this hub cannot read is left out, not fatal.
        let releases: HashMap<String, ProRelease> = listed
            .releases
            .into_iter()
            .filter_map(|(id, release)| Some((id, serde_json::from_value(release).ok()?)))
            .collect();
        *self.kept.lock().unwrap() =
            Some(Kept { at: Instant::now(), signature: proof.signature.clone(), os, releases: releases.clone() });
        Ok(releases)
    }

    /// Where the Pro version `tag` of an app is downloaded from in the next few minutes.
    pub async fn download(&self, proof: &Sealed, os: Os, app: &str, tag: &str) -> Result<Asset, VersionsError> {
        let body = self
            .ask("/v1/pro/download", serde_json::json!({ "entitlement": proof, "os": os.key(), "app": app, "tag": tag }))
            .await?;
        let found: Download = serde_json::from_value(body).map_err(|_| VersionsError::Service)?;
        if !(found.url.starts_with("https://") || (cfg!(debug_assertions) && found.url.starts_with("http://127.0.0.1"))) {
            return Err(VersionsError::Service);
        }
        Ok(Asset {
            name: found.name,
            size: found.size,
            download_url: found.url,
            sha256: found.sha256.filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())),
        })
    }

    async fn ask(&self, path: &str, body: Value) -> Result<Value, VersionsError> {
        if crate::pro::is_placeholder(&self.service) {
            return Err(VersionsError::Service);
        }
        let response = self
            .http
            .post(format!("{}{path}", self.service))
            .timeout(Duration::from_secs(20))
            .json(&body)
            .send()
            .await
            .map_err(|_| VersionsError::NoConnection)?;
        let status = response.status();
        let body: Value = response.json().await.map_err(|_| VersionsError::Service)?;
        if status.is_success() {
            return Ok(body);
        }
        Err(match (status.as_u16(), body.get("error").and_then(Value::as_str)) {
            (403, Some("not-entitled")) => VersionsError::NotEntitled,
            (404, Some("no-release")) => VersionsError::NoRelease,
            (502, Some("releases-unreachable")) => VersionsError::Unreachable,
            _ => VersionsError::Service,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// A service that answers each request in turn with the next of `answers` and keeps what
    /// it was sent.
    fn serve(answers: Vec<(u16, String)>) -> (String, std::sync::mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (said, heard) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for (status, body) in answers {
                let Ok((mut stream, _)) = listener.accept() else { return };
                let mut request = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    let n = stream.read(&mut buf).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    request.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&request);
                    if let Some(head) = text.find("\r\n\r\n") {
                        let length = text
                            .lines()
                            .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                            .unwrap_or(0);
                        if request.len() >= head + 4 + length {
                            break;
                        }
                    }
                }
                let _ = said.send(String::from_utf8_lossy(&request).into_owned());
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (url, heard)
    }

    fn proof(signature: &str) -> Sealed {
        Sealed { payload: "cGF5bG9hZA".into(), signature: signature.into() }
    }

    const HEX: &str = "191ade2c5482122f44c2497236c4757631c88bddce3d91a7eaac5410b529d8a5";

    #[tokio::test]
    async fn the_list_is_read_asked_once_a_minute_and_again_for_another_entitlement() {
        let list = serde_json::json!({ "releases": {
            "project": { "tag": "project-v1.1.0", "publishedAt": "2026-12-16T00:00:00Z",
                         "asset": { "name": "PSP-Projector.exe", "size": 600, "sha256": HEX } },
            "read": { "tag": "read-v2.1.0", "asset": null },
            "later": { "tag": 5 },
        }})
        .to_string();
        let (url, heard) = serve(vec![(200, list.clone()), (200, list)]);
        let versions = ProVersions::new(reqwest::Client::new(), &url);

        let got = versions.releases(&proof("one"), Os::Windows).await.unwrap();
        assert_eq!(got.len(), 2, "a release that cannot be read is left out");
        assert_eq!(got["project"].tag, "project-v1.1.0");
        assert_eq!(got["project"].asset.as_ref().unwrap().sha256.as_deref(), Some(HEX));
        assert_eq!(got["read"].asset, None);
        let sent = heard.recv().unwrap();
        assert!(sent.starts_with("POST /v1/pro/releases "), "{sent}");
        assert!(sent.contains(r#""os":"windows""#) && sent.contains(r#""signature":"one""#), "{sent}");

        // Asked again within the minute: answered from what was read.
        assert_eq!(versions.releases(&proof("one"), Os::Windows).await.unwrap(), got);
        assert!(heard.try_recv().is_err());
        // Another entitlement asks again.
        versions.releases(&proof("two"), Os::Windows).await.unwrap();
        assert!(heard.recv().unwrap().contains(r#""signature":"two""#));
    }

    #[tokio::test]
    async fn a_download_address_is_taken_only_if_it_is_one() {
        let good = serde_json::json!({ "tag": "project-v1.1.0", "name": "PSP-Projector.exe", "size": 600,
                                       "sha256": HEX, "url": "https://files.example/signed?x=1" });
        let odd = serde_json::json!({ "name": "PSP-Projector.exe", "size": 600, "sha256": "abc", "url": "ftp://x/y" });
        let (url, heard) = serve(vec![(200, good.to_string()), (200, odd.to_string())]);
        let versions = ProVersions::new(reqwest::Client::new(), &url);
        let asset = versions.download(&proof("one"), Os::Linux, "project", "project-v1.1.0").await.unwrap();
        assert_eq!(asset.download_url, "https://files.example/signed?x=1");
        assert_eq!((asset.name.as_str(), asset.size, asset.sha256.as_deref()), ("PSP-Projector.exe", 600, Some(HEX)));
        let sent = heard.recv().unwrap();
        assert!(sent.starts_with("POST /v1/pro/download "), "{sent}");
        assert!(sent.contains(r#""app":"project""#) && sent.contains(r#""tag":"project-v1.1.0""#) && sent.contains(r#""os":"linux""#));
        assert_eq!(versions.download(&proof("one"), Os::Linux, "project", "x").await, Err(VersionsError::Service));
    }

    #[tokio::test]
    async fn the_services_refusals_become_plain_errors() {
        let cases = [
            (403, r#"{"error":"not-entitled"}"#, VersionsError::NotEntitled),
            (404, r#"{"error":"no-release"}"#, VersionsError::NoRelease),
            (502, r#"{"error":"releases-unreachable"}"#, VersionsError::Unreachable),
            (500, r#"{"error":"misconfigured"}"#, VersionsError::Service),
            (429, r#"{"error":"too-many-requests"}"#, VersionsError::Service),
            (200, "not json", VersionsError::Service),
        ];
        for (status, body, expected) in cases {
            let (url, _heard) = serve(vec![(status, body.to_string())]);
            let versions = ProVersions::new(reqwest::Client::new(), &url);
            assert_eq!(versions.releases(&proof("one"), Os::Windows).await, Err(expected), "{status} {body}");
        }
        // Nobody there.
        let gone = ProVersions::new(reqwest::Client::new(), "http://127.0.0.1:9");
        assert_eq!(gone.releases(&proof("one"), Os::Windows).await, Err(VersionsError::NoConnection));
        // A placeholder address is never asked.
        let unset = ProVersions::new(reqwest::Client::new(), "https://licence.raven-suite.invalid");
        assert_eq!(unset.releases(&proof("one"), Os::Windows).await, Err(VersionsError::Service));
    }
}
