//! Raven Suite Pro on this PC: switching it on with a licence key, keeping the entitlement the
//! apps read, renewing it, and saying how things stand.
//!
//! Two files in the hub's settings folder (`%APPDATA%\Raven Suite` on Windows; paths.rs):
//! - `entitlement.json`: the signed entitlement (entitlement.rs, docs/entitlement.md). The apps
//!   read it; the hub replaces it at every renewal.
//! - `licence.json`: the licence key, which the hub needs to renew. The apps never read it.
//!
//! The licence service (`licence-service/` in this repository) checks the key with the store
//! and signs the entitlement. Nothing it sends is saved before its signature has been checked
//! with the public key built into the hub.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::entitlement::{self, Entitlement, Refusal, Sealed, Standing};
use crate::fsutil;
use crate::platform::Os;

/// Where the licence service is: licence-service/, deployed on Cloudflare. A test keeps Pro from
/// being opened (`available` in src/lib/pro.ts) while this is a placeholder (a name under
/// `.invalid`, which never resolves).
pub const SERVICE_URL: &str = "https://raven-suite-licence.raven-suite.workers.dev";

/// Where support tickets go: Raven, raven-bot/ in this repository, deployed on Cloudflare beside
/// the licence service (support.rs).
pub const SUPPORT_URL: &str = "https://raven-suite-support.raven-suite.workers.dev";

/// Debug builds can be pointed at another licence service with this, e.g. at
/// `tools/fake-licence.mjs`. Release builds ignore it.
pub const SERVICE_URL_VAR: &str = "RAVEN_SUITE_LICENCE_URL";

const DAY: u64 = 24 * 60 * 60;
/// The hub asks for a fresh entitlement once the one it has is this old. An entitlement lasts
/// 30 days, so Pro keeps working for about a month without a connection.
pub const RENEW_AFTER: u64 = 3 * DAY;
/// How old an entitlement that lacks a Pro feature of the catalog must be before it is renewed
/// for that alone.
pub const NEW_FEATURE_WAIT: u64 = 60 * 60;

const ENTITLEMENT_FILE: &str = "entitlement.json";
const LICENCE_FILE: &str = "licence.json";

pub(crate) fn service_url() -> String {
    #[cfg(debug_assertions)]
    if let Some(url) = std::env::var(SERVICE_URL_VAR).ok().filter(|u| !u.trim().is_empty()) {
        return url.trim().to_string();
    }
    SERVICE_URL.to_string()
}

/// True for an address that only stands in for the real one: its host is under `.invalid`.
pub fn is_placeholder(url: &str) -> bool {
    let host = url.split('/').nth(2).unwrap_or(url);
    host.split(':').next().unwrap_or(host).ends_with(".invalid")
}

/// Why Pro could not be switched on or renewed, in words for the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProError {
    #[error("Raven Suite Pro is not open yet.")]
    NotOpen,
    #[error("Enter your licence key first.")]
    NoKey,
    #[error("There is no licence key on this PC to check Pro with.")]
    NothingToRenew,
    #[error("That does not look like a licence key. Copy it from your receipt and try again.")]
    KeyFormat,
    #[error("That licence key is not one for Raven Suite Pro. Check it against your receipt and try again.")]
    InvalidKey,
    #[error("That purchase was refunded, so its licence key no longer switches Pro on.")]
    Refunded,
    #[error("Could not reach the licence service. Check the internet connection.")]
    NoConnection,
    #[error("The licence service is not working right now. Try again later.")]
    Service,
    #[error("The licence service could not reach Gumroad to check the key. Try again in a few minutes.")]
    StoreUnreachable,
    #[error("The licence service's answer was not signed with Raven Suite's key, so it was not used.")]
    Unverified,
    #[error("This version of Raven Suite cannot read the licence service's answer. Update Raven Suite and try again.")]
    Outdated,
    #[error("This PC's date and time look wrong, so Pro could not be switched on. Set them in {} and try again.", Os::current().settings_place())]
    Clock,
    #[error("{} did not give this PC's ID, which Pro is tied to.", Os::current().name())]
    NoDevice,
    #[error("Could not save Pro on this PC: {0}")]
    Save(String),
}

impl ProError {
    /// The same, for a renewal: a key that worked before and is now refused reads differently
    /// from a mistyped one.
    pub fn renewal_text(&self) -> String {
        match self {
            ProError::InvalidKey => {
                "The licence key on this PC is no longer accepted, so Pro will switch off here.".into()
            }
            ProError::Refunded => "The purchase was refunded, so Pro will switch off here.".into(),
            other => other.to_string(),
        }
    }
}

/// A licence key as typed or pasted, without the spaces around it. Keys are visible ASCII
/// (Gumroad's are four groups of eight hex digits); the licence service decides the rest.
pub fn clean_key(text: &str) -> Result<String, ProError> {
    let key = text.trim();
    if key.is_empty() {
        Err(ProError::NoKey)
    } else if key.len() > 128 || !key.bytes().all(|b| b.is_ascii_graphic()) {
        Err(ProError::KeyFormat)
    } else {
        Ok(key.to_string())
    }
}

/// Whether a `ravensuite://` link is the one that opens the Pro page: `ravensuite://activate`.
pub fn is_activation_link(url: &tauri::Url) -> bool {
    url.scheme() == "ravensuite" && url.host_str() == Some("activate") && matches!(url.path(), "" | "/")
}

/// The licence key an activation link carries (`ravensuite://activate?key=…`), if it has one
/// that can be shown and sent as it is. A link can come from any web page, so anything but
/// letters, digits and dashes is dropped, and the hub asks before it uses the key.
pub fn link_key(url: &tauri::Url) -> Option<String> {
    if !is_activation_link(url) {
        return None;
    }
    let key = url.query_pairs().find(|(name, _)| name == "key")?.1.trim().to_string();
    let plain = !key.is_empty()
        && key.len() <= 128
        && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    plain.then_some(key)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProStatus {
    /// No entitlement on this PC.
    None,
    Active,
    /// The entitlement ran out: it was not renewed for 30 days.
    Expired,
    /// The entitlement here was made for another PC.
    OtherDevice,
    /// The entitlement was made after what this PC's clock says now, so the clock is wrong.
    Clock,
    /// The file is damaged, or not signed by the licence service.
    Unreadable,
}

/// Pro as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProView {
    pub status: ProStatus,
    /// The Pro features unlocked on this PC now (the catalog's `pro[].id`); empty unless
    /// `status` is `active`.
    pub features: Vec<String>,
    /// When the entitlement was last renewed and when it runs out (Unix seconds), if there is
    /// one that could be read.
    pub issued: Option<u64>,
    pub expires: Option<u64>,
    /// Whether a licence key is stored on this PC, which renewing needs.
    pub has_key: bool,
    /// The last characters of that key, to tell keys apart.
    pub key_hint: Option<String>,
    /// Why the last renewal did not work.
    pub renew_error: Option<String>,
}

impl ProView {
    pub fn none() -> Self {
        Self {
            status: ProStatus::None,
            features: Vec::new(),
            issued: None,
            expires: None,
            has_key: false,
            key_hint: None,
            renew_error: None,
        }
    }
}

/// `licence.json`.
#[derive(Serialize, Deserialize)]
struct Licence {
    key: String,
}

#[derive(Default)]
struct State {
    /// The licence key stored on this PC.
    key: Option<String>,
    /// What `entitlement.json` holds: nothing, an entitlement, or something that cannot be read.
    held: Option<Result<Entitlement, Refusal>>,
    /// The entitlement as it is stored, when it could be read: what the licence service is
    /// shown for the apps' Pro versions.
    sealed: Option<Sealed>,
    renew_error: Option<ProError>,
}

pub struct Pro {
    dir: PathBuf,
    service: String,
    public_key: [u8; 32],
    device: Option<String>,
    http: reqwest::Client,
    /// One exchange with the licence service, or one removal, at a time.
    turn: tokio::sync::Mutex<()>,
    state: Mutex<State>,
}

impl Pro {
    /// Pro as it is on this PC: the hub's own folder, the licence service, the built-in key.
    pub fn new(http: reqwest::Client) -> Self {
        Self::assemble(
            crate::paths::roaming_dir(),
            service_url(),
            entitlement::PUBLIC_KEY,
            entitlement::device_id(),
            http,
        )
    }

    /// For the tests only, which run a licence service of their own with its own key pair.
    /// This is the one way to make the hub trust another key, and release builds do not have it.
    #[cfg(test)]
    pub fn for_tests(dir: PathBuf, service: &str, public_key: [u8; 32], device: &str) -> Self {
        Self::assemble(dir, service.to_string(), public_key, Some(device.to_string()), reqwest::Client::new())
    }

    fn assemble(
        dir: PathBuf,
        service: String,
        public_key: [u8; 32],
        device: Option<String>,
        http: reqwest::Client,
    ) -> Self {
        let state = load(&dir, &public_key);
        Self {
            dir,
            service: service.trim_end_matches('/').to_string(),
            public_key,
            device,
            http,
            turn: tokio::sync::Mutex::new(()),
            state: Mutex::new(state),
        }
    }

    fn standing(&self, entitlement: &Entitlement, now: u64) -> Standing {
        match &self.device {
            Some(device) => entitlement.standing(device, now),
            None => Standing::OtherDevice,
        }
    }

    /// How Pro stands on this PC at `now` (Unix seconds).
    pub fn view(&self, now: u64) -> ProView {
        let state = self.state.lock().unwrap();
        let (status, entitlement) = match &state.held {
            None => (ProStatus::None, None),
            Some(Err(_)) => (ProStatus::Unreadable, None),
            Some(Ok(e)) => {
                let status = match self.standing(e, now) {
                    Standing::Valid => ProStatus::Active,
                    Standing::OtherDevice => ProStatus::OtherDevice,
                    Standing::Expired => ProStatus::Expired,
                    Standing::NotYetValid => ProStatus::Clock,
                };
                (status, Some(e))
            }
        };
        ProView {
            status,
            features: match (status, entitlement) {
                (ProStatus::Active, Some(e)) => e.features.clone(),
                _ => Vec::new(),
            },
            issued: entitlement.map(|e| e.issued),
            expires: entitlement.map(|e| e.expires),
            has_key: state.key.is_some(),
            key_hint: state.key.as_deref().and_then(key_hint),
            renew_error: state.renew_error.as_ref().map(ProError::renewal_text),
        }
    }

    /// The entitlement as the service signed it, while Pro is on at `now`: the proof the
    /// licence service asks for before it hands out an app's Pro version (proversions.rs).
    pub fn proof(&self, now: u64) -> Option<Sealed> {
        let state = self.state.lock().unwrap();
        match &state.held {
            Some(Ok(e)) if self.standing(e, now) == Standing::Valid => state.sealed.clone(),
            _ => None,
        }
    }

    /// Switches Pro on with a licence key: the service checks the key and answers with an
    /// entitlement for this PC, which is verified and then saved together with the key.
    pub async fn activate(&self, key: &str, now: u64) -> Result<(), ProError> {
        let key = clean_key(key)?;
        let _turn = self.turn.lock().await;
        let sealed = self.ask(&key).await?;
        let entitlement = self.accept(&sealed, now)?;
        self.keep(&sealed, Some(&key)).await?;
        let mut state = self.state.lock().unwrap();
        state.key = Some(key);
        state.held = Some(Ok(entitlement));
        state.sealed = Some(sealed);
        state.renew_error = None;
        Ok(())
    }

    /// Asks the service for a fresh entitlement with the stored key. When that fails, the
    /// entitlement already here stays as it is, good until its own last day.
    pub async fn renew(&self, now: u64) -> Result<(), ProError> {
        let _turn = self.turn.lock().await;
        let key = self.state.lock().unwrap().key.clone().ok_or(ProError::NothingToRenew)?;
        let renewed: Result<(Entitlement, Sealed), ProError> = async {
            let sealed = self.ask(&key).await?;
            let entitlement = self.accept(&sealed, now)?;
            self.keep(&sealed, None).await?;
            Ok((entitlement, sealed))
        }
        .await;
        let mut state = self.state.lock().unwrap();
        match renewed {
            Ok((entitlement, sealed)) => {
                state.held = Some(Ok(entitlement));
                state.sealed = Some(sealed);
                state.renew_error = None;
                Ok(())
            }
            Err(e) => {
                state.renew_error = Some(e.clone());
                Err(e)
            }
        }
    }

    /// Whether it is time to renew: there is a key, and the entitlement is more than three
    /// days old or does not count on this PC (expired, damaged, missing, made for another PC),
    /// or it lacks one of `features` (the catalog's Pro features: a new one reaches supporters
    /// at once) and is more than an hour old (so a service that does not list it yet is not
    /// asked again and again).
    pub fn renewal_due(&self, now: u64, features: &[String]) -> bool {
        if is_placeholder(&self.service) {
            return false;
        }
        let state = self.state.lock().unwrap();
        if state.key.is_none() {
            return false;
        }
        match &state.held {
            Some(Ok(e)) if self.standing(e, now) == Standing::Valid => {
                let age = now.saturating_sub(e.issued);
                age > RENEW_AFTER || (age > NEW_FEATURE_WAIT && features.iter().any(|f| !e.unlocks(f)))
            }
            _ => true,
        }
    }

    /// Renews if it is time to. `None` when it was not.
    pub async fn renew_if_due(&self, now: u64, features: &[String]) -> Option<Result<(), ProError>> {
        if !self.renewal_due(now, features) {
            return None;
        }
        Some(self.renew(now).await)
    }

    /// Takes Pro off this PC: the entitlement and the licence key are deleted. The purchase is
    /// untouched, and the same key switches Pro on again.
    pub async fn remove(&self) -> Result<(), ProError> {
        let _turn = self.turn.lock().await;
        for file in [ENTITLEMENT_FILE, LICENCE_FILE] {
            match std::fs::remove_file(self.dir.join(file)) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(ProError::Save(e.to_string())),
            }
        }
        *self.state.lock().unwrap() = State::default();
        Ok(())
    }

    /// Sends the key and this PC's device ID to the service and returns the entitlement it
    /// answers with, unchecked.
    async fn ask(&self, key: &str) -> Result<Sealed, ProError> {
        if is_placeholder(&self.service) {
            return Err(ProError::NotOpen);
        }
        let device = self.device.as_deref().ok_or(ProError::NoDevice)?;
        let response = self
            .http
            .post(format!("{}/v1/activate", self.service))
            .timeout(Duration::from_secs(20))
            .json(&serde_json::json!({ "key": key, "device": device }))
            .send()
            .await
            .map_err(|_| ProError::NoConnection)?;
        let status = response.status();
        let body: Value = response.json().await.map_err(|_| ProError::Service)?;
        if status.is_success() {
            let sealed = body.get("entitlement").cloned().unwrap_or(Value::Null);
            return serde_json::from_value(sealed).map_err(|_| ProError::Service);
        }
        Err(match (status.as_u16(), body.get("error").and_then(Value::as_str)) {
            (403, Some("invalid-key")) => ProError::InvalidKey,
            (403, Some("refunded")) => ProError::Refunded,
            (502, Some("store-unreachable")) => ProError::StoreUnreachable,
            _ => ProError::Service,
        })
    }

    /// Checks an entitlement the service sent, by the rules the apps use: signed with the
    /// built-in key, for this PC, and good now.
    fn accept(&self, sealed: &Sealed, now: u64) -> Result<Entitlement, ProError> {
        let entitlement = entitlement::open(sealed, &self.public_key).map_err(|refusal| match refusal {
            Refusal::Signature => ProError::Unverified,
            Refusal::Version => ProError::Outdated,
            Refusal::Unreadable => ProError::Service,
        })?;
        match self.standing(&entitlement, now) {
            Standing::Valid => Ok(entitlement),
            // The service only ever answers for the device it was asked about.
            Standing::OtherDevice => Err(ProError::Service),
            // A fresh entitlement that looks expired, or made in the future: this PC's clock.
            Standing::Expired | Standing::NotYetValid => Err(ProError::Clock),
        }
    }

    /// Saves a verified entitlement, and the key when it is new. The key goes first: should
    /// the second write fail, the next renewal still has what it needs to put things right.
    async fn keep(&self, sealed: &Sealed, key: Option<&str>) -> Result<(), ProError> {
        let failed = |e: std::io::Error| ProError::Save(e.to_string());
        if let Some(key) = key {
            let licence = Licence { key: key.to_string() };
            let json = serde_json::to_vec_pretty(&licence).map_err(|e| ProError::Save(e.to_string()))?;
            write_patiently(&self.dir.join(LICENCE_FILE), &json).await.map_err(failed)?;
        }
        let json = serde_json::to_vec_pretty(sealed).map_err(|e| ProError::Save(e.to_string()))?;
        write_patiently(&self.dir.join(ENTITLEMENT_FILE), &json).await.map_err(failed)
    }
}

/// The last four characters of a key that is long enough to show them without giving it away.
fn key_hint(key: &str) -> Option<String> {
    (key.len() >= 12).then(|| key[key.len() - 4..].to_string())
}

/// Writes a file atomically, trying for a second: Windows does not let a file be replaced at
/// the moment another program (an app checking for Pro) has it open. (macOS and Linux do.)
async fn write_patiently(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        match fsutil::write_atomic(path, bytes) {
            Ok(()) => return Ok(()),
            Err(e) if tries == 10 => return Err(e),
            Err(_) => {
                tries += 1;
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
    }
}

/// Reads the two files as they are on disk.
fn load(dir: &Path, public_key: &[u8; 32]) -> State {
    let key = std::fs::read(dir.join(LICENCE_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Licence>(&bytes).ok())
        .and_then(|licence| clean_key(&licence.key).ok());
    let mut sealed = None;
    let held = match std::fs::read(dir.join(ENTITLEMENT_FILE)) {
        Ok(bytes) => Some(serde_json::from_slice::<Sealed>(&bytes).map_err(|_| Refusal::Unreadable).and_then(
            |read| {
                let entitlement = entitlement::open(&read, public_key)?;
                sealed = Some(read);
                Ok(entitlement)
            },
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => Some(Err(Refusal::Unreadable)),
    };
    State { key, held, sealed, renew_error: None }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::process::{Child, Command, Stdio};

    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;

    use super::*;
    use crate::entitlement::testing::{public_key, sealed_for, DEVICE};

    /// 2026-12-09 12:00 UTC.
    const T0: u64 = 1_796_817_600;
    const OTHER_PC: &str = "ffffffffffffffffffffffffffffffff";

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("raven-pro-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(dir: &Path, sealed: &Sealed, key: Option<&str>) {
        std::fs::write(dir.join(ENTITLEMENT_FILE), serde_json::to_vec(sealed).unwrap()).unwrap();
        if let Some(key) = key {
            std::fs::write(dir.join(LICENCE_FILE), format!(r#"{{ "key": "{key}" }}"#)).unwrap();
        }
    }

    /// A hub that trusts the tests' key pair and has no service to talk to.
    fn offline(dir: &Path) -> Pro {
        Pro::for_tests(dir.to_path_buf(), "http://127.0.0.1:9", public_key(), DEVICE)
    }

    #[test]
    fn pro_is_not_opened_while_the_service_is_a_placeholder() {
        assert!(is_placeholder("https://licence-service.invalid"));
        assert!(is_placeholder("https://licence-service.invalid/"));
        assert!(is_placeholder("https://anything.invalid:8443/v1"));
        assert!(!is_placeholder("https://licence.raven-suite.com"));
        assert!(!is_placeholder("http://127.0.0.1:4720"));
        assert!(!is_placeholder("https://example.com/not.invalid"));

        // src/lib/pro.ts switches Pro on in the window. It must stay off until SERVICE_URL is
        // the deployed service's address.
        let switch = include_str!("../../src/lib/pro.ts")
            .lines()
            .find_map(|line| line.trim().strip_prefix("available:"))
            .map(|value| value.trim().trim_end_matches(','))
            .expect("src/lib/pro.ts sets `available`");
        match switch {
            "false" => {}
            "true" => assert!(
                !is_placeholder(SERVICE_URL),
                "src/lib/pro.ts opens Pro, but SERVICE_URL in pro.rs is still the placeholder: \
                 deploy licence-service and put its address there first"
            ),
            other => panic!("`available` in src/lib/pro.ts is {other}, not true or false"),
        }
        assert!(SERVICE_URL.starts_with("https://"), "the licence service is reached over HTTPS");
    }

    #[test]
    fn keys_are_cleaned_and_checked() {
        assert_eq!(clean_key("  38B1460A-0FFDE22E-AE7E5B5A-2F13B0F7\r\n").unwrap(), "38B1460A-0FFDE22E-AE7E5B5A-2F13B0F7");
        assert_eq!(clean_key(""), Err(ProError::NoKey));
        assert_eq!(clean_key("   "), Err(ProError::NoKey));
        assert_eq!(clean_key("two words"), Err(ProError::KeyFormat));
        assert_eq!(clean_key("clé"), Err(ProError::KeyFormat));
        assert_eq!(clean_key(&"k".repeat(129)), Err(ProError::KeyFormat));
        assert_eq!(key_hint("38B1460A-0FFDE22E-AE7E5B5A-2F13B0F7").as_deref(), Some("B0F7"));
        assert_eq!(key_hint("short"), None);
    }

    #[test]
    fn activation_links() {
        let link = |text: &str| tauri::Url::parse(text).unwrap();
        let key = "38B1460A-0FFDE22E-AE7E5B5A-2F13B0F7";
        assert_eq!(link_key(&link(&format!("ravensuite://activate?key={key}"))).as_deref(), Some(key));
        // Browsers may add a slash, and other parameters may ride along.
        assert_eq!(link_key(&link(&format!("ravensuite://activate/?from=receipt&key={key}"))).as_deref(), Some(key));
        assert_eq!(link_key(&link("ravensuite://activate?key=%20abc-123%20")).as_deref(), Some("abc-123"));

        // A link without a usable key still opens the Pro page; its key is not used.
        for text in [
            "ravensuite://activate",
            "ravensuite://activate?key=",
            "ravensuite://activate?key=two%20words",
            "ravensuite://activate?key=%3Cscript%3E",
            "ravensuite://activate?key=a%0Ab",
        ] {
            assert!(is_activation_link(&link(text)), "{text}");
            assert_eq!(link_key(&link(text)), None, "{text}");
        }
        let long = format!("ravensuite://activate?key={}", "k".repeat(129));
        assert_eq!(link_key(&link(&long)), None);

        // Anything else is not an activation link.
        for text in [
            "ravensuite://launch?key=abc",
            "ravensuite://activate/now?key=abc",
            "https://activate?key=abc",
            "other://activate?key=abc",
        ] {
            assert!(!is_activation_link(&link(text)), "{text}");
            assert_eq!(link_key(&link(text)), None, "{text}");
        }
    }

    #[test]
    fn nothing_on_disk_is_no_pro() {
        let dir = scratch("none");
        let pro = offline(&dir);
        assert_eq!(pro.view(T0), ProView::none());
        assert!(!pro.renewal_due(T0, &[]));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reads_how_pro_stands_from_the_files() {
        let dir = scratch("states");
        let key = "38B1460A-0FFDE22E-AE7E5B5A-2F13B0F7";
        put(&dir, &sealed_for(DEVICE, T0), Some(key));

        let view = offline(&dir).view(T0 + DAY);
        assert_eq!(view.status, ProStatus::Active);
        assert_eq!(view.features, ["project.upscaling", "project.frame-generation", "read.catalogs"]);
        assert_eq!((view.issued, view.expires), (Some(T0), Some(T0 + 30 * DAY)));
        assert!(view.has_key);
        assert_eq!(view.key_hint.as_deref(), Some("B0F7"));
        assert_eq!(view.renew_error, None);

        // The same files, a month later.
        let view = offline(&dir).view(T0 + 30 * DAY);
        assert_eq!(view.status, ProStatus::Expired);
        assert!(view.features.is_empty(), "an expired entitlement unlocks nothing");
        assert_eq!((view.issued, view.expires), (Some(T0), Some(T0 + 30 * DAY)));

        // The same files on another PC.
        let elsewhere = Pro::for_tests(dir.clone(), "http://127.0.0.1:9", public_key(), OTHER_PC);
        let view = elsewhere.view(T0 + DAY);
        assert_eq!(view.status, ProStatus::OtherDevice);
        assert!(view.features.is_empty());

        // A PC whose clock is more than a day behind the entitlement's date.
        let view = offline(&dir).view(T0 - 2 * DAY);
        assert_eq!(view.status, ProStatus::Clock);
        assert!(view.features.is_empty());

        // A hub that trusts another key (the real one) does not accept the tests' signature.
        let real = Pro::for_tests(dir.clone(), "http://127.0.0.1:9", entitlement::PUBLIC_KEY, DEVICE);
        assert_eq!(real.view(T0 + DAY).status, ProStatus::Unreadable);

        // A damaged file.
        std::fs::write(dir.join(ENTITLEMENT_FILE), b"{ not json").unwrap();
        let view = offline(&dir).view(T0 + DAY);
        assert_eq!(view.status, ProStatus::Unreadable);
        assert!(view.features.is_empty() && view.issued.is_none());
        assert_eq!(view.key_hint.as_deref(), Some("B0F7"), "the key is still there to renew with");

        // An entitlement without the key: it counts, and cannot be renewed.
        put(&dir, &sealed_for(DEVICE, T0), None);
        std::fs::remove_file(dir.join(LICENCE_FILE)).unwrap();
        let view = offline(&dir).view(T0 + DAY);
        assert_eq!((view.status, view.has_key, view.key_hint), (ProStatus::Active, false, None));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn renewal_is_due_after_three_days_when_the_entitlement_does_not_count_or_lacks_a_feature() {
        let dir = scratch("due");
        let key = "38B1460A-0FFDE22E-AE7E5B5A-2F13B0F7";

        // Without a key there is nothing to renew with.
        put(&dir, &sealed_for(DEVICE, T0), None);
        assert!(!offline(&dir).renewal_due(T0 + 10 * DAY, &[]));

        put(&dir, &sealed_for(DEVICE, T0), Some(key));
        let pro = offline(&dir);
        assert!(!pro.renewal_due(T0, &[]));
        assert!(!pro.renewal_due(T0 + RENEW_AFTER, &[]));
        assert!(pro.renewal_due(T0 + RENEW_AFTER + 1, &[]));
        assert!(pro.renewal_due(T0 + 31 * DAY, &[]), "expired");
        assert!(pro.renewal_due(T0 - 2 * DAY, &[]), "the clock is wrong: a fresh one may still work");
        let elsewhere = Pro::for_tests(dir.clone(), "http://127.0.0.1:9", public_key(), OTHER_PC);
        assert!(elsewhere.renewal_due(T0, &[]), "made for another PC");

        std::fs::write(dir.join(ENTITLEMENT_FILE), b"damaged").unwrap();
        assert!(offline(&dir).renewal_due(T0, &[]));
        std::fs::remove_file(dir.join(ENTITLEMENT_FILE)).unwrap();
        assert!(offline(&dir).renewal_due(T0, &[]), "a key without an entitlement");

        // The placeholder address is never tried.
        put(&dir, &sealed_for(DEVICE, T0), Some(key));
        let closed = Pro::for_tests(dir.clone(), SERVICE_URL_PLACEHOLDER, public_key(), DEVICE);
        assert!(!closed.renewal_due(T0 + 10 * DAY, &[]));

        // A Pro feature the entitlement lacks (one the catalog lists since) is reason to renew
        // once the entitlement is more than an hour old; one it has is not.
        put(&dir, &sealed_for(DEVICE, T0), Some(key));
        let pro = offline(&dir);
        let new = ["read.catalogs".to_string(), "control.downscaling".to_string()];
        let known = ["read.catalogs".to_string()];
        assert!(!pro.renewal_due(T0 + NEW_FEATURE_WAIT, &new));
        assert!(pro.renewal_due(T0 + NEW_FEATURE_WAIT + 1, &new));
        assert!(!pro.renewal_due(T0 + NEW_FEATURE_WAIT + 1, &known));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    const SERVICE_URL_PLACEHOLDER: &str = "https://licence-service.invalid";

    #[tokio::test]
    async fn the_placeholder_service_is_never_asked() {
        let dir = scratch("closed");
        let pro = Pro::for_tests(dir.clone(), SERVICE_URL_PLACEHOLDER, public_key(), DEVICE);
        assert_eq!(pro.activate("38B1460A-0FFDE22E-AE7E5B5A-2F13B0F7", T0).await, Err(ProError::NotOpen));
        assert_eq!(pro.activate("  ", T0).await, Err(ProError::NoKey));
        assert_eq!(pro.renew(T0).await, Err(ProError::NothingToRenew));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "nothing was saved");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Answers one request with this status and body, on a local port.
    fn answer_once(status: u16, body: String) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut length = 0;
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 2 {
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                line.clear();
            }
            let mut sent = vec![0; length];
            reader.read_exact(&mut sent).unwrap();
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body.as_bytes());
        });
        url
    }

    fn entitlement_answer(sealed: &Sealed) -> String {
        serde_json::json!({ "entitlement": sealed }).to_string()
    }

    #[tokio::test]
    async fn the_services_answers_become_plain_errors_and_nothing_is_saved() {
        let key = "38B1460A-0FFDE22E-AE7E5B5A-2F13B0F7";
        let error = |code: &str| format!(r#"{{ "error": "{code}" }}"#);
        let signed_elsewhere = {
            // Signed, but with a key the hub does not trust.
            let mut sealed = sealed_for(DEVICE, T0);
            let mut signature = URL_SAFE_NO_PAD.decode(&sealed.signature).unwrap();
            signature[0] ^= 1;
            sealed.signature = URL_SAFE_NO_PAD.encode(signature);
            sealed
        };
        let cases: Vec<(u16, String, ProError)> = vec![
            (403, error("invalid-key"), ProError::InvalidKey),
            (403, error("refunded"), ProError::Refunded),
            (502, error("store-unreachable"), ProError::StoreUnreachable),
            (400, error("bad-request"), ProError::Service),
            (500, error("misconfigured"), ProError::Service),
            (503, "<html>down</html>".into(), ProError::Service),
            (200, "{}".into(), ProError::Service),
            (200, r#"{ "entitlement": { "payload": 1 } }"#.into(), ProError::Service),
            (200, entitlement_answer(&signed_elsewhere), ProError::Unverified),
            (200, entitlement_answer(&sealed_for(OTHER_PC, T0)), ProError::Service),
            (200, entitlement_answer(&sealed_for(DEVICE, T0 - 31 * DAY)), ProError::Clock),
            (200, entitlement_answer(&sealed_for(DEVICE, T0 + 2 * DAY)), ProError::Clock),
            (
                200,
                entitlement_answer(&crate::entitlement::testing::seal(r#"{"v":2,"device":"x"}"#)),
                ProError::Outdated,
            ),
        ];
        for (status, body, expected) in cases {
            let dir = scratch("answers");
            let pro = Pro::for_tests(dir.clone(), &answer_once(status, body.clone()), public_key(), DEVICE);
            assert_eq!(pro.activate(key, T0).await, Err(expected), "HTTP {status} {body}");
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "HTTP {status} {body}: nothing was saved");
            assert_eq!(pro.view(T0), ProView::none());
            std::fs::remove_dir_all(&dir).unwrap();
        }

        // Nobody listening.
        let dir = scratch("answers");
        assert_eq!(offline(&dir).activate(key, T0).await, Err(ProError::NoConnection));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn a_good_answer_is_saved_as_the_contract_says() {
        let dir = scratch("saved");
        let key = "38B1460A-0FFDE22E-AE7E5B5A-2F13B0F7";
        let sealed = sealed_for(DEVICE, T0);
        let pro = Pro::for_tests(dir.clone(), &answer_once(200, entitlement_answer(&sealed)), public_key(), DEVICE);
        pro.activate(&format!(" {key} "), T0 + 60).await.unwrap();

        // entitlement.json: exactly the payload and the signature, as the service sent them.
        let text = std::fs::read_to_string(dir.join(ENTITLEMENT_FILE)).unwrap();
        let file: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(file, serde_json::json!({ "payload": sealed.payload, "signature": sealed.signature }));
        assert!(!text.contains(key), "the licence key is not in the file the apps read");
        // licence.json: the key, for the hub alone.
        let licence: Value = serde_json::from_slice(&std::fs::read(dir.join(LICENCE_FILE)).unwrap()).unwrap();
        assert_eq!(licence, serde_json::json!({ "key": key }));
        assert!(!dir.join("entitlement.json.tmp").exists() && !dir.join("licence.json.tmp").exists());
        assert_eq!(pro.view(T0 + 60).status, ProStatus::Active);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // ---- end to end, against tools/fake-licence.mjs ---------------------------------------

    /// The stand-in licence service (the service's own code, in Node, with Gumroad acted out),
    /// started for one test and stopped with it.
    struct StandIn {
        child: Child,
        url: String,
        public_key: [u8; 32],
        http: reqwest::Client,
    }

    impl StandIn {
        fn start() -> Self {
            let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/fake-licence.mjs");
            let mut child = Command::new("node")
                .arg(script)
                .args(["--port", "0", "--json"])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .spawn()
                .expect("this test needs Node.js on the PATH, to run tools/fake-licence.mjs");
            let mut line = String::new();
            BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
            let started: Value = serde_json::from_str(&line)
                .unwrap_or_else(|_| panic!("tools/fake-licence.mjs did not start: {line:?}"));
            let public_key = URL_SAFE_NO_PAD.decode(started["publicKey"].as_str().unwrap()).unwrap();
            Self {
                child,
                url: started["url"].as_str().unwrap().to_string(),
                public_key: public_key.try_into().unwrap(),
                http: reqwest::Client::new(),
            }
        }

        /// Changes the act: the service's clock, an outage, a refund.
        async fn control(&self, change: Value) {
            let response = self.http.post(format!("{}/control", self.url)).json(&change).send().await.unwrap();
            assert!(response.status().is_success());
        }

        fn hub(&self, dir: &Path, device: &str) -> Pro {
            Pro::for_tests(dir.to_path_buf(), &self.url, self.public_key, device)
        }
    }

    impl Drop for StandIn {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    /// A supporter's hub against the licence service: which Pro versions there are, the
    /// download of one, and what the service says to a hub without Pro.
    #[tokio::test(flavor = "multi_thread")]
    async fn pro_versions_end_to_end_list_download_install() {
        use crate::installer;
        use crate::platform::Os;
        use crate::proversions::{ProVersions, VersionsError};
        use crate::releases::{Asset, Release};

        let service = StandIn::start();
        let dir = scratch("pro-versions");
        service.control(serde_json::json!({ "now": T0 })).await;
        let pro = service.hub(&dir, DEVICE);
        let versions = ProVersions::new(reqwest::Client::new(), &service.url);
        assert_eq!(pro.proof(T0), None, "without Pro there is nothing to show the service");

        pro.activate("TEST-0FFDE22E-AE7E5B5A-2F13B0F7", T0).await.unwrap();
        let proof = pro.proof(T0).expect("Pro is on");
        assert_eq!(pro.proof(T0 + 31 * DAY), None, "an entitlement that ran out is no proof");

        // No Pro version is out yet: the hub goes by the public releases.
        assert!(versions.releases(&proof, Os::Windows).await.unwrap().is_empty());

        service
            .control(serde_json::json!({ "proRelease": {
                "tag": "project-v1.1.0",
                "files": { "PSP-Projector.exe": "the Pro program", "PSP-Projector-linux-x86_64": "for Linux" },
            }}))
            .await;
        versions.forget();
        let listed = versions.releases(&proof, Os::Windows).await.unwrap();
        let found = &listed["project"];
        let file = found.asset.clone().expect("the release has the Windows program");
        assert_eq!((found.tag.as_str(), file.name.as_str(), file.size), ("project-v1.1.0", "PSP-Projector.exe", 15));
        assert!(!listed.contains_key("read"), "an app without a Pro version out is not listed");

        // The download: an address from the service, then the file, checked and put in place.
        let asset = versions.download(&proof, Os::Windows, "project", &found.tag).await.unwrap();
        assert_eq!(asset.sha256, file.sha256);
        let release = Release {
            tag: found.tag.clone(),
            published_at: found.published_at.clone(),
            prerelease: false,
            html_url: String::new(),
            asset: Some(Asset { download_url: String::new(), ..asset.clone() }),
            pro: true,
        };
        let apps = dir.join("apps").join("project");
        let record = installer::download(&reqwest::Client::new(), &apps, &release, &asset, |_, _| {}).await.unwrap();
        assert!(record.pro);
        assert_eq!(record.tag.as_deref(), Some("project-v1.1.0"));
        assert_eq!(std::fs::read(&record.path).unwrap(), b"the Pro program");
        assert_eq!(Some(record.sha256.as_str()), file.sha256.as_deref());
        assert!(!installer::update_available(&record, &release));

        // Linux gets its own file; a system the release has nothing for is told so.
        let linux = versions.download(&proof, Os::Linux, "project", &found.tag).await.unwrap();
        assert_eq!(linux.name, "PSP-Projector-linux-x86_64");
        assert_eq!(versions.download(&proof, Os::Macos, "project", &found.tag).await, Err(VersionsError::NoRelease));
        assert_eq!(versions.download(&proof, Os::Windows, "read", "read-v2.1.0").await, Err(VersionsError::NoRelease));

        // Anything that is not an entitlement of this service gets nothing.
        let forged = Sealed { payload: proof.payload.clone(), signature: "A".repeat(86) };
        assert_eq!(versions.releases(&forged, Os::Windows).await, Err(VersionsError::NotEntitled));
        assert_eq!(
            versions.download(&forged, Os::Windows, "project", &found.tag).await,
            Err(VersionsError::NotEntitled)
        );
        // After its last day the same entitlement is refused by the service as well.
        service.control(serde_json::json!({ "now": T0 + 31 * DAY })).await;
        versions.forget();
        assert_eq!(versions.releases(&proof, Os::Windows).await, Err(VersionsError::NotEntitled));

        // The Pro versions' repository cannot be asked: the service says so.
        service.control(serde_json::json!({ "now": T0, "githubDown": true, "proReleases": "none" })).await;
        versions.forget();
        assert_eq!(versions.releases(&proof, Os::Windows).await, Err(VersionsError::Unreachable));
    }

    fn files(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn pro_end_to_end_activate_restart_renew_expire_remove() {
        let service = StandIn::start();
        let dir = scratch("e2e");
        let key = "TEST-0FFDE22E-AE7E5B5A-2F13B0F7";
        let all = [
            "project.upscaling",
            "project.frame-generation",
            "connect.find-players",
            "control.downscaling",
            "read.comics",
            "connect.friends",
        ];

        // ---- keys that do not switch Pro on -----------------------------------------------
        service.control(serde_json::json!({ "now": T0 })).await;
        let pro = service.hub(&dir, DEVICE);
        assert_eq!(pro.view(T0), ProView::none());
        assert_eq!(pro.activate("38B1460A-0FFDE22E-AE7E5B5A-2F13B0F7", T0).await, Err(ProError::InvalidKey));
        assert_eq!(pro.activate("TEST-REFUNDED-AE7E5B5A", T0).await, Err(ProError::Refunded));
        assert_eq!(pro.activate("TEST-CHARGEBACK-AE7E5B5A", T0).await, Err(ProError::Refunded));
        assert_eq!(pro.activate("TEST-DOWN-AE7E5B5A", T0).await, Err(ProError::StoreUnreachable));
        assert_eq!(pro.activate("not a key", T0).await, Err(ProError::KeyFormat));
        assert!(files(&dir).is_empty(), "a refused key leaves nothing behind");
        assert_eq!(pro.view(T0), ProView::none());

        // ---- activate ---------------------------------------------------------------------
        pro.activate(&format!("  {key}\n"), T0).await.unwrap();
        let view = pro.view(T0);
        assert_eq!(view.status, ProStatus::Active);
        assert_eq!(view.features, all);
        assert_eq!((view.issued, view.expires), (Some(T0), Some(T0 + 30 * DAY)));
        assert_eq!(view.key_hint.as_deref(), Some("B0F7"));
        assert_eq!(files(&dir), ["entitlement.json", "licence.json"]);

        // What an app does: read the file, check the signature over the payload bytes with the
        // public key, then the version, the device, the dates and its feature.
        let on_disk: Sealed = serde_json::from_slice(&std::fs::read(dir.join(ENTITLEMENT_FILE)).unwrap()).unwrap();
        let read = entitlement::open(&on_disk, &service.public_key).unwrap();
        assert_eq!(read.standing(DEVICE, T0), Standing::Valid);
        assert!(read.unlocks("read.comics") && read.unlocks("project.frame-generation"));
        assert_eq!(read.standing(OTHER_PC, T0), Standing::OtherDevice);
        assert_eq!(entitlement::open(&on_disk, &entitlement::PUBLIC_KEY), Err(Refusal::Signature));
        assert!(!std::fs::read_to_string(dir.join(ENTITLEMENT_FILE)).unwrap().contains(key));

        // ---- restart ----------------------------------------------------------------------
        drop(pro);
        let pro = service.hub(&dir, DEVICE);
        assert_eq!(pro.view(T0 + 3600), view, "a new start reads the same from disk");

        // ---- renew ------------------------------------------------------------------------
        assert_eq!(pro.renew_if_due(T0 + 2 * DAY, &[]).await, None, "not before it is three days old");
        assert_eq!(pro.view(T0 + 2 * DAY).issued, Some(T0));
        let t1 = T0 + 4 * DAY;
        service.control(serde_json::json!({ "now": t1 })).await;
        assert_eq!(pro.renew_if_due(t1, &[]).await, Some(Ok(())));
        let view = pro.view(t1);
        assert_eq!(view.status, ProStatus::Active);
        assert_eq!((view.issued, view.expires), (Some(t1), Some(t1 + 30 * DAY)));
        assert_eq!(service.hub(&dir, DEVICE).view(t1), view, "the renewed entitlement is on disk");

        // ---- the service fails: Pro goes on until the entitlement's last day ------------------
        let t2 = t1 + 5 * DAY;
        service.control(serde_json::json!({ "down": true })).await;
        assert_eq!(pro.renew_if_due(t2, &[]).await, Some(Err(ProError::Service)));
        let view = pro.view(t2);
        assert_eq!(view.status, ProStatus::Active);
        assert_eq!(view.features, all);
        assert_eq!(view.issued, Some(t1), "the entitlement it had is kept");
        assert_eq!(view.renew_error.as_deref(), Some("The licence service is not working right now. Try again later."));
        assert_eq!(pro.view(t1 + 30 * DAY - 1).status, ProStatus::Active);

        // ---- expire -----------------------------------------------------------------------
        let t3 = t1 + 30 * DAY;
        assert_eq!(pro.renew_if_due(t3, &[]).await, Some(Err(ProError::Service)));
        let view = pro.view(t3);
        assert_eq!(view.status, ProStatus::Expired);
        assert!(view.features.is_empty());
        assert_eq!(view.expires, Some(t3));
        assert_eq!(service.hub(&dir, DEVICE).view(t3).status, ProStatus::Expired, "and after a restart");
        let stale: Sealed = serde_json::from_slice(&std::fs::read(dir.join(ENTITLEMENT_FILE)).unwrap()).unwrap();
        assert_eq!(
            entitlement::open(&stale, &service.public_key).unwrap().standing(DEVICE, t3),
            Standing::Expired,
            "an app refuses it too"
        );

        // ---- the service is back: the next renewal switches Pro on again ----------------------
        let t4 = t3 + 2 * DAY;
        service.control(serde_json::json!({ "down": false, "now": t4 })).await;
        assert_eq!(pro.renew_if_due(t4, &[]).await, Some(Ok(())));
        let view = pro.view(t4);
        assert_eq!(view.status, ProStatus::Active);
        assert_eq!((view.issued, view.expires, view.renew_error), (Some(t4), Some(t4 + 30 * DAY), None));

        // ---- the same files on another PC -------------------------------------------------
        let elsewhere = service.hub(&dir, OTHER_PC);
        assert_eq!(elsewhere.view(t4).status, ProStatus::OtherDevice);
        assert!(elsewhere.view(t4).features.is_empty());
        // With the key there too, that PC's hub gets an entitlement of its own.
        assert_eq!(elsewhere.renew_if_due(t4, &[]).await, Some(Ok(())));
        assert_eq!(elsewhere.view(t4).status, ProStatus::Active);
        assert_eq!(pro.view(t4).status, ProStatus::Active, "this hub still holds its own");
        // Back on this PC, the file is now the other one's until this hub renews.
        let pro = service.hub(&dir, DEVICE);
        assert_eq!(pro.view(t4).status, ProStatus::OtherDevice);
        assert_eq!(pro.renew(t4).await, Ok(()));
        assert_eq!(pro.view(t4).status, ProStatus::Active);

        // ---- the purchase is refunded: no more renewals, and Pro ends with the entitlement ----
        let t5 = t4 + 4 * DAY;
        service.control(serde_json::json!({ "now": t5, "refund": key })).await;
        assert_eq!(pro.renew_if_due(t5, &[]).await, Some(Err(ProError::Refunded)));
        let view = pro.view(t5);
        assert_eq!(view.status, ProStatus::Active);
        assert_eq!(view.issued, Some(t4));
        assert_eq!(view.renew_error.as_deref(), Some("The purchase was refunded, so Pro will switch off here."));
        assert_eq!(pro.view(t4 + 30 * DAY).status, ProStatus::Expired);

        // ---- a hub with the real key built in does not trust this service ---------------------
        let other_dir = scratch("e2e-real-key");
        let real = Pro::for_tests(other_dir.clone(), &service.url, entitlement::PUBLIC_KEY, DEVICE);
        assert_eq!(real.activate("TEST-11111111-22222222-33333333", t5).await, Err(ProError::Unverified));
        assert!(files(&other_dir).is_empty(), "an answer that does not verify is not saved");

        // ---- remove -----------------------------------------------------------------------
        pro.remove().await.unwrap();
        assert!(files(&dir).is_empty(), "the entitlement and the key are gone");
        assert_eq!(pro.view(t5), ProView::none());
        assert_eq!(pro.renew_if_due(t5 + 10 * DAY, &[]).await, None);
        assert_eq!(pro.renew(t5).await, Err(ProError::NothingToRenew));
        assert_eq!(service.hub(&dir, DEVICE).view(t5), ProView::none());
        pro.remove().await.unwrap();

        // ---- the service is gone altogether -----------------------------------------------
        let url = service.url.clone();
        let public_key = service.public_key;
        drop(service);
        let pro = Pro::for_tests(dir.clone(), &url, public_key, DEVICE);
        assert_eq!(pro.activate("TEST-11111111-22222222-33333333", t5).await, Err(ProError::NoConnection));
        assert!(files(&dir).is_empty());

        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::remove_dir_all(&other_dir).unwrap();
    }
}
