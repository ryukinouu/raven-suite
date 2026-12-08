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
| `release.repo`, `release.asset` | Public GitHub repository and the file to download |
| `release.pick` | `{ "prefix": "project-" }` newest release with that tag prefix (not pre-releases), `{ "tag": "read-latest" }` one fixed tag, or `"latest"` for a repository holding one app |
| `instances` | `app` (the app keeps itself to one copy), `hub` (the hub does), `many` |
| `window` | `class` and/or `title` of the main window; any visible titled window is the fallback |
| `uses` | Exclusive resources the app holds while running; starting a second app that uses one asks first |
| `actions` | `args` to start with (`needs: "not-running"`), or a folder to `open` (`{Documents}`, `{Pictures}`, `{AppData}`, `{LocalAppData}`, `{Downloads}`, `{Desktop}`, `{UserProfile}`, resolved through Windows so moved folders are followed; `prefer_setting` reads the app's own setting first) |
| `pro` | Pro features: `id`, `label`, `description` |

Versions are shown without the prefix: `project-v0.2.0` is *v0.2.0*, and a fixed tag such as
`read-latest` is shown by date, *Build of Dec 7, 2026*.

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
