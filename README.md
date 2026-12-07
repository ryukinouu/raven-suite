# Raven Suite

One place on Windows to find, install, update and launch the PSP tools, and to run them side by
side.

| In the hub | Program | |
|---|---|---|
| **Project** | PSP-Projector | Your PSP's screen and sound in a window on your PC, over the USB cable |
| **Read** | AO3-PSP | Download stories from Archive of Our Own and read them offline on your PSP |
| **Connect** | PSP-Connect | Multiplayer over the internet, through the USB cable (in development) |

The apps stay programs of their own: each works without the hub and keeps its own settings.

## Download

[**RavenSuite-Setup.exe**](https://github.com/ryukinouu/raven-suite/releases/latest/download/RavenSuite-Setup.exe)
for Windows 10 and 11 (64-bit). It installs for your account only and needs no administrator
rights. The installer is not code-signed yet, so Windows SmartScreen may say it does not know it:
choose *More info*, then *Run anyway*.

Raven Suite updates itself: when a new version is out, the bottom of its window offers it.

## What it does today

- Installs an app from its release, after checking the download against the SHA-256 GitHub
  publishes for it, or uses a copy you already have (its version is recognised by checksum).
- Shows which apps are running, whoever started them, and starts several at once. *Launch* on
  an app that is already open brings its window forward instead of starting a second copy.
- Warns before starting an app that needs something another running app holds, such as the
  PSP's USB connection.
- Tells you when a newer release is out, and updates the app when it is closed.
- Searches apps and their actions: `Ctrl K`, then e.g. "demo" or "ao3", and Enter. From any
  other program, `Ctrl+Alt+R` opens the hub with the search box ready.
- Lives in the notification area: closing the window keeps it there, and its icon's menu starts
  or shows each installed app.
- Puts each installed app in the Start menu (under Raven Suite, with the app's own name and icon),
  and can start with Windows. All of this can be changed in Settings.
- Keeps itself up to date: updates are signed, and the hub installs only those signed with this
  project's key.

## Command line

```
raven-suite.exe --launch project   start an app through the hub (what the Start-menu shortcuts run)
raven-suite.exe --search           open the hub with the search box ready
raven-suite.exe --hidden           start in the notification area (what start-with-Windows runs)
```

A second start hands its command line to the hub that is already running.

## Developing

Needs Node.js, Rust (`rustup`, MSVC toolchain) and the Visual Studio Build Tools (C++
workload). The WebView2 runtime is part of Windows 11.

```sh
npm install
npm run tauri dev          # the hub, reloading as you edit
npm run check              # type-check the interface
npm test                   # interface tests (Node's test runner)
cd src-tauri && cargo test # core tests
npm run tauri build        # release build and per-user installer (src-tauri/target/release/bundle)
```

To keep Cargo's build folder out of a synced folder such as OneDrive, point `build.target-dir`
elsewhere in a local `.cargo/config.toml` (ignored by git).

### Tests that use the real apps

```sh
cd src-tauri
cargo test --test end_to_end -- --ignored --test-threads=1
```

- `project_runs_and_closes`, `read_runs_as_two_processes_and_closes` copy a build of each app
  (the sibling repositories' `dist` folders, or `RAVEN_E2E_PROJECT_EXE` / `RAVEN_E2E_READ_EXE`)
  into a scratch folder, start it, find it and its window, and close it. Their windows appear
  for a few seconds.
- `releases_are_published` checks that every available app has a release with its program and
  a checksum in `ryukinouu/raven-suite-releases`, and downloads one. Run it after publishing.

### Trying installs without publishing

`tools/fake-releases.mjs` answers like GitHub's release API but serves local builds:

```sh
node tools/fake-releases.mjs
# in another terminal: a debug build, pointed at it, with its data in a scratch folder
$env:RAVEN_SUITE_GITHUB_API = "http://127.0.0.1:4710"
$env:RAVEN_SUITE_HOME = "$env:TEMP\raven-suite-try"
npm run tauri dev
```

Release builds ignore `RAVEN_SUITE_GITHUB_API`. `RAVEN_SUITE_HOME` keeps everything the hub
writes in one folder instead of `%LOCALAPPDATA%\Raven Suite` and `%APPDATA%\Raven Suite`; the
Start-menu shortcuts then go to `<home>\start-menu` and the start-with-Windows entry to
`HKCU\Software\Raven Suite (test)\Run`. Without it, development builds save the settings but leave
the real Start menu and start-up list alone.

### Trying a hub update

Release builds only accept updates over HTTPS from this repository. Debug builds also take a
local `latest.json` (`RAVEN_SUITE_UPDATE_URL=http://127.0.0.1:…/latest.json`), so an update can
be tried end to end with two debug installers (`npx tauri build --debug --bundles nsis`) and
`tools/latest-json.mjs`. The signature is checked either way.

## Releasing the hub

1. Raise the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`
   (`cargo test` checks they agree) and commit.
2. Tag it with what changed, and push the tag:
   ```sh
   git tag -a v0.2.0 -m "What changed, in a sentence or a list"
   git push origin v0.2.0
   ```
3. GitHub Actions tests it, builds the installer, signs the update and publishes the release with
   `RavenSuite-Setup.exe` and `latest.json`. Installed hubs see the update within six hours, or
   at their next start.

The update signing key is the repository secret `TAURI_SIGNING_PRIVATE_KEY` (and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` if it has one). Its public half is in `tauri.conf.json`.
Keep a copy of the key somewhere safe: without it, installed hubs cannot be updated.

## Adding an app

Add an entry to [`catalog/apps.json`](catalog/apps.json) and raise its `revision`. Hubs that are
already installed fetch the catalog from this repository, so the new card appears without a new
hub release; an entry an older hub cannot read is skipped, not fatal. The fields are described
in [docs/catalog.md](docs/catalog.md); `cargo test` checks the catalog.

## Licence

The hub's code is under the [MIT licence](LICENSE). That covers the code only: the Raven Suite
name and logo are not licensed for other products, and the apps the hub installs (PSP-Projector,
AO3-PSP, PSP-Connect) have their own terms.

## Layout

```
catalog/apps.json   the apps: names, releases, windows, actions, Pro features
docs/               the catalog format
src/                interface (Svelte 5, TypeScript)
src-tauri/src/      core (Rust): catalog, releases, installer, processes, hub state, tray,
                    search keys, Start menu, start-up, settings, Win32 calls
src-tauri/tests/    end-to-end tests with the real apps
tools/              fake-releases.mjs for trying installs locally; latest-json.mjs for releases
.github/workflows/  tests on every push; a v* tag builds and publishes a release
```
