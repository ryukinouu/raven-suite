# The catalog

[`catalog/apps.json`](../catalog/apps.json) lists every app the hub shows. A copy is compiled into
the hub; the hub also fetches the current one from this repository and caches it, and uses
whichever has the higher `revision`. New app cards therefore need no hub release.

Each entry is read on its own: an entry an older hub does not understand (a new kind of release, a
newer `schema`) is skipped, and unknown fields and values are ignored. `cargo test` (in
`src-tauri`) checks the bundled catalog.

## Fields

| Field | Meaning |
|---|---|
| `schema`, `revision` | Format version (raise only for changes old hubs would misread); content version (raise on every change) |
| `resources` | Exclusive resources apps can claim, and how to name them to the user, e.g. `"psp-usb-link": "the PSP's USB connection"` |
| `id`, `name`, `product` | Stable key; name in the hub; the product's own name (also the Start-menu shortcut's name) |
| `tagline`, `keywords`, `accent` | Card text, search words, the app's colour (`#rrggbb`) |
| `glyph` | The app's icon: the name of a drawing in `src/lib/Icon.svelte` (`cast`, `book`, `players`, `folder`). A hub without that drawing shows the app's initial |
| `status` | `available` or `coming-soon` |
| `min_hub` | Oldest hub version that can handle the app; older hubs say "Update Raven Suite" |
| `release.repo`, `release.asset` | Public GitHub repository and the file to download: the Windows program |
| `release.assets` | The programs for the other systems, by system: `{ "macos": "PSP-Journal-macos.zip", "linux": "PSP-Journal-linux-x86_64" }` (see below) |
| `release.pro_build` | `true` for an app that has a Pro version. A hub with Pro on asks the licence service for it and installs it in place of the public one; it carries the same tags and file names. Left out, the app has one version |
| `release.pick` | `{ "prefix": "project-" }` newest release with that tag prefix (not pre-releases), `{ "tag": "read-latest" }` one fixed tag, or `"latest"` for a repository holding one app |
| `instances` | `app` (the app keeps itself to one copy), `hub` (the hub does), `many` |
| `window` | `class` and/or `title` of the main window; any visible titled window is the fallback |
| `uses` | Exclusive resources the app holds while running; starting a second app that uses one asks first |
| `actions` | `args` to start with (`needs: "not-running"`), or a folder to `open` (`{Documents}`, `{Pictures}`, `{AppData}`, `{LocalAppData}`, `{Downloads}`, `{Desktop}`, `{UserProfile}`, resolved through Windows so moved folders are followed; `prefer_setting` reads the app's own setting first). `os` gives an action another form on macOS or Linux (see below) |
| `pro` | Pro features: `id`, `label`, `description` |

Versions are shown without the prefix: `project-v0.2.0` is *v0.2.0*, and a fixed tag such as
`read-latest` is shown by date, *Build of Dec 7, 2026*.

## macOS and Linux

Hubs from 0.4.0 also run on macOS and Linux. Everything above is written for Windows, which is
what hubs before 0.4.0 read; those hubs ignore the two fields below, so nothing changes for them.

An app is installed on macOS or Linux only when `release.assets` names a program for that system
(`macos`, `linux`). Without one, the hub there shows the app as *not on macOS yet* or *not on
Linux yet*: it is coming later. The programs:

| System | The file | Installed as |
|---|---|---|
| Linux | A program or an AppImage (`PSP-Manager-linux-x86_64.AppImage`) | `~/.local/share/Raven Suite/apps/<id>/<file>`, made executable |
| macOS | A zip holding the app, made with `ditto -c -k --keepParent PSP-Journal.app PSP-Journal-macos.zip` | `~/Library/Application Support/Raven Suite/apps/<id>/PSP-Journal.app`, unzipped with `ditto` and let out of quarantine |

The `{Token}` folders of `open` are the same folders on every system: `{AppData}` is
`~/Library/Application Support` on macOS and `$XDG_CONFIG_HOME` (`~/.config`) on Linux,
`{LocalAppData}` is `~/Library/Application Support` and `$XDG_DATA_HOME` (`~/.local/share`),
`{Documents}`, `{Pictures}`, `{Downloads}` and `{Desktop}` are the user's folders of those names
(on Linux as `xdg-user-dirs` has them), and `{UserProfile}` is the home folder. A `\` in a path
becomes `/`.

An action that must differ on another system has an `os` object, by system: the `open`, `args`
(and `prefer_setting`) it has there, or `null` where it is not offered.

```json
{ "id": "log", "label": "Open log folder", "open": "{LocalAppData}\\PSP-Connect",
  "os": { "macos": { "open": "{UserProfile}\\Library\\Logs\\PSP-Connect" }, "linux": null } }
```

`cargo test` checks the catalog for all three systems, and `tests/old_hubs.rs` checks that hub
0.3.1 reads a catalog with these fields as it reads one without them.

## Releases

The apps' downloads are published in
[`ryukinouu/raven-suite-releases`](https://github.com/ryukinouu/raven-suite-releases). The hub
checks each download against the SHA-256 GitHub publishes for it, and recognises a copy the user
already has by its checksum.

## Adding an app

1. Publish a release with the app's program to the releases repository.
2. Add an entry to `catalog/apps.json` and raise `revision`.
3. Run `cargo test` in `src-tauri`, then push. Hubs already installed pick up the new card the next
   time they check (at start and every six hours).
