//! The hub's state (catalog, installed apps, latest releases, running apps, Pro) and the
//! operations the window asks for. The window gets the whole picture as a `Snapshot`,
//! on request and as an `apps-changed` event whenever it changes.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, RwLock};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::catalog::{self, Action, ActionKind, AppEntry, Catalog, CatalogSource, Instances, Status};
use crate::installer::{self, InstallRecord, Source};
use crate::paths;
use crate::platform::Os;
use crate::pro::{Pro, ProView};
use crate::processes;
use crate::proversions::{ProRelease, ProVersions, VersionsError};
use crate::releases::{self, Asset, Github, Release};

pub const HUB_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const EVENT_APPS_CHANGED: &str = "apps-changed";
pub const EVENT_INSTALL_PROGRESS: &str = "install-progress";
const RUNNING_POLL: Duration = Duration::from_millis(1500);
const RELEASE_POLL: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Clone, Default)]
struct ReleaseState {
    release: Option<Release>,
    error: Option<String>,
    stale: bool,
}

pub struct Hub {
    catalog: RwLock<(Catalog, CatalogSource)>,
    records: Mutex<HashMap<String, InstallRecord>>,
    releases: Mutex<HashMap<String, ReleaseState>>,
    running: Mutex<HashMap<String, Vec<u32>>>,
    /// A scan found the running apps changed, and the window has not been told yet.
    running_unseen: AtomicBool,
    busy: Mutex<HashSet<String>>,
    hub_update: Mutex<Option<crate::update::HubUpdate>>,
    pro: Pro,
    pro_versions: ProVersions,
    http: reqwest::Client,
    github: Github,
}

// ---- what the window sees -------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub hub_version: String,
    /// The system the hub runs on: `windows`, `macos` or `linux`.
    pub platform: Os,
    /// A newer Raven Suite, ready to install.
    pub hub_update: Option<crate::update::HubUpdate>,
    pub catalog: CatalogInfo,
    pub apps: Vec<AppView>,
    /// Raven Suite Pro on this PC.
    pub pro: ProView,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogInfo {
    pub source: CatalogSource,
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum InstallState {
    NotInstalled,
    Installed,
    /// Recorded, but the program file is gone.
    Missing,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppView {
    pub id: String,
    pub name: String,
    pub product: String,
    pub tagline: String,
    pub keywords: Vec<String>,
    pub status: Status,
    /// The name of this system (`macOS`, `Linux`) when the app is available but has no program
    /// for it yet: it is coming here later. It then has no actions.
    pub not_yet_on: Option<String>,
    pub accent: Option<String>,
    pub glyph: Option<String>,
    pub repo_url: String,
    pub actions: Vec<ActionView>,
    pub pro: Vec<catalog::ProFeature>,
    /// The app has a Pro version, which the hub installs while Pro is on.
    pub pro_build: bool,
    pub uses: Vec<String>,
    /// What `uses` names, in words: "the PSP's USB connection".
    pub uses_labels: Vec<String>,
    pub install_state: InstallState,
    pub installed: Option<InstalledView>,
    pub latest: Option<LatestView>,
    pub release_error: Option<String>,
    pub release_stale: bool,
    pub update_available: bool,
    pub running: bool,
    pub busy: bool,
    /// The hub version this app needs, if newer than this one.
    pub needs_hub: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionView {
    pub id: String,
    pub label: String,
    pub kind: &'static str,
    pub needs_not_running: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledView {
    pub source: Source,
    pub path: String,
    pub tag: Option<String>,
    /// The tag without the app's prefix, for display.
    pub version: Option<String>,
    pub published_at: Option<String>,
    pub installed_at: u64,
    /// The installed program is the app's Pro version.
    pub pro: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatestView {
    pub tag: String,
    pub version: String,
    pub published_at: Option<String>,
    pub html_url: String,
    pub size: Option<u64>,
    pub has_asset: bool,
    /// This is the app's Pro version.
    pub pro: bool,
}

/// What switching Pro on changed among the installed apps.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProSwitch {
    /// Names of the apps that are now their Pro version.
    pub switched: Vec<String>,
    /// Names of the apps that are open, or could not be changed: an update by hand does it.
    pub waiting: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum LaunchOutcome {
    Started,
    Focused,
    Opened,
    /// Another running app holds an exclusive resource this one uses. Ask, then call again
    /// with `force`.
    Conflict { resource: String, with: Vec<String> },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    id: String,
    received: u64,
    total: u64,
}

// ---- state ------------------------------------------------------------------------------------

impl Hub {
    pub fn new() -> Result<Self, String> {
        let http = reqwest::Client::builder()
            .user_agent(concat!(
                "RavenSuite/",
                env!("CARGO_PKG_VERSION"),
                " (+https://github.com/ryukinouu/raven-suite)"
            ))
            .connect_timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| e.to_string())?;
        let github = Github::new(http.clone(), paths::cache_dir());
        let catalog = catalog::load_initial();
        let records = catalog
            .0
            .apps
            .iter()
            .filter_map(|a| installer::load(&a.id).map(|r| (a.id.clone(), r)))
            .collect();
        Ok(Self {
            catalog: RwLock::new(catalog),
            records: Mutex::new(records),
            releases: Mutex::new(HashMap::new()),
            running: Mutex::new(HashMap::new()),
            running_unseen: AtomicBool::new(false),
            busy: Mutex::new(HashSet::new()),
            hub_update: Mutex::new(None),
            pro: Pro::new(http.clone()),
            pro_versions: ProVersions::new(http.clone(), &crate::pro::service_url()),
            http,
            github,
        })
    }

    pub fn app(&self, id: &str) -> Result<AppEntry, String> {
        self.catalog
            .read()
            .unwrap()
            .0
            .app(id)
            .cloned()
            .ok_or_else(|| format!("Raven Suite does not know an app called \"{id}\"."))
    }

    fn record(&self, id: &str) -> Option<InstallRecord> {
        self.records.lock().unwrap().get(id).cloned()
    }

    fn pids(&self, id: &str) -> Vec<u32> {
        self.running.lock().unwrap().get(id).cloned().unwrap_or_default()
    }

    pub fn snapshot(&self) -> Snapshot {
        let (catalog, source) = self.catalog.read().unwrap().clone();
        let records = self.records.lock().unwrap().clone();
        let releases = self.releases.lock().unwrap().clone();
        let running = self.running.lock().unwrap().clone();
        let busy = self.busy.lock().unwrap().clone();

        let apps = catalog
            .apps
            .iter()
            .map(|app| {
                let record = records.get(&app.id);
                let rel = releases.get(&app.id).cloned().unwrap_or_default();
                let install_state = match record {
                    Some(r) if installer::present(&r.path) => InstallState::Installed,
                    Some(_) => InstallState::Missing,
                    None => InstallState::NotInstalled,
                };
                AppView {
                    id: app.id.clone(),
                    name: app.name.clone(),
                    product: app.product.clone(),
                    tagline: app.tagline.clone(),
                    keywords: app.keywords.clone(),
                    status: app.status,
                    not_yet_on: app.not_yet_on().map(|os| os.name().to_string()),
                    accent: app.accent.clone(),
                    glyph: app.glyph.clone(),
                    repo_url: app.repo_url(),
                    actions: app
                        .actions
                        .iter()
                        .filter(|_| app.not_yet_on().is_none())
                        .map(|a| ActionView {
                            id: a.id.clone(),
                            label: a.label.clone(),
                            kind: match a.kind() {
                                Some(ActionKind::Open) => "open",
                                _ => "start",
                            },
                            needs_not_running: a.needs_not_running(),
                        })
                        .collect(),
                    pro: app.pro.clone(),
                    pro_build: app.release.pro_build,
                    uses: app.uses.clone(),
                    uses_labels: app.uses.iter().map(|u| catalog.resource_label(u)).collect(),
                    install_state,
                    installed: record.map(|r| InstalledView {
                        source: r.source,
                        path: r.path.to_string_lossy().into_owned(),
                        tag: r.tag.clone(),
                        version: r.tag.as_deref().map(|t| app.version_of(t)),
                        published_at: r.published_at.clone(),
                        installed_at: r.installed_at,
                        pro: r.pro,
                    }),
                    latest: rel.release.as_ref().map(|r| LatestView {
                        tag: r.tag.clone(),
                        version: app.version_of(&r.tag),
                        published_at: r.published_at.clone(),
                        html_url: r.html_url.clone(),
                        size: r.asset.as_ref().map(|a| a.size),
                        has_asset: r.asset.is_some(),
                        pro: r.pro,
                    }),
                    release_error: rel.error.clone(),
                    release_stale: rel.stale,
                    update_available: match (record, &rel.release) {
                        (Some(r), Some(release)) => installer::update_available(r, release),
                        _ => false,
                    },
                    running: running.get(&app.id).is_some_and(|p| !p.is_empty()),
                    busy: busy.contains(&app.id),
                    needs_hub: app.needs_newer_hub(HUB_VERSION).map(String::from),
                }
            })
            .collect();
        Snapshot {
            hub_version: HUB_VERSION.to_string(),
            platform: Os::current(),
            hub_update: self.hub_update.lock().unwrap().clone(),
            catalog: CatalogInfo { source, revision: catalog.revision },
            apps,
            pro: self.pro.view(crate::fsutil::now_unix()),
        }
    }

    /// Tells the window, the tray and the Start menu about the current state.
    pub fn emit(&self, handle: &AppHandle) {
        let snapshot = self.snapshot();
        crate::desktop::on_snapshot(handle, &snapshot);
        let _ = handle.emit(EVENT_APPS_CHANGED, snapshot);
    }

    // ---- background work ------------------------------------------------------------------

    /// Looks at the process list again. Returns true if anything changed.
    /// Looks at which apps are running now. A change is remembered until the window is told
    /// (`refresh_running`), so a scan made in the middle of an operation cannot hide it.
    fn scan_running(&self) {
        let targets: Vec<(String, PathBuf)> = self
            .records
            .lock()
            .unwrap()
            .iter()
            .map(|(id, r)| (id.clone(), r.path.clone()))
            .collect();
        let now = processes::running(&targets);
        let mut current = self.running.lock().unwrap();
        if *current != now {
            *current = now;
            self.running_unseen.store(true, Ordering::Release);
        }
    }

    /// Whether an app is open, by the last look at the running programs.
    pub fn is_running(&self, id: &str) -> bool {
        self.running.lock().unwrap().get(id).is_some_and(|pids| !pids.is_empty())
    }

    /// Whether Pro is on, which the window's themes and fonts go by.
    pub fn pro_active(&self) -> bool {
        self.pro.view(crate::fsutil::now_unix()).status == crate::pro::ProStatus::Active
    }

    /// The state after a fresh look at which apps are running.
    pub fn snapshot_now(&self) -> Snapshot {
        self.scan_running();
        self.snapshot()
    }

    pub fn refresh_running(&self, handle: &AppHandle) {
        self.scan_running();
        if self.running_unseen.swap(false, Ordering::AcqRel) {
            self.emit(handle);
        }
    }

    /// Adopts the repository's catalog if it is at least as new as the one in use.
    pub async fn refresh_catalog(&self, handle: &AppHandle) {
        let Ok(Some(remote)) = catalog::fetch_remote(&self.http).await else { return };
        {
            let mut current = self.catalog.write().unwrap();
            if remote.revision < current.0.revision {
                return;
            }
            *current = (remote, CatalogSource::Online);
        }
        // Pick up records of apps that are new in this catalog.
        let ids: Vec<String> =
            self.catalog.read().unwrap().0.apps.iter().map(|a| a.id.clone()).collect();
        {
            let mut records = self.records.lock().unwrap();
            for id in ids {
                if !records.contains_key(&id) {
                    if let Some(r) = installer::load(&id) {
                        records.insert(id, r);
                    }
                }
            }
        }
        self.emit(handle);
    }

    async fn check_release(&self, app: &AppEntry) {
        let state = match self.pro_release(app).await {
            Some(state) => state,
            None => match self.github.release(app).await {
                Ok(got) => ReleaseState { release: Some(got.value), error: None, stale: got.stale },
                Err(e) => ReleaseState { release: None, error: Some(e.to_string()), stale: false },
            },
        };
        self.releases.lock().unwrap().insert(app.id.clone(), state);
    }

    /// The app's Pro version, for a supporter. `None` when the public release is the one to
    /// go by: Pro is not on, the app has no Pro version, or none is out yet. When the licence
    /// service cannot be asked, an installed Pro version keeps what was last known of it (or
    /// says why nothing is), so that the public build is never offered in its place; any
    /// other app goes by its public release meanwhile.
    async fn pro_release(&self, app: &AppEntry) -> Option<ReleaseState> {
        if !app.release.pro_build {
            return None;
        }
        let proof = self.pro.proof(crate::fsutil::now_unix())?;
        match self.pro_versions.releases(&proof, app.os).await {
            Ok(all) => {
                let found = all.get(&app.id)?;
                Some(ReleaseState { release: Some(pro_release(app, found)), error: None, stale: false })
            }
            Err(VersionsError::NotEntitled) => None,
            Err(e) => {
                if !self.record(&app.id).is_some_and(|r| r.pro) {
                    return None;
                }
                let last = self.releases.lock().unwrap().get(&app.id).cloned();
                Some(match last {
                    Some(known) if known.release.as_ref().is_some_and(|r| r.pro) => {
                        ReleaseState { stale: true, ..known }
                    }
                    _ => ReleaseState { release: None, error: Some(e.to_string()), stale: false },
                })
            }
        }
    }

/// Asks whether a newer hub is out. A failed check keeps what the last one found.
    pub async fn check_hub_update(&self, handle: &AppHandle) {
        if let Ok(found) = crate::update::check(handle).await {
            *self.hub_update.lock().unwrap() = found;
            self.emit(handle);
        }
    }

    /// Asks GitHub for the latest release of every app that can be installed here.
    pub async fn check_releases(&self, handle: &AppHandle) {
        let apps: Vec<AppEntry> = self
            .catalog
            .read()
            .unwrap()
            .0
            .apps
            .iter()
            .filter(|a| a.available_here())
            .cloned()
            .collect();
        for app in apps {
            self.check_release(&app).await;
            self.emit(handle);
        }
    }

    /// Renews Pro when it is time to (pro.rs). A renewal that fails leaves Pro as it was; the
    /// Pro page then says why.
    pub async fn renew_pro_if_due(&self, handle: &AppHandle) {
        let features: Vec<String> = {
            let catalog = self.catalog.read().unwrap();
            catalog.0.apps.iter().flat_map(|a| a.pro.iter().map(|f| f.id.clone())).collect()
        };
        if self.pro.renew_if_due(crate::fsutil::now_unix(), &features).await.is_some() {
            self.emit(handle);
        }
    }

    // ---- operations -----------------------------------------------------------------------

    /// Switches Pro on with a licence key.
    pub async fn activate_pro(&self, key: &str) -> Result<(), String> {
        self.pro.activate(key, crate::fsutil::now_unix()).await.map_err(|e| e.to_string())
    }

    /// With Pro on: looks for the apps' versions again and installs the Pro version of every
    /// app that has one out, that the hub itself installed, and that is not open. A copy the
    /// user pointed the hub at is never replaced.
    pub async fn get_pro_versions(&self, handle: &AppHandle) -> ProSwitch {
        let mut done = ProSwitch::default();
        if self.pro.proof(crate::fsutil::now_unix()).is_none() {
            return done;
        }
        self.pro_versions.forget();
        self.check_releases(handle).await;
        let wanted: Vec<AppEntry> = {
            let catalog = self.catalog.read().unwrap();
            let records = self.records.lock().unwrap();
            let releases = self.releases.lock().unwrap();
            catalog
                .0
                .apps
                .iter()
                .filter(|app| {
                    let installed = records.get(&app.id);
                    let latest = releases.get(&app.id).and_then(|s| s.release.as_ref());
                    matches!((installed, latest), (Some(i), Some(l))
                        if i.source == Source::Downloaded && !i.pro && l.pro && l.asset.is_some())
                })
                .cloned()
                .collect()
        };
        for app in wanted {
            match self.install(handle, &app.id).await {
                Ok(()) => done.switched.push(app.name.clone()),
                Err(_) => done.waiting.push(app.name.clone()),
            }
            self.emit(handle);
        }
        done
    }

    /// Renews Pro now, whether or not it is time to.
    pub async fn renew_pro(&self) -> Result<(), String> {
        self.pro.renew(crate::fsutil::now_unix()).await.map_err(|e| e.renewal_text())
    }

    /// Takes Pro off this PC.
    pub async fn remove_pro(&self) -> Result<(), String> {
        self.pro.remove().await.map_err(|e| e.to_string())
    }

    /// What a support ticket carries from this PC: the system, the installed apps with their
    /// versions, and the apps' logs (support.rs).
    pub fn support_info(&self) -> crate::support::SupportInfo {
        use crate::support;
        let apps = self
            .snapshot()
            .apps
            .into_iter()
            .filter(|a| matches!(a.install_state, InstallState::Installed))
            .map(|a| support::AppVersion {
                name: a.product,
                version: a.installed.and_then(|i| i.version.or(i.tag)).unwrap_or_default(),
            })
            .collect();
        support::SupportInfo {
            hub: HUB_VERSION.to_string(),
            os: support::os_description(),
            apps,
            logs: support::collect(support::places(Os::current()), paths::known_folder, support::LOG_CAP),
            who: support::Who::current(),
        }
    }

    /// Sends a support ticket with the hub's HTTP client, the licence service's.
    pub async fn send_ticket(&self, ticket: crate::support::Ticket) -> Result<String, String> {
        crate::support::send(&self.http, ticket).await.map_err(|e| e.to_string())
    }

    /// An error for an app that cannot be installed or used on this system (yet).
    fn ensure_offered(app: &AppEntry) -> Result<(), String> {
        if let Some(os) = app.not_yet_on() {
            return Err(format!("{} is not available on {} yet. It is coming later.", app.name, os.name()));
        }
        if app.status != Status::Available {
            return Err(format!("{} cannot be installed yet.", app.name));
        }
        Ok(())
    }

    fn ensure_closed(&self, app: &AppEntry) -> Result<(), String> {
        self.scan_running();
        if self.pids(&app.id).is_empty() {
            Ok(())
        } else {
            Err(format!("Close {} first.", app.name))
        }
    }

    /// Downloads and installs (or updates) an app from its release.
    pub async fn install(&self, handle: &AppHandle, id: &str) -> Result<(), String> {
        let app = self.app(id)?;
        Self::ensure_offered(&app)?;
        if let Some(min) = app.needs_newer_hub(HUB_VERSION) {
            return Err(format!("{} needs Raven Suite {min} or newer.", app.name));
        }
        self.ensure_closed(&app)?;
        if !self.busy.lock().unwrap().insert(app.id.clone()) {
            return Err(format!("{} is already being installed.", app.name));
        }
        self.emit(handle);
        let result = self.install_inner(handle, &app).await;
        self.busy.lock().unwrap().remove(&app.id);
        result
    }

    async fn install_inner(&self, handle: &AppHandle, app: &AppEntry) -> Result<(), String> {
        // Always ask again: the release may have changed since the last check.
        self.check_release(app).await;
        let state = self.releases.lock().unwrap().get(&app.id).cloned().unwrap_or_default();
        let release = match (state.release, state.error) {
            (Some(r), _) => r,
            (None, Some(e)) => return Err(e),
            (None, None) => return Err("No release found.".into()),
        };
        let asset = release.asset.clone().ok_or_else(|| {
            format!("The release {} has no {} to download.", release.tag, app.asset().unwrap_or("program"))
        })?;
        // A Pro version's address is asked for now: it works for a few minutes only.
        let asset = if release.pro {
            let proof = self
                .pro
                .proof(crate::fsutil::now_unix())
                .ok_or("Pro is not on, so the Pro version cannot be fetched.")?;
            let found = self
                .pro_versions
                .download(&proof, app.os, &app.id, &release.tag)
                .await
                .map_err(|e| e.to_string())?;
            Asset { sha256: found.sha256.or(asset.sha256), ..found }
        } else {
            asset
        };

        let progress_handle = handle.clone();
        let progress_id = app.id.clone();
        let record = installer::download(
            &self.http,
            &installer::app_dir(&app.id),
            &release,
            &asset,
            move |received, total| {
                let _ = progress_handle.emit(
                    EVENT_INSTALL_PROGRESS,
                    Progress { id: progress_id.clone(), received, total },
                );
            },
        )
        .await
        .map_err(|e| e.to_string())?;
        installer::save(&app.id, &record).map_err(|e| format!("Could not save the record: {e}"))?;
        if let Some(old) = self.records.lock().unwrap().insert(app.id.clone(), record.clone()) {
            installer::discard_replaced(&installer::app_dir(&app.id), &old, &record);
        }
        // The new program may have a new icon. Windows goes on showing the old one, in
        // Explorer and on the app's Start-menu shortcut, until it is told to look again.
        #[cfg(windows)]
        {
            let program = record.path.clone();
            let shortcut = crate::desktop::system_integration()
                .then(|| paths::start_menu_dir().join(crate::startmenu::file_name(&app.product)));
            std::thread::spawn(move || crate::startmenu::icon_changed(&program, shortcut.as_deref()));
        }
        Ok(())
    }

    /// Records a copy of the app the user already has, identifying its version by checksum.
    pub async fn locate(&self, id: &str, path: PathBuf) -> Result<(), String> {
        let app = self.app(id)?;
        Self::ensure_offered(&app)?;
        self.ensure_closed(&app)?;
        let hash_path = path.clone();
        let sha256 = tauri::async_runtime::spawn_blocking(move || installer::fingerprint(&hash_path))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
        let known = self.github.all_releases(&app).await.ok().unwrap_or_default();
        // By checksum; a Mac app (a folder) by the version its Info.plist gives, standing for
        // that release's download.
        let found = releases::identify(&known, &sha256).map(|r| (r, sha256.clone())).or_else(|| {
            let version = installer::bundle_version(&path)?;
            let asset = app.asset()?;
            let release = known.iter().find(|r| {
                let shown = app.version_of(&r.tag_name);
                (shown == version || shown == format!("v{version}")) && !r.draft && !r.prerelease
            })?;
            let digest = release.to_release(asset).asset?.sha256?;
            Some((release, digest))
        });
        let record = InstallRecord {
            source: Source::Located,
            path,
            tag: found.as_ref().map(|(r, _)| r.tag_name.clone()),
            published_at: found.as_ref().and_then(|(r, _)| r.published_at.clone()),
            sha256: found.map(|(_, sha)| sha).unwrap_or(sha256),
            installed_at: crate::fsutil::now_unix(),
            pro: false,
        };
        installer::save(&app.id, &record).map_err(|e| format!("Could not save the record: {e}"))?;
        self.records.lock().unwrap().insert(app.id.clone(), record);
        self.scan_running();
        Ok(())
    }

    /// Forgets an app; deletes the program only if the hub downloaded it.
    pub fn remove(&self, id: &str) -> Result<(), String> {
        let app = self.app(id)?;
        self.ensure_closed(&app)?;
        let Some(record) = self.record(id) else { return Ok(()) };
        installer::remove(id, &record).map_err(|e| format!("Could not remove {}: {e}", app.name))?;
        self.records.lock().unwrap().remove(id);
        Ok(())
    }

    /// Starts the app (or, with `action`, runs one of its catalog actions). A single-instance
    /// app that is already running is brought to the front instead.
    pub fn launch(
        &self,
        handle: &AppHandle,
        id: &str,
        action: Option<&str>,
        force: bool,
    ) -> Result<LaunchOutcome, String> {
        let app = self.app(id)?;
        let action: Option<Action> = match action {
            Some(aid) => Some(
                app.actions
                    .iter()
                    .find(|a| a.id == aid)
                    .cloned()
                    .ok_or_else(|| format!("{} has no action \"{aid}\".", app.name))?,
            ),
            None => None,
        };

        Self::ensure_offered(&app)?;
        if let Some(action) = action.as_ref().filter(|a| a.kind() == Some(ActionKind::Open)) {
            let folder = open_target(action)?;
            if !folder.exists() {
                return Err(format!("{} doesn't exist yet.", folder.display()));
            }
            crate::desktop::open_path(handle, &folder)?;
            return Ok(LaunchOutcome::Opened);
        }

        let record = self.record(id).ok_or_else(|| format!("{} is not installed.", app.name))?;
        if !installer::present(&record.path) {
            return Err(format!(
                "{}'s program is missing ({}). Install it again.",
                app.name,
                record.path.display()
            ));
        }
        let args = action.as_ref().map(|a| a.args.clone()).unwrap_or_default();

        self.scan_running();
        let pids = self.pids(id);
        if !pids.is_empty() && app.instances.single() {
            if action.is_some() {
                return Err(format!(
                    "Close {} first: the copy that is running would ignore this.",
                    app.name
                ));
            }
            if processes::focus(&pids, &app.window, &record.path) || cfg!(windows) {
                return Ok(LaunchOutcome::Focused);
            }
            // Linux, where a program cannot bring another's window forward without help the
            // desktop may not offer. An app that keeps itself to one copy shows its window when
            // it is started again; with another, all that can be done is say so.
            if Os::current() == Os::Linux && app.instances == Instances::App {
                processes::launch(&record.path, &[])
                    .map_err(|e| format!("Could not start {}: {e}", app.name))?;
                return Ok(LaunchOutcome::Focused);
            }
            return Err(format!("{} is already open: switch to its window.", app.name));
        }

        if !force {
            if let Some((resource, with)) = self.conflict(&app) {
                return Ok(LaunchOutcome::Conflict { resource, with });
            }
        }

        processes::launch(&record.path, &args)
            .map_err(|e| format!("Could not start {}: {e}", app.name))?;
        self.refresh_running(handle);
        Ok(LaunchOutcome::Started)
    }

    /// The first exclusive resource `app` uses that a running app holds, with those apps' names.
    fn conflict(&self, app: &AppEntry) -> Option<(String, Vec<String>)> {
        let running = self.running.lock().unwrap().clone();
        let guard = self.catalog.read().unwrap();
        let catalog = &guard.0;
        app.uses.iter().find_map(|resource| {
            let with: Vec<String> = catalog
                .apps
                .iter()
                .filter(|other| other.id != app.id && other.uses.contains(resource))
                .filter(|other| running.get(&other.id).is_some_and(|p| !p.is_empty()))
                .map(|other| other.name.clone())
                .collect();
            (!with.is_empty()).then(|| (catalog.resource_label(resource), with))
        })
    }

    pub fn close(&self, handle: &AppHandle, id: &str) -> Result<(), String> {
        let app = self.app(id)?;
        self.refresh_running(handle);
        let pids = self.pids(id);
        if pids.is_empty() {
            return Ok(());
        }
        let program = self.record(id).map(|r| r.path).unwrap_or_default();
        if !processes::close(&pids, &app.window, &program) {
            return Err(format!(
                "{} has no window to close. If it is still starting, try again in a moment.",
                app.name
            ));
        }
        self.refresh_running(handle);
        Ok(())
    }

    pub fn reveal(&self, handle: &AppHandle, id: &str) -> Result<(), String> {
        let record = self.record(id).ok_or("Not installed.")?;
        handle.opener().reveal_item_in_dir(&record.path).map_err(|e| e.to_string())
    }

    /// Opens the release notes of the app's newest release, or the repository's release list.
    pub fn open_releases(&self, handle: &AppHandle, id: &str) -> Result<(), String> {
        let app = self.app(id)?;
        let url = self
            .releases
            .lock()
            .unwrap()
            .get(id)
            .and_then(|s| s.release.as_ref().map(|r| r.html_url.clone()))
            .unwrap_or_else(|| format!("{}/releases", app.repo_url()));
        crate::desktop::open_url(handle, &url)
    }
}

/// A Pro version as the hub keeps a release. Its notes are those of the public release of the
/// same tag.
fn pro_release(app: &AppEntry, found: &ProRelease) -> Release {
    Release {
        tag: found.tag.clone(),
        published_at: found.published_at.clone(),
        prerelease: false,
        html_url: format!("{}/releases/tag/{}", app.repo_url(), found.tag),
        asset: found.asset.as_ref().map(|file| Asset {
            name: file.name.clone(),
            size: file.size,
            download_url: String::new(),
            sha256: file.sha256.clone(),
        }),
        pro: true,
    }
}

/// The folder an `open` action names, preferring the app's own setting when it has one.
fn open_target(action: &Action) -> Result<PathBuf, String> {
    if let Some(pref) = &action.prefer_setting {
        let from_setting = paths::expand(&pref.file)
            .ok()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|json| json.get(&pref.key)?.as_str().map(PathBuf::from))
            .filter(|p| p.is_absolute() && p.is_dir());
        if let Some(path) = from_setting {
            return Ok(path);
        }
    }
    paths::expand(action.open.as_deref().unwrap_or_default())
}

#[cfg(test)]
pub mod testing {
    //! Small views of apps for tests of what is built from a snapshot.
    use super::*;

    pub fn app_view(id: &str, name: &str) -> AppView {
        AppView {
            id: id.into(),
            name: name.into(),
            product: name.into(),
            tagline: String::new(),
            keywords: vec![],
            status: Status::Available,
            not_yet_on: None,
            accent: None,
            glyph: None,
            repo_url: String::new(),
            actions: vec![],
            pro: vec![],
            pro_build: false,
            uses: vec![],
            uses_labels: vec![],
            install_state: InstallState::NotInstalled,
            installed: None,
            latest: None,
            release_error: None,
            release_stale: false,
            update_available: false,
            running: false,
            busy: false,
            needs_hub: None,
        }
    }

    pub fn snapshot(apps: Vec<AppView>) -> Snapshot {
        Snapshot {
            hub_version: HUB_VERSION.into(),
            platform: Os::current(),
            hub_update: None,
            catalog: CatalogInfo { source: CatalogSource::Bundled, revision: 1 },
            apps,
            pro: ProView::none(),
        }
    }
}

/// Starts the hub's background work: catalog and release checks and Pro's renewal now and
/// every few hours, and a look at the process list every 1.5 s.
pub fn start_background(handle: AppHandle) {
    let checks = handle.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let hub = checks.state::<Hub>();
            hub.refresh_catalog(&checks).await;
            hub.check_releases(&checks).await;
            hub.check_hub_update(&checks).await;
            hub.renew_pro_if_due(&checks).await;
            tokio::time::sleep(RELEASE_POLL).await;
        }
    });
    std::thread::spawn(move || loop {
        handle.state::<Hub>().refresh_running(&handle);
        std::thread::sleep(RUNNING_POLL);
    });
}
