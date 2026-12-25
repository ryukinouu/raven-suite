# Raven Suite

A desktop hub for Windows, macOS and Linux that installs, updates and starts six apps for the PSP.
Each app is a program and a repository of its own. Downloads are at
[raven-suite.com](https://raven-suite.com/), and [docs/using.md](docs/using.md) is the guide to
using it. This page is about the code: how it works, how to build it, and how to change it.

| In the hub | Repository | What it does |
|---|---|---|
| Project | [PSP-Projector](https://github.com/ryukinouu/PSP-Projector) | The PSP's screen and sound in a window on the PC, over the USB cable |
| Connect | [PSP-Connect](https://github.com/ryukinouu/PSP-Connect) | Ad hoc multiplayer over the internet, through the USB cable |
| Control | [PSP-Controller](https://github.com/ryukinouu/PSP-Controller) | The PSP as a controller for PC games, with the game shown on its screen |
| Manage | [PSP-Manager](https://github.com/ryukinouu/PSP-Manager) | The memory stick's games, saves and plugins; dropped files go where they belong |
| Read | [PSP-Journal](https://github.com/ryukinouu/PSP-Journal) | Ebooks, manga, webtoons and AO3 fanfiction, offline on the PSP |
| Calibrate | [PSP-Calibrate](https://github.com/ryukinouu/PSP-Calibrate) | A drifting analog stick, corrected by a plugin on the PSP |

The apps work without the hub and keep their own settings. Each repository's README says how
that app works and how to build it.

## How it works

### Tauri and Svelte

The hub is a [Tauri 2](https://tauri.app) app: a core in Rust, and an interface drawn by the web
view the system already has (WebView2 on Windows, WebKit on macOS and Linux). No browser ships
inside it, as one does with Electron, so the Windows installer is about 3 MB, and the core calls
each system's own interfaces for what the hub does: processes, the tray, the Start menu, start-up,
search keys and links.

The interface is [Svelte 5](https://svelte.dev) with TypeScript. Svelte compiles its components to
plain JavaScript when the hub is built, so no framework runs in the window and nothing of it needs
to be on the user's computer. Its reactive state suits a window that mostly shows what the core
reports: installs, downloads, running apps and updates. The interface's stylesheet,
[`src/theme.css`](src/theme.css), styles the website too.

The core owns everything that touches the system; the interface asks it through Tauri commands
([`src-tauri/src/commands.rs`](src-tauri/src/commands.rs)) and redraws when the core sends the
hub's state. In a browser, a stand-in for the core plays that part (see
[Working on the interface in a browser](#working-on-the-interface-in-a-browser)).

### The catalog

The hub's list of apps is [`catalog/apps.json`](catalog/apps.json): names, colours and icons,
where each app's releases are, the program for each system, its window, its actions and its Pro
features. Installed hubs read it from this repository's `main` branch, so an app can be added or
changed without a new hub; a hub that cannot read an entry skips it. The format is in
[docs/catalog.md](docs/catalog.md), and `cargo test` checks the catalog.

### Installing and running apps

- An app is downloaded from its release in
  [raven-suite-releases](https://github.com/ryukinouu/raven-suite-releases) and checked against
  the SHA-256 GitHub publishes for it. It goes into the hub's own folders, never a system folder,
  so the hub can replace it when it updates; the folders for each system are in
  [docs/using.md](docs/using.md#on-macos-and-linux).
- The hub finds running apps by the program each process runs, whoever started them, so it
  knows what is open without the apps telling it.
- Before starting an app, it warns when another running app holds something the app needs, such
  as the PSP's USB connection.
- An app is updated only while it is closed.

### What the apps tell the hub

Project and Connect tell the hub which game the PSP is running, and Manage which games are on
the memory stick, for Discord's Rich Presence. They do it through small files in the hub's
settings folder (`%APPDATA%\Raven Suite`; on macOS and Linux, the folder named in
[docs/using.md](docs/using.md#on-macos-and-linux)), which are the whole contract: a change to a
file's shape touches the apps' repositories too. An app writes there only where the folder
exists, so nothing is made on a computer without the hub.

| File | Written by | Holds |
|---|---|---|
| `presence/project.json`, `presence/connect.json` | Project and Connect, while they know the game the PSP runs; removed when they no longer do | `{ "v": 1, "id": "ULUS10391", "title": "…" or null, "since": 1797200000 }`: the game's product code, its name if the app has it, and when it was first seen (Unix seconds) |
| `games.json` | Manage, each time it reads a memory stick | `{ "v": 1, "at": 1797200000, "games": [ { "id": "ULUS10391", "title": "…" } ] }` |

The hub reads an app's file only while that app is running, and gives a code without a name the
name `games.json` has for it. [`src-tauri/src/presence.rs`](src-tauri/src/presence.rs) is the
whole of it. The hub itself sends nothing over the internet for this: what leaves the computer is
what Discord does with its own profile.

### Pro

Pro is optional: one payment, of any amount, that unlocks extra features in the apps (the `pro`
lists in [`catalog/apps.json`](catalog/apps.json)) and the hub's themes and fonts. Its code is
open like everything else here.

Pro has been on sale since hub 0.3.0. Two settings turn it on, and `npm test` fails unless they
agree: `available` in [`src/lib/pro.ts`](src/lib/pro.ts) and
`CHECKOUT_URL`, the address of the checkout page, in [`website/site.js`](website/site.js).
`cargo test` also fails if `available` is on while the licence service's address (`SERVICE_URL`
in [`src-tauri/src/pro.rs`](src-tauri/src/pro.rs)) is still the placeholder.

How it works:

1. A supporter buys Pro on Gumroad and gets a licence key with the receipt.
2. On the hub's Pro page they enter the key (or open a `ravensuite://activate?key=…` link, after
   which the hub asks before using the key). The hub sends the key and this PC's device ID to
   the [licence service](licence-service), which checks the key with Gumroad and answers with
   an entitlement signed with Ed25519.
3. The hub verifies the entitlement with the public key built into it and saves it as
   `%APPDATA%\Raven Suite\entitlement.json` (on macOS and Linux, in the hub's settings folder),
   and the key beside it in `licence.json`, which only the hub reads.
4. Project, Read, Connect and Control each have a Pro version, which holds their Pro features
   (`release.pro_build` in the catalog). Its code is in the app's repository, in the folder
   `pro`, and it is released in `raven-suite-pro-releases`. While Pro is on, the hub shows its
   entitlement to the licence service, is told which Pro versions there are and where to
   download one (an address at GitHub that works for a few minutes), and installs it in place
   of the version everyone gets. An app's page
   says which of the two is installed.
5. A Pro version reads `entitlement.json`, verifies it with the same public key and unlocks
   its Pro features. [docs/entitlement.md](docs/entitlement.md) is that contract. Without a
   valid entitlement it works as the version everyone gets.
6. An entitlement lasts 30 days. The hub renews it when it is more than 3 days old, at its start
   and every six hours while the PC is online, so Pro keeps working for a month offline. A
   refunded purchase is not renewed.

## Layout

```
catalog/apps.json   the apps: names, releases, windows, actions, Pro features
docs/               the catalog format; the Pro entitlement the apps read; using.md, the guide
src/                interface (Svelte 5, TypeScript); theme.css is the look, shared with the website;
                    themes.css and fonts.css are the looks supporters choose (assets/fonts)
website/            the page that presents Raven Suite and Pro
src-tauri/src/      core (Rust): catalog, releases, installer, processes, hub state, tray,
                    search keys, Start menu, start-up, settings, Pro, Win32 calls; platform.rs
                    for what differs on macOS and Linux; presence.rs for Discord
src-tauri/tests/    end-to-end tests with the real apps; old_hubs.rs, the catalog as 0.3.1 reads it
licence-service/    the Cloudflare Worker that checks licence keys and signs entitlements
raven-bot/          Raven, the Cloudflare Worker that posts support tickets on Discord and gives
                    new members of the Discord server the Community role
tools/              fake-releases.mjs and fake-licence.mjs for trying installs and Pro locally;
                    latest-json.mjs for releases; site-theme.mjs and site-shots.mjs for the website;
                    make-fonts.py for the fonts
.github/workflows/  tests on every push (Windows, macOS, Linux); a v* tag builds and publishes a
                    release for the three; the website
```

## Developing

Needs Node.js and Rust (`rustup`), and on Windows the MSVC toolchain and the Visual Studio Build
Tools (C++ workload); the WebView2 runtime is part of Windows 11. On macOS, Xcode's command line
tools. On Linux (Ubuntu 22.04 or newer), `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev
librsvg2-dev libxdo-dev libssl-dev`.

```sh
npm install
npm run tauri dev          # the hub, reloading as you edit
npm run check              # type-check the interface
npm test                   # interface tests (Node's test runner)
cd src-tauri && cargo test # core tests
npm run tauri build        # release build and per-user installer (src-tauri/target/release/bundle)
```

`npm run tauri build` makes this system's bundle: the installer on Windows, the app and the `.dmg`
on macOS (`--target universal-apple-darwin` for both kinds of Mac), the AppImage on Linux
(with `LINUXDEPLOY_EXCLUDED_LIBRARIES="libwayland-*" NO_STRIP=true`, as CI builds it).

To keep Cargo's build folder out of a synced folder such as OneDrive, point `build.target-dir`
elsewhere in a local `.cargo/config.toml` (ignored by git).

### Working on the interface in a browser

`npm run dev` on its own serves the interface at <http://localhost:1420>. Opened in a browser it
has no core behind it, so a stand-in ([`src/lib/demo.ts`](src/lib/demo.ts)) answers with the
catalog's apps and acts out installs, launches and updates. Release builds leave it out.

- `?scene=` picks the state: `fresh` (nothing installed), `home` (the default: Project running,
  Read with an update), `idle`, `installing`, `hub-update`.
- `?open=` picks the page: an app's id, `pro`, `settings`, or `search`.
- `?platform=macos` or `?platform=linux` acts out the hub on that system (`&wayland`, `&notray`
  for a Linux desktop without search keys or tray icons).

### The look, and the website

[`src/theme.css`](src/theme.css) holds the colours, type and buttons. The hub and the website
both use it, so they look like one product: `npm run site:theme` copies it to `website/`, and
`npm test` fails while the copy is out of date.

The hub's other themes are in [`src/themes.css`](src/themes.css): each gives the colours of
`theme.css` again, for whatever carries its name in `data-theme`. The fonts are in
[`src/fonts.css`](src/fonts.css), named in `data-font`. `npm test` checks that every theme gives
every colour, that text can be read on each (7:1 for text, 4.5:1 for the quietest), and that the
window, the core and the title bar's colours ([`src-tauri/src/frame.rs`](src-tauri/src/frame.rs))
know the same themes. In the browser preview, `?theme=pink&font=serif&pro=active` shows a look.

[`website/`](website) is a plain static page (no build step): open `website/index.html` to see
it. Its pictures of the hub are screenshots of the browser preview; `npm run site:shots` remakes
them with Microsoft Edge after the hub's look changes. `.github/workflows/site.yml` publishes
the folder with GitHub Pages, at <https://raven-suite.com/>, when it changes on `main`, once the
repository's Pages source is set to *GitHub Actions*.

### Tests that use the real apps

```sh
cd src-tauri
cargo test --test end_to_end -- --ignored --test-threads=1
```

- `project_runs_and_closes`, `read_runs_as_two_processes_and_closes` copy a build of each app
  (the sibling repositories' `dist` folders, or `RAVEN_E2E_PROJECT_EXE` / `RAVEN_E2E_READ_EXE`)
  into a scratch folder, start it, find it and its window, and close it. Their windows appear
  for a few seconds.
- `releases_are_published` checks that every app available on this system has a release with
  its program for this system and a checksum in `ryukinouu/raven-suite-releases`, and downloads
  one. Run it after publishing.

The first two are for Windows. `tests/old_hubs.rs`, which `cargo test` runs, reads the catalog
with hub 0.3.1's code (kept in `tests/compat/`) and checks that a catalog with programs for macOS
and Linux reads there as it did without them.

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
`HKCU\Software\Raven Suite (test)\Run` (on macOS and Linux, to `<home>/start-menu/applications`
and `<home>/autostart`). Without it, development builds save the settings but leave the real
Start menu and start-up list alone.

### Trying Pro without a purchase

`tools/fake-licence.mjs` runs the licence service's own code on this PC with Gumroad acted out
(a key starting `TEST-` is a good purchase; the file lists the others):

```sh
node tools/fake-licence.mjs
# in another terminal
$env:RAVEN_SUITE_LICENCE_URL = "http://127.0.0.1:4720"
$env:RAVEN_SUITE_HOME = "$env:TEMP\raven-suite-try"
$env:VITE_PRO_OPEN = "1"     # shows the Pro page's licence key field while Pro is not open
npm run tauri dev
```

It signs with a key pair of its own, which the hub does not trust, so activating stops at "not
signed with Raven Suite's key"; that is enough to try the page and its errors. Release builds
ignore `RAVEN_SUITE_LICENCE_URL` and `VITE_PRO_OPEN`. In the browser preview, `?pro=` picks how
Pro stands (see [`src/lib/demo.ts`](src/lib/demo.ts)). `cargo test` activates, renews, expires
and removes Pro against the stand-in with keys of its own.

### Trying a hub update

Release builds only accept updates over HTTPS from this repository. Debug builds also take a
local `latest.json` (`RAVEN_SUITE_UPDATE_URL=http://127.0.0.1:…/latest.json`), so an update can
be tried end to end with two debug installers (`npx tauri build --debug --bundles nsis`) and
`tools/latest-json.mjs`. The signature is checked either way.

## Adding an app

Add an entry to [`catalog/apps.json`](catalog/apps.json) and raise its `revision`. Hubs that are
already installed fetch the catalog from this repository, so the new card appears without a new
hub release; an entry an older hub cannot read is skipped, not fatal. The fields are described
in [docs/catalog.md](docs/catalog.md); `cargo test` checks the catalog.

## Releasing the hub

1. Raise the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`
   (`cargo test` checks they agree) and commit.
2. Tag it with what changed, and push the tag:
   ```sh
   git tag -a v0.2.0 -m "What changed, in a sentence or a list"
   git push origin v0.2.0
   ```
3. GitHub Actions tests it on Windows, macOS and Linux, builds the hub for each, signs the
   updates and publishes one release with `RavenSuite-Setup.exe`, `RavenSuite-macos.dmg`,
   `RavenSuite-linux-x86_64.AppImage`, the updates (`RavenSuite-update-windows.exe`,
   `RavenSuite-update-linux-x86_64.AppImage` and `RavenSuite-macos.app.tar.gz`) and `latest.json`,
   which names the update for each system. Installed hubs see the update within six hours, or
   at their next start.

The Windows and Linux updates are the installer and the AppImage once more, under names of their
own: GitHub counts each file's downloads, so the installer's and the AppImage's counts are those
of people who downloaded the hub, and the updates' those of hubs that updated.

The update signing key is the repository secret `TAURI_SIGNING_PRIVATE_KEY` (and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` if it has one). Its public half is in `tauri.conf.json`.
Keep a copy of the key somewhere safe: without it, installed hubs cannot be updated.

## Contributing

Bugs and ideas are welcome as GitHub issues, here for the hub and in each app's repository for
that app, or through *Get help* in the hub, which opens a ticket on the Raven Suite Discord server
with the logs you choose to send.

For a pull request: keep it to one change, run `npm run check`, `npm test` and `cargo test`
(in `src-tauri`), and say what you tried it on. CI runs the same on Windows, macOS and Linux.
The names and the logo are kept by [TRADEMARKS.md](TRADEMARKS.md): a changed version published
on its own needs a name of its own.

## Licence

Copyright (C) 2026 Mahir Hassan. Raven Suite is free software: you can share and change it under the GNU General Public License, version 3 or
(at your option) any later version. See [LICENSE](LICENSE). Versions published
before 2026-12-10 were under the MIT licence.

That is the hub, all of it, and each app as its own repository has it, the Pro versions' code
(each app's `pro` folder) included.

The licence covers the code, not the Raven Suite name, the raven logo or the apps' names and
icons: see [TRADEMARKS.md](TRADEMARKS.md).

The fonts in [`src/assets/fonts`](src/assets/fonts) are not mine: each is under the SIL Open Font
License 1.1, with its text in the `licenses` folder there (see [Themes and fonts](docs/using.md#themes-and-fonts)).
