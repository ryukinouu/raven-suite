//! Every installed hub reads catalog/apps.json from this repository's `main`, hubs from before
//! 0.4.0 included, which were Windows only and know nothing of macOS or Linux. These tests read
//! the catalog with the reader of hub 0.3.1, unchanged (tests/compat), and check that such a hub
//! sees exactly what it saw before: the same apps, programs and actions.

#[allow(dead_code)]
#[path = "compat/catalog_0_3_1.rs"]
mod old;

use raven_suite_lib::catalog;
use raven_suite_lib::platform::Os;
use serde_json::Value;

const CATALOG: &str = include_str!("../../catalog/apps.json");
/// The catalog once PSP-Journal and PSP-Manager publish their macOS and Linux builds.
const PROPOSED: &str = include_str!("fixtures/apps-with-macos-and-linux.json");

/// What a hub before 0.4.0 makes of a catalog, and what this hub makes of it on Windows, are
/// the same apps with the same programs and actions.
fn same_on_windows(text: &str) {
    let before = old::parse(text).expect("an old hub reads the catalog");
    assert!(before.skipped.is_empty(), "an old hub skips {:?}", before.skipped);
    let now = catalog::parse_for(text, Os::Windows).unwrap();
    assert!(now.skipped.is_empty(), "{:?}", now.skipped);
    assert_eq!(before.revision, now.revision);
    let ids = |apps: Vec<&str>| apps.join(",");
    assert_eq!(
        ids(before.apps.iter().map(|a| a.id.as_str()).collect()),
        ids(now.apps.iter().map(|a| a.id.as_str()).collect())
    );
    for (old, new) in before.apps.iter().zip(&now.apps) {
        assert_eq!(Some(old.release.asset.as_str()), new.asset(), "{}", old.id);
        assert_eq!(old.release.repo, new.release.repo);
        let old_actions: Vec<_> = old.actions.iter().map(|a| (&a.id, &a.args, &a.open)).collect();
        let new_actions: Vec<_> = new.actions.iter().map(|a| (&a.id, &a.args, &a.open)).collect();
        assert_eq!(old_actions, new_actions, "{}", old.id);
        assert_eq!(old.status as u8, new.status as u8, "{}", old.id);
    }
}

#[test]
fn old_hubs_read_todays_catalog_as_before() {
    same_on_windows(CATALOG);
}

#[test]
fn old_hubs_read_the_catalog_with_macos_and_linux_programs_as_before() {
    same_on_windows(PROPOSED);
}

/// The proposed catalog is catalog/apps.json with programs for macOS and Linux and a new revision, and
/// nothing else changed. (Once catalog/apps.json has them too, this still holds.)
#[test]
fn the_proposal_only_adds_programs() {
    fn without_assets(text: &str) -> Value {
        let mut root: Value = serde_json::from_str(text).unwrap();
        root.as_object_mut().unwrap().remove("revision");
        for app in root["apps"].as_array_mut().unwrap() {
            app["release"].as_object_mut().unwrap().remove("assets");
        }
        root
    }
    assert_eq!(without_assets(CATALOG), without_assets(PROPOSED));
    let revision = |text: &str| serde_json::from_str::<Value>(text).unwrap()["revision"].as_u64().unwrap();
    assert!(revision(PROPOSED) > revision(CATALOG) || CATALOG == PROPOSED, "raise the revision");
}

/// The fields this hub added, in any form, never make an old hub skip an entry or an action.
#[test]
fn new_fields_are_ignored_by_old_hubs() {
    let text = r#"{ "schema": 1, "revision": 3, "apps": [
        { "id": "x", "name": "X", "product": "X",
          "release": { "repo": "me/x", "pick": "latest", "asset": "X.exe",
                       "assets": { "linux": "X-linux", "macos": { "arm64": "X.zip" } } },
          "actions": [
            { "id": "a", "label": "A", "open": "{AppData}\\X", "os": { "linux": { "open": "{AppData}\\x" }, "macos": null } },
            { "id": "b", "label": "B", "os": { "linux": { "args": ["--b"] } } }
          ] } ] }"#;
    let c = old::parse(text).unwrap();
    assert!(c.skipped.is_empty(), "{:?}", c.skipped);
    assert_eq!(c.apps[0].release.asset, "X.exe");
    // The Linux-only action has neither `open` nor `args` there, so an old hub drops it.
    let ids: Vec<_> = c.apps[0].actions.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["a"]);
}
