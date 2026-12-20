//! The app catalog (`catalog/apps.json`): which apps the hub offers, where their releases are,
//! how to recognise them while they run, and what else can be done with them.
//!
//! A copy is compiled into the hub. A newer one (higher `revision`) is fetched from the
//! repository and cached, so apps can be added without a new hub release. Each app entry is read
//! on its own: an entry this version of the hub does not understand is skipped, not fatal.
//!
//! Every hub reads the same catalog, Windows hubs from before 0.4.0 included, which knew no
//! other system. What differs on macOS and Linux is therefore in fields those hubs ignore:
//! `release.assets` (the program for each other system) and an action's `os` (its form there).
//! An entry is read for one system (`parse_for`), and holds that system's program and actions.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::fsutil;
use crate::platform::Os;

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
    /// The system this entry was read for (`parse_for`): its program and actions are that
    /// system's.
    #[serde(skip, default = "Os::current")]
    pub os: Os,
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
    /// File name of the release asset to download on Windows. (Hubs before 0.4.0 were Windows
    /// only, and know only this.)
    pub asset: String,
    /// File names of the release assets for other systems, by the catalog's name for them:
    /// `{ "linux": "…", "macos": "…" }`. An app with none for a system is not offered there yet.
    /// A `windows` key is ignored, so that every Windows hub installs the same file.
    #[serde(default)]
    pub assets: BTreeMap<String, Value>,
    /// The app has a Pro version: a second build that holds its Pro features, which the
    /// licence service hands to supporters under the same tags and file names
    /// (proversions.rs). Hubs before 1.2.0 ignore this.
    #[serde(default)]
    pub pro_build: bool,
}

impl ReleaseSpec {
    /// The file to download on `os`, if the app is offered there.
    pub fn asset_for(&self, os: Os) -> Option<&str> {
        match os {
            Os::Windows => Some(&self.asset),
            _ => self.assets.get(os.key()).and_then(Value::as_str),
        }
    }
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
    /// The action on other systems, by the catalog's name for them: an object with the `open`
    /// or the `args` it has there, in place of those above, or `null` where it is not offered.
    /// A system not named has the action as written, its `{Token}` folders being that system's.
    /// Hubs before 0.4.0 ignore this, and so does every hub for `windows`: the action as written
    /// is Windows'. An action only for macOS or Linux leaves `open` and `args` out above, and
    /// so is not shown by those hubs (they drop actions they cannot run).
    #[serde(default)]
    pub os: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Start,
    Open,
}

impl Action {
    /// The action as it is on `os`, or `None` where it is not offered.
    pub fn for_os(mut self, os: Os) -> Option<Action> {
        if os == Os::Windows {
            return Some(self);
        }
        match self.os.get(os.key()) {
            None => Some(self),
            Some(Value::Object(form)) => {
                self.open = form.get("open").and_then(Value::as_str).map(String::from);
                self.args = form
                    .get("args")
                    .and_then(|a| serde_json::from_value(a.clone()).ok())
                    .unwrap_or_default();
                if let Some(pref) = form.get("prefer_setting") {
                    self.prefer_setting = serde_json::from_value(pref.clone()).ok();
                }
                Some(self)
            }
            // `null`, or a form from a newer catalog that this hub does not know.
            Some(_) => None,
        }
    }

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

fn plain_file_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\\', ':']) && !name.starts_with('.')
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
        if !plain_file_name(asset) {
            return Err(format!("release.asset \"{asset}\" must be a plain file name"));
        }
        for (os, name) in &self.release.assets {
            if let Some(name) = name.as_str().filter(|n| !plain_file_name(n)) {
                return Err(format!("release.assets.{os} \"{name}\" must be a plain file name"));
            }
        }
        if let Pick::Tag { tag: t } | Pick::Prefix { prefix: t } = &self.release.pick {
            if t.is_empty() || t.contains(['/', '\\', '?', '#', '%', ' ']) {
                return Err(format!("release tag or prefix \"{t}\" is not usable"));
            }
        }
        // Keep the actions this hub understands on its system, each id once.
        let os = self.os;
        let mut seen = Vec::new();
        self.actions = std::mem::take(&mut self.actions)
            .into_iter()
            .filter_map(|a| {
                let fresh = !seen.contains(&a.id);
                seen.push(a.id.clone());
                a.for_os(os).filter(|a| fresh && a.kind().is_some() && valid_id(&a.id))
            })
            .collect();
        Ok(self)
    }

    /// The file to download on the system this entry was read for; `None` where the app is not
    /// offered yet.
    pub fn asset(&self) -> Option<&str> {
        self.release.asset_for(self.os)
    }

    /// Whether the app can be installed here: it is available, and has a program for this
    /// system.
    pub fn available_here(&self) -> bool {
        self.status == Status::Available && self.asset().is_some()
    }

    /// The system this entry was read for, when the app is available but has no program for it
    /// yet (Project on a Mac, say): it is coming there later.
    pub fn not_yet_on(&self) -> Option<Os> {
        (self.status == Status::Available && self.asset().is_none()).then_some(self.os)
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

/// Reads a catalog for the system this hub runs on.
pub fn parse(text: &str) -> Result<Catalog, String> {
    parse_for(text, Os::current())
}

/// Reads a catalog for `os`: each entry holds that system's program and actions.
pub fn parse_for(text: &str, os: Os) -> Result<Catalog, String> {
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
            .and_then(|mut entry| {
                entry.os = os;
                entry.validated()
            });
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
        for os in Os::ALL {
            let c = parse_for(BUNDLED, os).unwrap();
            assert!(c.skipped.is_empty(), "{os:?}: skipped {:?}", c.skipped);
            assert_eq!(c.apps.len(), 6, "{os:?}");
        }
        let c = parse_for(BUNDLED, Os::Windows).unwrap();
        let ids: Vec<_> = c.apps.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["project", "connect", "control", "manage", "read", "calibrate"]);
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
        // All releases live in one public repository.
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
        // (catalogs are for everyone since PSP-Journal 2.2.0)
        assert_eq!(read.pro.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["read.comics"]);
        let connect = c.app("connect").unwrap();
        assert_eq!(connect.status, Status::Available);
        // Connect shares the PSP's USB port with Project (PSP-Connect 0.1.0, PSP-Projector 0.3.0),
        // so the two claim nothing in common; Control takes the whole connection, so it is kept
        // apart from both.
        let project_uses: Vec<_> = project.uses.iter().map(String::as_str).collect();
        let connect_uses: Vec<_> = connect.uses.iter().map(String::as_str).collect();
        assert!(project_uses.iter().all(|u| !connect_uses.contains(u)));
        let pro: Vec<_> = connect.pro.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(pro, ["connect.find-players"]);
        let control = c.app("control").unwrap();
        assert_eq!(control.release.pick, Pick::Prefix { prefix: "control-".into() });
        assert!(project_uses.iter().any(|u| control.uses.iter().any(|c| c == u)), "Control and Project");
        assert!(connect_uses.iter().any(|u| control.uses.iter().any(|c| c == u)), "Control and Connect");
        let pro: Vec<_> = control.pro.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(pro, ["control.downscaling"]);
        let calibrate = c.app("calibrate").unwrap();
        assert_eq!(calibrate.release.pick, Pick::Prefix { prefix: "calibrate-".into() });
        assert!(calibrate.uses.is_empty());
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

    /// The catalog as it will be once PSP-Journal and PSP-Manager publish their macOS and Linux
    /// builds (the change proposed for catalog/apps.json).
    const WITH_OTHER_SYSTEMS: &str = include_str!("../tests/fixtures/apps-with-macos-and-linux.json");

    #[test]
    fn each_system_installs_its_own_program() {
        let windows = parse_for(WITH_OTHER_SYSTEMS, Os::Windows).unwrap();
        let mac = parse_for(WITH_OTHER_SYSTEMS, Os::Macos).unwrap();
        let linux = parse_for(WITH_OTHER_SYSTEMS, Os::Linux).unwrap();
        for c in [&windows, &mac, &linux] {
            assert!(c.skipped.is_empty(), "{:?}", c.skipped);
        }
        let asset = |c: &Catalog, id: &str| c.app(id).unwrap().asset().map(String::from);
        assert_eq!(asset(&windows, "read").as_deref(), Some("PSP-Journal.exe"));
        assert_eq!(asset(&mac, "read").as_deref(), Some("PSP-Journal-macos.zip"));
        assert_eq!(asset(&linux, "read").as_deref(), Some("PSP-Journal-linux-x86_64"));
        assert_eq!(asset(&mac, "manage").as_deref(), Some("PSP-Manager-macos.zip"));
        assert_eq!(asset(&linux, "manage").as_deref(), Some("PSP-Manager-linux-x86_64.AppImage"));
        assert_eq!(asset(&mac, "project").as_deref(), Some("PSP-Projector-macos.zip"));
        assert_eq!(asset(&linux, "project").as_deref(), Some("PSP-Projector-linux-x86_64"));
        assert_eq!(asset(&mac, "connect").as_deref(), Some("PSP-Connect-macos.zip"));
        assert_eq!(asset(&linux, "connect").as_deref(), Some("PSP-Connect-linux-x86_64.AppImage"));

        // Windows: everything as before, from the same files.
        let bundled = parse_for(BUNDLED, Os::Windows).unwrap();
        for app in &windows.apps {
            assert!(app.available_here() && app.not_yet_on().is_none(), "{}", app.id);
            let before = bundled.app(&app.id).unwrap();
            assert_eq!(app.asset(), before.asset(), "{}", app.id);
            let ids = |a: &AppEntry| a.actions.iter().map(|x| x.id.clone()).collect::<Vec<_>>();
            assert_eq!(ids(app), ids(before), "{}", app.id);
        }

        // macOS and Linux: every app has its program there.
        for (c, os) in [(&mac, Os::Macos), (&linux, Os::Linux)] {
            for app in &c.apps {
                assert!(app.available_here() && app.not_yet_on().is_none(), "{} on {os:?}", app.id);
            }
        }
    }

    #[test]
    fn apps_without_a_program_for_this_system_are_not_offered_here() {
        // The catalog (catalog/apps.json) has a program for every system for each of its apps.
        for os in [Os::Macos, Os::Linux] {
            let c = parse_for(BUNDLED, os).unwrap();
            for app in &c.apps {
                assert!(app.available_here(), "{} on {os:?}", app.id);
                assert_eq!(app.not_yet_on(), None, "{} on {os:?}", app.id);
            }
            // An app with a Windows program only is shown as not on this system yet.
            let x = parse_for(&one(MINIMAL), os).unwrap().apps.remove(0);
            assert_eq!((x.available_here(), x.not_yet_on()), (false, Some(os)));
        }
        // "Coming soon" is the catalog's own word for every system, not "not here yet".
        let soon = r#"{ "id": "x", "name": "X", "product": "X", "status": "coming-soon",
            "release": { "repo": "me/x", "pick": "latest", "asset": "X.exe" } }"#;
        let x = parse_for(&one(soon), Os::Linux).unwrap().apps.remove(0);
        assert_eq!((x.available_here(), x.not_yet_on()), (false, None));
    }

    #[test]
    fn assets_for_other_systems_are_checked_and_windows_ignored() {
        let entry = |assets: &str| {
            one(&format!(
                r#"{{ "id": "x", "name": "X", "product": "X",
                    "release": {{ "repo": "me/x", "pick": "latest", "asset": "X.exe", "assets": {assets} }} }}"#
            ))
        };
        // Windows always takes `asset`, whatever `assets` says.
        let c = parse_for(&entry(r#"{ "windows": "Other.exe", "linux": "X-linux" }"#), Os::Windows).unwrap();
        assert_eq!(c.apps[0].asset(), Some("X.exe"));
        // A system the hub does not know, or a form it does not read, offers nothing.
        let c = parse_for(&entry(r#"{ "freebsd": "X-bsd", "macos": { "arm64": "X.zip" } }"#), Os::Macos).unwrap();
        assert!(c.skipped.is_empty());
        assert_eq!(c.apps[0].asset(), None);
        // A file name that could leave the app's folder skips the entry.
        let c = parse_for(&entry(r#"{ "linux": "../X" }"#), Os::Linux).unwrap();
        assert_eq!(c.skipped.len(), 1, "{:?}", c.skipped);
    }

    #[test]
    fn actions_take_their_form_for_each_system() {
        let entry = r#"{ "id": "x", "name": "X", "product": "X",
            "release": { "repo": "me/x", "pick": "latest", "asset": "X.exe" },
            "actions": [
                { "id": "data", "label": "Open settings folder", "open": "{AppData}\\X" },
                { "id": "shots", "label": "Screenshots", "open": "{Pictures}\\X",
                  "os": { "macos": null, "linux": { "open": "{UserProfile}\\.x\\shots" } } },
                { "id": "demo", "label": "Demo", "args": ["--demo"],
                  "os": { "linux": { "args": ["--demo", "--x11"] }, "windows": null } },
                { "id": "log", "label": "Log", "os": { "linux": { "open": "{LocalAppData}\\X\\logs" } } },
                { "id": "new", "label": "New", "args": ["--new"], "os": { "macos": "from the future" } }
            ] }"#;
        let actions = |os| {
            let c = parse_for(&one(entry), os).unwrap();
            c.apps[0].actions.iter().map(|a| (a.id.clone(), a.open.clone(), a.args.clone())).collect::<Vec<_>>()
        };
        let open = |id: &str, path: &str| (id.to_string(), Some(path.to_string()), vec![]);
        let start = |id: &str, args: &[&str]| (id.to_string(), None, args.iter().map(|a| a.to_string()).collect());
        // Windows: as written; `os` changes nothing here, as for the hubs before it existed.
        assert_eq!(
            actions(Os::Windows),
            [open("data", r"{AppData}\X"), open("shots", r"{Pictures}\X"), start("demo", &["--demo"]), start("new", &["--new"])]
        );
        assert_eq!(
            actions(Os::Linux),
            [
                open("data", r"{AppData}\X"),
                open("shots", r"{UserProfile}\.x\shots"),
                start("demo", &["--demo", "--x11"]),
                open("log", r"{LocalAppData}\X\logs"),
                start("new", &["--new"]),
            ]
        );
        assert_eq!(actions(Os::Macos), [open("data", r"{AppData}\X"), start("demo", &["--demo"])]);
    }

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
