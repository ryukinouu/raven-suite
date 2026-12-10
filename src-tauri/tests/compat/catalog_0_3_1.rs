//! The catalog reader of Raven Suite 0.3.1 (src-tauri/src/catalog.rs at the tag v0.3.1), with only
//! the parts that read a catalog: the copy compiled in, the download and the tests are left out.
//! tests/old_hubs.rs reads catalog/apps.json with it, as every hub installed before 0.4.0 does.
//! Do not change it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The highest catalog `schema` this hub reads. Raise it only for changes old hubs would
/// misread; new optional fields need no change.
pub const SCHEMA: u64 = 1;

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

