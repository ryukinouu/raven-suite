//! The app catalog (`catalog/apps.json`): which apps the hub offers, where their releases are,
//! how to recognise them while they run, and what else can be done with them.
//!
//! A copy is compiled into the hub. A newer one (higher `revision`) is fetched from the
//! repository and cached, so apps can be added without a new hub release. Each app entry is read
//! on its own: an entry this version of the hub does not understand is skipped, not fatal.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::fsutil;

/// The highest catalog `schema` this hub reads. Raise it only for changes old hubs would
/// misread; new optional fields need no change.
pub const SCHEMA: u64 = 1;
pub const BUNDLED: &str = include_str!("../../catalog/apps.json");
pub const REMOTE_URL: &str =
    "https://raw.githubusercontent.com/ryukinouu/raven-suite/main/catalog/apps.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CatalogSource {
    /// Compiled into this hub.
    Bundled,
    /// Fetched earlier, read from the cache.
    Cached,
    /// Fetched during this run.
    Online,
}

#[derive(Debug, Clone)]
pub struct Catalog {
    pub revision: u64,
    /// Exclusive resources apps can claim, and how to name them to the user.
    pub resources: BTreeMap<String, String>,
    pub apps: Vec<AppEntry>,
    /// Entries that were left out, with the reason.
    pub skipped: Vec<String>,
}

impl Catalog {
    pub fn app(&self, id: &str) -> Option<&AppEntry> {
        self.apps.iter().find(|a| a.id == id)
    }

    pub fn resource_label(&self, id: &str) -> String {
        self.resources.get(id).cloned().unwrap_or_else(|| id.to_string())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub product: String,
    #[serde(default)]
    pub tagline: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub status: Status,
    /// The app's colour, `#rrggbb`.
    #[serde(default)]
    pub accent: Option<String>,
    /// The name of the app's icon drawing. A hub that does not have the drawing shows the
    /// app's initial instead.
    #[serde(default)]
    pub glyph: Option<String>,
    /// Oldest hub version that can handle this app.
    #[serde(default)]
    pub min_hub: Option<String>,
    pub release: ReleaseSpec,
    #[serde(default)]
    pub instances: Instances,
    #[serde(default)]
    pub window: WindowMatch,
    #[serde(default)]
    pub uses: Vec<String>,
    #[serde(default)]
    pub actions: Vec<Action>,
    #[serde(default)]
    pub pro: Vec<ProFeature>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    #[default]
    Available,
    ComingSoon,
    /// A status from a newer catalog; shown like "coming soon".
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseSpec {
    /// `owner/name` on GitHub.
    pub repo: String,
    pub pick: Pick,
    /// File name of the release asset to download.
    pub asset: String,
}

/// Which release to install.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum Pick {
    /// `"latest"`: GitHub's latest release of a repository that holds one app.
    Named(PickName),
    /// `{ "tag": "…" }`: one fixed tag, e.g. a rolling pre-release that every build replaces
    /// (Read was installed from `read-latest` until catalog revision 8).
    Tag { tag: String },
    /// `{ "prefix": "…" }`: the newest release (not a pre-release) whose tag starts with this,
    /// for a repository that holds several apps' releases (`project-v0.2.0`, `connect-v0.1.0`).
    Prefix { prefix: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PickName {
    Latest,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Instances {
    /// The app keeps itself to one copy.
    #[default]
    App,
    /// The hub keeps it to one copy (the app does not).
    Hub,
    /// Any number of copies.
    Many,
    #[serde(other)]
    Unknown,
}

impl Instances {
    pub fn single(self) -> bool {
        self != Instances::Many
    }
}

/// How to recognise the app's main window among its processes' windows.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct WindowMatch {
    #[serde(default)]
    pub class: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Action {
    pub id: String,
    pub label: String,
    /// Start the app with these arguments...
    #[serde(default)]
    pub args: Vec<String>,
    /// ...or open this folder (may contain `{Token}` folder names).
    #[serde(default)]
    pub open: Option<String>,
    #[serde(default)]
    pub needs: Option<Needs>,
    /// For `open`: a JSON settings file whose string value, when it names an existing folder,
    /// is opened instead (the app's own idea of where the folder is).
    #[serde(default)]
    pub prefer_setting: Option<SettingRef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Start,
    Open,
}

impl Action {
    /// What the action does, or `None` if this hub does not understand it.
    pub fn kind(&self) -> Option<ActionKind> {
        match (self.args.is_empty(), &self.open) {
            (false, None) => Some(ActionKind::Start),
            (true, Some(_)) => Some(ActionKind::Open),
            _ => None,
        }
    }

    pub fn needs_not_running(&self) -> bool {
        self.needs == Some(Needs::NotRunning)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Needs {
    /// Only while the app is closed (a running copy would ignore the arguments).
    NotRunning,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SettingRef {
    pub file: String,
    pub key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProFeature {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub description: String,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !id.starts_with('-')
}

impl AppEntry {
    fn validated(mut self) -> Result<Self, String> {
        if !valid_id(&self.id) {
            return Err(format!("id \"{}\" must be lowercase letters, digits and dashes", self.id));
        }
        if self.name.trim().is_empty() || self.product.trim().is_empty() {
            return Err("name and product must not be empty".into());
        }
        let repo_ok = matches!(self.release.repo.split('/').collect::<Vec<_>>()[..],
            [owner, name] if !owner.is_empty() && !name.is_empty());
        if !repo_ok {
            return Err(format!("release.repo \"{}\" must be owner/name", self.release.repo));
        }
        let asset = &self.release.asset;
        if asset.is_empty() || asset.contains(['/', '\\', ':']) || asset.starts_with('.') {
            return Err(format!("release.asset \"{asset}\" must be a plain file name"));
        }
        if let Pick::Tag { tag: t } | Pick::Prefix { prefix: t } = &self.release.pick {
            if t.is_empty() || t.contains(['/', '\\', '?', '#', '%', ' ']) {
                return Err(format!("release tag or prefix \"{t}\" is not usable"));
            }
        }
        // Keep the actions this hub understands, each id once.
        let mut seen = Vec::new();
        self.actions.retain(|a| {
            let keep = a.kind().is_some() && valid_id(&a.id) && !seen.contains(&a.id);
            seen.push(a.id.clone());
            keep
        });
        Ok(self)
    }

    pub fn repo_url(&self) -> String {
        format!("https://github.com/{}", self.release.repo)
    }

    /// A release tag as the user should see it: without the app's prefix in a shared
    /// releases repository (`project-v0.2.0` → `v0.2.0`, `read-latest` → `latest`).
    pub fn version_of(&self, tag: &str) -> String {
        let prefix = match &self.release.pick {
            Pick::Prefix { prefix } => prefix.clone(),
            _ => format!("{}-", self.id),
        };
        match tag.strip_prefix(&prefix) {
            Some(rest) if !rest.is_empty() => rest.to_string(),
            _ => tag.to_string(),
        }
    }

    /// The hub version this app needs, if it is newer than this hub.
    pub fn needs_newer_hub(&self, hub_version: &str) -> Option<&str> {
        self.min_hub
            .as_deref()
            .filter(|min| version_tuple(hub_version) < version_tuple(min))
    }
}

/// `"1.2.3"` → (1, 2, 3); anything after a `-` or `+` and anything unreadable counts as 0.
pub fn version_tuple(v: &str) -> (u64, u64, u64) {
    let core = v.trim_start_matches('v').split(['-', '+']).next().unwrap_or("");
    let mut parts = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub fn parse(text: &str) -> Result<Catalog, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    let schema = root
        .get("schema")
        .and_then(Value::as_u64)
        .ok_or("missing \"schema\"")?;
    if schema > SCHEMA {
        return Err(format!("catalog schema {schema} needs a newer Raven Suite"));
    }
    let revision = root.get("revision").and_then(Value::as_u64).unwrap_or(0);
    let resources = match root.get("resources") {
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| format!("\"resources\": {e}"))?,
        None => BTreeMap::new(),
    };
    let list = root
        .get("apps")
        .and_then(Value::as_array)
        .ok_or("missing \"apps\" list")?;

    let mut apps: Vec<AppEntry> = Vec::new();
    let mut skipped = Vec::new();
    for (i, value) in list.iter().enumerate() {
        let label = value
            .get("id")
            .and_then(Value::as_str)
            .map(String::from)
            .unwrap_or_else(|| format!("entry {i}"));
        let entry = serde_json::from_value::<AppEntry>(value.clone())
            .map_err(|e| e.to_string())
            .and_then(AppEntry::validated);
        match entry {
            Ok(app) if apps.iter().any(|a| a.id == app.id) => {
                skipped.push(format!("{label}: the id is used twice"))
            }
            Ok(app) => apps.push(app),
            Err(e) => skipped.push(format!("{label}: {e}")),
        }
    }
    Ok(Catalog { revision, resources, apps, skipped })
}

pub fn bundled() -> Catalog {
    parse(BUNDLED).expect("the catalog compiled into the hub is checked by the tests")
}

fn cache_file() -> std::path::PathBuf {
    crate::paths::cache_dir().join("apps.json")
}

/// What to show at start: the cached catalog if it is newer than the compiled-in one.
pub fn load_initial() -> (Catalog, CatalogSource) {
    let bundled = bundled();
    let cached = std::fs::read_to_string(cache_file())
        .ok()
        .and_then(|text| parse(&text).ok());
    match cached {
        Some(c) if c.revision > bundled.revision => (c, CatalogSource::Cached),
        _ => (bundled, CatalogSource::Bundled),
    }
}

/// Fetches the catalog from the repository. `Ok(None)` when there is none there (yet).
pub async fn fetch_remote(client: &reqwest::Client) -> Result<Option<Catalog>, String> {
    let resp = client
        .get(REMOTE_URL)
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status().as_u16()));
    }
    let text = resp.text().await.map_err(|e| e.to_string())?;
    let catalog = parse(&text)?;
    let _ = fsutil::write_atomic(&cache_file(), text.as_bytes());
    Ok(Some(catalog))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_catalog_is_complete() {
        let c = parse(BUNDLED).unwrap();
        assert!(c.skipped.is_empty(), "skipped: {:?}", c.skipped);
        let ids: Vec<_> = c.apps.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["project", "read", "connect", "manage"]);
        assert!(c.revision >= 1);
        for app in &c.apps {
            let raw: Value = serde_json::from_str(BUNDLED).unwrap();
            let raw_actions = raw["apps"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["id"] == app.id.as_str())
                .unwrap()["actions"]
                .as_array()
                .map_or(0, Vec::len);
            assert_eq!(app.actions.len(), raw_actions, "{}: an action was dropped", app.id);
            for res in &app.uses {
                assert!(c.resources.contains_key(res), "{}: no label for {res}", app.id);
            }
            for action in app.actions.iter().filter_map(|a| a.open.as_ref()) {
                crate::paths::expand(action).unwrap();
            }
            assert!(app.accent.as_deref().is_some_and(|a| a.len() == 7 && a.starts_with('#')));
            // The glyph is one the hub draws (the names are the keys of Icon.svelte's PATHS).
            let glyph = app.glyph.as_deref().expect("every bundled app has a glyph");
            let drawings = include_str!("../../src/lib/Icon.svelte");
            let key = format!("{glyph}: [");
            assert!(drawings.lines().any(|l| l.trim_start().starts_with(&key)), "{glyph} is not drawn");
        }
    }

    #[test]
    fn bundled_catalog_matches_the_releases() {
        let c = bundled();
        // All releases live in one public repository; the app sources are private.
        for app in &c.apps {
            assert_eq!(app.release.repo, "ryukinouu/raven-suite-releases", "{}", app.id);
        }
        let project = c.app("project").unwrap();
        assert_eq!(project.release.pick, Pick::Prefix { prefix: "project-".into() });
        assert_eq!(project.instances, Instances::App);
        let pro: Vec<_> = project.pro.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(pro, ["project.upscaling", "project.frame-generation"]);
        let read = c.app("read").unwrap();
        // Read has versions like the others; `read-latest`, a pre-release, is not picked.
        assert_eq!(read.release.pick, Pick::Prefix { prefix: "read-".into() });
        assert_eq!(read.instances, Instances::Hub);
        assert!(read.pro.iter().any(|f| f.id == "read.catalogs"));
        let connect = c.app("connect").unwrap();
        assert_eq!(connect.status, Status::Available);
        assert!(connect.pro.is_empty());
        // Connect shares the PSP's USB port with Project (PSP-Connect 0.1.0, PSP-Projector 0.3.0),
        // so it claims nothing the hub would keep the two apart for.
        assert!(connect.uses.is_empty());
        let manage = c.app("manage").unwrap();
        assert_eq!(manage.release.pick, Pick::Prefix { prefix: "manage-".into() });
        assert_eq!(manage.instances, Instances::App);
        // Manage works on the memory stick while the PSP is in USB mode, which is not the USB
        // link Project holds while a game runs.
        assert!(manage.uses.is_empty() && manage.pro.is_empty());
    }

    fn one(app: &str) -> String {
        format!(r#"{{ "schema": 1, "revision": 2, "apps": [ {app} ] }}"#)
    }

    const MINIMAL: &str = r#"{ "id": "x", "name": "X", "product": "X-App",
        "release": { "repo": "me/x", "pick": "latest", "asset": "X.exe" } }"#;

    #[test]
    fn minimal_entry_gets_defaults() {
        let c = parse(&one(MINIMAL)).unwrap();
        let x = &c.apps[0];
        assert_eq!(x.status, Status::Available);
        assert_eq!(x.instances, Instances::App);
        assert!(x.actions.is_empty() && x.uses.is_empty() && x.pro.is_empty());
        assert_eq!(c.revision, 2);
    }

    #[test]
    fn bad_entries_are_skipped_not_fatal() {
        let text = r#"{ "schema": 1, "apps": [
            { "id": "ok", "name": "Ok", "product": "Ok",
              "release": { "repo": "me/ok", "pick": "latest", "asset": "Ok.exe" } },
            { "id": "Bad Id", "name": "B", "product": "B",
              "release": { "repo": "me/b", "pick": "latest", "asset": "B.exe" } },
            { "id": "future-pick", "name": "F", "product": "F",
              "release": { "repo": "me/f", "pick": "nightly", "asset": "F.exe" } },
            { "id": "escape", "name": "E", "product": "E",
              "release": { "repo": "me/e", "pick": "latest", "asset": "..\\evil.exe" } },
            { "id": "ok", "name": "Twice", "product": "T",
              "release": { "repo": "me/t", "pick": "latest", "asset": "T.exe" } }
        ] }"#;
        let c = parse(text).unwrap();
        assert_eq!(c.apps.len(), 1);
        assert_eq!(c.skipped.len(), 4, "{:?}", c.skipped);
    }

    #[test]
    fn unknown_values_from_newer_catalogs_are_tolerated() {
        let entry = r#"{ "id": "x", "name": "X", "product": "X", "status": "beta",
            "instances": "per-user", "brand_new_field": [1, 2],
            "release": { "repo": "me/x", "pick": { "tag": "nightly" }, "asset": "X.exe" },
            "actions": [
                { "id": "url", "label": "Website", "url": "https://example.com" },
                { "id": "go", "label": "Go", "args": ["--go"], "needs": "something-new" }
            ] }"#;
        let c = parse(&one(entry)).unwrap();
        let x = &c.apps[0];
        assert_eq!(x.status, Status::Unknown);
        assert_eq!(x.instances, Instances::Unknown);
        assert!(x.instances.single());
        let ids: Vec<_> = x.actions.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["go"]);
        assert!(!x.actions[0].needs_not_running());
    }

    #[test]
    fn versions_lose_the_app_prefix() {
        let c = bundled();
        let project = c.app("project").unwrap();
        assert_eq!(project.version_of("project-v0.2.0"), "v0.2.0");
        assert_eq!(project.version_of("v0.2.0"), "v0.2.0");
        assert_eq!(project.version_of("project-"), "project-");
        let read = c.app("read").unwrap();
        assert_eq!(read.version_of("read-v1.1.0"), "v1.1.0");
        // A copy installed while Read was one rolling build (shown as "Build of" its day).
        assert_eq!(read.version_of("read-latest"), "latest");
        assert_eq!(read.version_of("latest"), "latest");
    }

    #[test]
    fn prefix_picks_parse() {
        let entry = r#"{ "id": "x", "name": "X", "product": "X",
            "release": { "repo": "me/all", "pick": { "prefix": "x-" }, "asset": "X.exe" } }"#;
        let c = parse(&one(entry)).unwrap();
        assert_eq!(c.apps[0].release.pick, Pick::Prefix { prefix: "x-".into() });
        let bad = entry.replace("x-", "x/");
        assert_eq!(parse(&one(&bad)).unwrap().skipped.len(), 1);
    }

    #[test]
    fn newer_schema_is_refused() {
        let err = parse(r#"{ "schema": 99, "apps": [] }"#).unwrap_err();
        assert!(err.contains("newer Raven Suite"));
    }

    #[test]
    fn min_hub_and_versions() {
        assert_eq!(version_tuple("v0.2.0"), (0, 2, 0));
        assert_eq!(version_tuple("1.10.3-beta.1"), (1, 10, 3));
        assert_eq!(version_tuple("latest"), (0, 0, 0));
        let mut x = parse(&one(MINIMAL)).unwrap().apps.remove(0);
        x.min_hub = Some("0.3.0".into());
        assert_eq!(x.needs_newer_hub("0.2.9"), Some("0.3.0"));
        assert_eq!(x.needs_newer_hub("0.3.0"), None);
        assert_eq!(x.needs_newer_hub("1.0.0"), None);
    }
}
