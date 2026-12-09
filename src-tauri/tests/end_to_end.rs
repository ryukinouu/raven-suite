//! The real apps, without the hub's window. Run when asked for:
//!
//!     cargo test --test end_to_end -- --ignored --test-threads=1
//!
//! * `*_runs_and_closes` (Windows): copies a build of the app into a scratch folder (never the
//!   real installation), starts it, finds it running and finds its window, then closes it the
//!   way its close button would. Opens the app's window for a few seconds. The builds are taken
//!   from the sibling repositories' `dist` folders, or from RAVEN_E2E_PROJECT_EXE and
//!   RAVEN_E2E_READ_EXE.
//! * `releases_are_published`: checks that every app available on this system has a release
//!   with its program for this system and a checksum in the public releases repository, then
//!   downloads one and checks it. Run it after publishing.

use std::path::PathBuf;
use std::sync::OnceLock;
#[cfg(windows)]
use std::time::{Duration, Instant};

use raven_suite_lib::catalog;
#[cfg(windows)]
use raven_suite_lib::catalog::AppEntry;
use raven_suite_lib::installer;
use raven_suite_lib::paths;
#[cfg(windows)]
use raven_suite_lib::processes;
use raven_suite_lib::releases::Github;

fn scratch_home() -> &'static PathBuf {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    HOME.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("raven-suite-e2e-{}", std::process::id()));
        std::env::set_var(paths::HOME_OVERRIDE_VAR, &dir);
        dir
    })
}

#[cfg(windows)]
fn entry(id: &str) -> AppEntry {
    catalog::bundled().app(id).cloned().unwrap()
}

/// A local build of the app, copied to where the hub would install it.
#[cfg(windows)]
fn local_build(app: &AppEntry, env: &str, sibling: &str) -> PathBuf {
    scratch_home();
    let source = std::env::var_os(env).map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join(sibling)
    });
    assert!(source.is_file(), "no build at {} (set {env})", source.display());
    let dir = installer::app_dir(&app.id);
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join(&app.release.asset);
    std::fs::copy(&source, &target).unwrap();
    target
}

#[cfg(windows)]
fn wait_until(timeout: Duration, mut done: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    false
}

/// Starts the app, waits for its window, checks what the hub would see, closes it.
/// Returns the processes it ran as.
#[cfg(windows)]
fn run_and_close(app: &AppEntry, exe: &PathBuf) -> Vec<u32> {
    let targets = vec![(app.id.clone(), exe.clone())];
    let pids_now = || processes::running(&targets).remove(&app.id).unwrap_or_default();
    assert!(pids_now().is_empty(), "{} is already running from the scratch folder", app.name);

    let started = processes::launch(exe, &[]).expect("launch");
    let has_window = wait_until(Duration::from_secs(90), || {
        processes::main_window(&pids_now(), &app.window).is_some()
    });
    assert!(
        has_window,
        "{}'s window did not appear (is another copy of it already open?)",
        app.name
    );

    let pids = pids_now();
    assert!(pids.contains(&started), "started {started}, found {pids:?}");
    let window = processes::main_window(&pids, &app.window).unwrap();
    let described = app.window.title.as_ref().is_none_or(|t| window.title == *t)
        && app.window.class.as_ref().is_none_or(|c| window.class.eq_ignore_ascii_case(c));
    if !described {
        // The hub still finds the window (any visible titled one), but the catalog is out of
        // step with this build: e.g. a build of PSP-Journal from before it had that name says
        // "AO3-PSP".
        eprintln!(
            "warning: {} window is class {:?}, title {:?}; the catalog expects {:?}",
            app.name, window.class, window.title, app.window
        );
    }

    let closed = processes::close(&pids, &app.window, exe);
    if !closed {
        let _ = std::process::Command::new("taskkill").args(["/F", "/T", "/PID", &started.to_string()]).status();
    }
    assert!(closed, "WM_CLOSE was not delivered");
    assert!(
        wait_until(Duration::from_secs(30), || pids_now().is_empty()),
        "{} did not exit after being asked to close",
        app.name
    );
    pids
}

#[cfg(windows)]
#[test]
#[ignore = "opens PSP-Projector's window"]
fn project_runs_and_closes() {
    let app = entry("project");
    let exe = local_build(&app, "RAVEN_E2E_PROJECT_EXE", "PSP-Projector/dist/PSP-Projector.exe");
    let pids = run_and_close(&app, &exe);
    assert_eq!(pids.len(), 1, "PSP-Projector is one process: {pids:?}");
}

#[cfg(windows)]
#[test]
#[ignore = "opens PSP-Journal's window"]
fn read_runs_as_two_processes_and_closes() {
    let app = entry("read");
    let exe = local_build(&app, "RAVEN_E2E_READ_EXE", "PSP-Journal/dist/PSP-Journal.exe");
    let pids = run_and_close(&app, &exe);
    // PyInstaller one-file: a bootloader and the app, both running PSP-Journal.exe.
    assert_eq!(pids.len(), 2, "PSP-Journal is two processes: {pids:?}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the public releases repository"]
async fn releases_are_published() {
    scratch_home();
    let client = reqwest::Client::builder().user_agent("RavenSuite-tests").build().unwrap();
    let github = Github::new(client.clone(), paths::cache_dir());
    let catalog = catalog::bundled();
    let mut smallest = None;
    for app in catalog.apps.iter().filter(|a| a.available_here()) {
        let release = github
            .release(app)
            .await
            .unwrap_or_else(|e| panic!("{}: {e}", app.id))
            .value;
        let asset = release
            .asset
            .clone()
            .unwrap_or_else(|| panic!("{}: {} has no {}", app.id, release.tag, app.asset().unwrap_or_default()));
        assert!(asset.sha256.is_some(), "{}: {} has no checksum", app.id, asset.name);
        println!("{}: {} ({} bytes)", app.id, release.tag, asset.size);
        if smallest.as_ref().is_none_or(|(_, _, a): &(_, _, raven_suite_lib::releases::Asset)| asset.size < a.size) {
            smallest = Some((app.clone(), release.clone(), asset));
        }
    }
    let Some((app, release, asset)) = smallest else {
        assert!(!cfg!(windows), "every app is available on Windows");
        println!("No app is available on this system yet.");
        return;
    };
    let record = installer::download(&client, &installer::app_dir(&app.id), &release, &asset, |_, _| {})
        .await
        .expect("download");
    assert_eq!(Some(record.sha256), asset.sha256);
}
