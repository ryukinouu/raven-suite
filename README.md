# Raven Suite

One place on Windows, macOS and Linux to find, install, update and launch the PSP tools, and to
run them side by side. Its website is [raven-suite.com](https://raven-suite.com/).

| In the hub | Program | |
|---|---|---|
| **Project** | PSP-Projector | Your PSP's screen and sound in a window on your PC, over the USB cable |
| **Connect** | PSP-Connect | Your PSP's multiplayer games with friends over the internet, through the USB cable (a first test release) |
| **Control** | PSP-Controller | PC games played with the PSP: its buttons play the game, and the game's picture and sound go to the PSP over the USB cable (a first release) |
| **Manage** | PSP-Manager | What is on your PSP's memory stick, as games, saves and plugins; drop files in and each goes to its place (a first release) |
| **Read** | PSP-Journal | Read ebooks, manga, manhwa, manhua, webtoons and AO3 fanfiction offline on your PSP |
| **Calibrate** | PSP-Calibrate | A drifting analog stick fixed on the PSP itself: a plugin corrects it in every game, with no computer needed after setup (a first release) |

The apps stay programs of their own: each works without the hub and keeps its own settings.

## Download

- **Windows**: [RavenSuite-Setup.exe](https://github.com/ryukinouu/raven-suite/releases/latest/download/RavenSuite-Setup.exe)
  for Windows 10 and 11 (64-bit). It installs for your account only and needs no administrator
  rights. The installer is code-signed (publisher: Mahir Hassan). Windows SmartScreen may still say
  it does not know it, as it does with programs that few people have downloaded: choose *More
  info*, then *Run anyway*.
- **macOS**: [RavenSuite-macos.dmg](https://github.com/ryukinouu/raven-suite/releases/latest/download/RavenSuite-macos.dmg)
  for macOS 10.15 or later, Apple silicon and Intel. Drag Raven Suite to Applications. It is not
  signed by Apple yet, so macOS stops it the first time: open *System Settings*, *Privacy &
  Security*, and choose *Open Anyway*.
- **Linux**: [RavenSuite-linux-x86_64.AppImage](https://github.com/ryukinouu/raven-suite/releases/latest/download/RavenSuite-linux-x86_64.AppImage)
  for 64-bit PCs, on X11 and Wayland. Make it executable (`chmod +x`) and open it.

Raven Suite updates itself: when a new version is out, the corner of its window offers it.

The macOS and Linux versions (since 0.4.0) have been tried on a real Mac and a real Linux PC, and
every release builds them and runs their tests on GitHub's macOS and Linux machines. On those
systems the hub installs all six apps.

## What it does

- Installs an app from its release, after checking the download against the SHA-256 GitHub
  publishes for it, or uses a copy you already have (its version is recognised by checksum).
- Shows which apps are running, whoever started them, and starts several at once. *Launch* on
  an app that is already open brings its window forward instead of starting a second copy.
- Warns before starting an app that needs something another running app holds, such as the
  PSP's USB connection.
- Tells you when a newer release is out, and updates the app when it is closed.
- Gives each app a page: its main button, its extra actions (Project's test picture, its
  screenshots folder, Connect's log), its version, and what supporters get with Pro.
- Searches apps, their actions and its own settings: `Ctrl K`, then e.g. "demo", "ao3" or
  "settings", and Enter. From any other program, `Ctrl+Alt+R` opens the hub with search ready.
- Lives in the notification area (the menu bar on macOS): closing the window keeps it there, and
  its icon's menu starts or shows each installed app.
- Puts each installed app in the Start menu (under Raven Suite, with the app's own name and icon;
  on Linux, in the app menu), and can start when you sign in. All of this can be changed in
  Settings.
- Shows on Discord what is being played on the PSP (Rich Presence). While Project or Connect is
  open, your Discord profile says which game the PSP runs, as Project or Connect found it. When
  no game is found it says "Playing on the PSP with Raven Suite", or names the game you choose in
  Settings from those Manage saw on the memory stick. It is on for everyone and a switch in
  Settings turns it off; it needs Discord's desktop program on the same computer. See
  [Discord](#discord).
- Wears another look: Dark, Light and High contrast for everyone, six more themes and six
  fonts for supporters, chosen in Settings. See [Themes and fonts](#themes-and-fonts).
- Keeps itself up to date: updates are signed, and the hub installs only those signed with this
  project's key.
- Removes itself: *Uninstall* in Settings takes Raven Suite off the computer (on Windows with
  its installer's uninstaller, on macOS into the Trash, on Linux by deleting its AppImage file
  and its menu entries) and asks whether the apps it installed and its settings go too. Each
  app's own settings and files stay.
- Sends support tickets: *Get help* (in the sidebar, in Settings, on each app's page, or search
  "help", "bug" or "ticket") takes a summary and details, and adds this PC's system, the
  installed apps' versions and their logs. Each log can be unticked, and *See what will be sent*
  shows the whole ticket first. The user name and home folder are replaced with `<user>` and
  `<home>`, and licence keys and PSP-Connect join codes are left out; the licence, the
  entitlement and the apps' settings are never read. [Raven](raven-bot) posts the ticket in the
  Raven Suite Discord server for the team.

## On macOS and Linux

The hub works the same way, with what each system has in place of Windows' parts:

| | macOS | Linux |
|---|---|---|
| The hub | `Raven Suite.app` in a `.dmg`; signed ad hoc, not by Apple | An AppImage |
| Its updates | The new app replaces the old one, and the hub starts again | The new AppImage replaces the file the hub runs from, and it starts again |
| Apps installed in | `~/Library/Application Support/Raven Suite/apps/<id>/`, the app unzipped there with `ditto` and let out of quarantine | `~/.local/share/Raven Suite/apps/<id>/` (`$XDG_DATA_HOME`), made executable |
| Its settings and Pro | `~/Library/Application Support/Raven Suite/` | `~/.config/Raven Suite/` (`$XDG_CONFIG_HOME`) |
| Starting at sign-in | A LaunchAgent, `~/Library/LaunchAgents/io.github.ryukinouu.ravensuite.plist` | `~/.config/autostart/raven-suite.desktop` |
| Apps in the menu | No (the menu bar icon starts them) | `~/.local/share/applications/raven-suite-app-<id>.desktop`, and one for the hub |
| `ravensuite://` links | The app's Info.plist | A desktop entry made at each start, `raven-suite-handler.desktop`, set as the handler with `xdg-mime` |
| Which apps are running | By the program each process runs (`proc_pidpath`) | By `/proc/<pid>/exe`, and for an AppImage, its `APPIMAGE` |
| Bringing an app's window forward | `open -a` | `wmctrl`, where it is installed and the desktop is X11 |

The apps are installed in the hub's own folders rather than `/Applications` or `~/Applications`,
as on Windows: the hub replaces them when they update, the user never has to, and a program
outside them is a copy the user chose (*Use a copy I already have*).

On Linux, some of it depends on the desktop:

- **Wayland** lets no program set keys for the whole desktop, so the search keys are off there;
  Settings shows the command (`… --search`) to give a shortcut in the desktop's own keyboard
  settings. On X11 they work as on Windows.
- **The tray icon** needs a desktop that shows tray icons (a StatusNotifier host: KDE, most
  panels, GNOME with the AppIndicator extension) and `libayatana-appindicator3` or
  `libappindicator3`. Without them the hub has no icon, and closing its window quits it.
- **WebKitGTK** draws the window. The hub sets `WEBKIT_DISABLE_DMABUF_RENDERER=1`, which avoids
  blank or crashing windows with NVIDIA's driver and in virtual machines, and on Wayland with
  NVIDIA also `WEBKIT_DISABLE_COMPOSITING_MODE=1`. Setting either variable yourself, to any
  value (`0` included), keeps your choice. Nothing forces X11 or Wayland: GTK picks what the
  session has.
- The apps the hub starts get the environment the hub was started with: not what the AppImage
  set for the hub itself (`APPDIR`, `APPIMAGE`, its GTK and GIO module paths) nor these
  switches.

## Raven Suite Pro

Raven Suite and its apps are free. Pro is how to support the project: one payment, of any amount you
choose, that keeps it going and helps bring Raven Suite to other consoles in the future. As thanks,
it unlocks extra features: in the apps, such as upscaling and frame generation in Project and
catalogs, manga and webtoons in Read (the `pro` lists in [`catalog/apps.json`](catalog/apps.json)), and in the hub
itself, its [themes and fonts](#themes-and-fonts).

Pro has been open since hub 0.3.0. Two settings turn it on, and `npm test` fails unless they
agree: `available` in [`src/lib/pro.ts`](src/lib/pro.ts) and
`CHECKOUT_URL`, the address of the checkout page, in [`website/site.js`](website/site.js).
`cargo test` also fails if `available` is on while the licence service's address (`SERVICE_URL`
in [`src-tauri/src/pro.rs`](src-tauri/src/pro.rs)) is still the placeholder.

How it works once it is open:

1. A supporter buys Pro on Gumroad and gets a licence key with the receipt.
2. On the hub's Pro page they enter the key (or open a `ravensuite://activate?key=…` link, after
   which the hub asks before using the key). The hub sends the key and this PC's device ID to
   the [licence service](licence-service), which checks the key with Gumroad and answers with
   an entitlement signed with Ed25519.
3. The hub verifies the entitlement with the public key built into it and saves it as
   `%APPDATA%\Raven Suite\entitlement.json` (on macOS and Linux, in the settings folder above),
   and the key beside it in `licence.json`, which only the hub reads.
4. Project, Read, Connect and Control each have a Pro version, which holds their Pro features
   (`release.pro_build` in the catalog). Its code is not public, and it is released in a private
   repository. While Pro is on, the hub shows its entitlement to the licence service, is told
   which Pro versions there are and where to download one (an address at GitHub that works
   for a few minutes), and installs it in place of the version everyone gets. An app's page
   says which of the two is installed.
5. A Pro version reads `entitlement.json`, verifies it with the same public key and unlocks
   its Pro features. [docs/entitlement.md](docs/entitlement.md) is that contract. Without a
   valid entitlement it works as the version everyone gets.
6. An entitlement lasts 30 days. The hub renews it when it is more than 3 days old, at its start
   and every six hours while the PC is online, so Pro keeps working for a month offline. A
   refunded purchase is not renewed.

## Themes and fonts

The hub's look is chosen in Settings, under *Look*. Everyone starts with Dark and the system's
font, which is Raven Suite's own look, and everyone can choose Light and High contrast. The
other themes and the fonts are for supporters.

- **Themes**: Dark, Light, Pink, Sepia, Forest, Dusk, Night, High contrast and Monochrome. They
  are the nine themes of [PSP-Journal](https://github.com/ryukinouu/PSP-Journal)'s reader on the
  PSP, with its colours and its ornaments (hearts, leaves, a moon, stars), made for a window. The
  window's title bar takes the theme's colours too (Windows 11). Monochrome is black, white and
  grey only: the apps' colours and the logo turn to grey with it.
- **Fonts**: the reader's six reading families, and Default, the system's font.

The choice is saved with the other settings. A theme or font of Pro's is worn while Pro is on;
without Pro the hub shows its own look in its place, and the choice is back when Pro is.

The fonts are open-licensed families cut down to the interface's letters
([`tools/make-fonts.py`](tools/make-fonts.py)). Changed fonts carry names of their own, as their
licences ask; the licence texts are in
[`src/assets/fonts/licenses`](src/assets/fonts/licenses).

| In Settings | Font | Copyright | Licence |
|---|---|---|---|
| Serif | Literata | The Literata Project Authors | SIL Open Font License 1.1 |
| Sans | Atkinson Hyperlegible Next | The Atkinson Hyperlegible Next Project Authors | SIL Open Font License 1.1 |
| Classic | Charis SIL | SIL International | SIL Open Font License 1.1 |
| Slab | Bitter | The Bitter Project Authors | SIL Open Font License 1.1 |
| Rounded | Nunito | The Nunito Project Authors | SIL Open Font License 1.1 |
| Dyslexic | OpenDyslexic | Abbie Gonzalez | SIL Open Font License 1.1 |

## Discord

The hub tells the Discord program on the same computer what is being played on the PSP, over
Discord's local connection for programs (Rich Presence), and Discord shows it on your profile.

- **When**: while Project or Connect is open, or while a game is chosen by hand in Settings.
  Nothing is shown otherwise, and nothing at all once the switch in Settings is off.
- **With a game**: the game's name, "On the PSP", and the time played.
- **With no game known**: "Playing on the PSP" and "with Raven Suite".
- **Which game**: the one Project or Connect finds. When neither finds one, the one chosen in
  Settings under *When no game is found*, from the games Manage last saw on a memory stick; that
  choice lasts until the hub closes.

The apps tell the hub through small files in its settings folder (`%APPDATA%\Raven Suite`; on
macOS and Linux the folder named [above](#on-macos-and-linux)). An app writes there only where the
folder exists, so nothing is made on a computer without the hub.

| File | Written by | Holds |
|---|---|---|
| `presence/project.json`, `presence/connect.json` | Project and Connect, while they know the game the PSP runs; removed when they no longer do | `{ "v": 1, "id": "ULUS10391", "title": "…" or null, "since": 1797200000 }`: the game's product code, its name if the app has it, and when it was first seen (Unix seconds) |
| `games.json` | Manage, each time it reads a memory stick | `{ "v": 1, "at": 1797200000, "games": [ { "id": "ULUS10391", "title": "…" } ] }` |

The hub reads an app's file only while that app is running, and gives a code without a name the
name `games.json` has for it. [`src-tauri/src/presence.rs`](src-tauri/src/presence.rs) is the
whole of it. The hub itself sends nothing over the internet for this: what leaves the computer is
what Discord does with its own profile.

## Command line

```
raven-suite.exe --launch project   start an app through the hub (what the Start-menu shortcuts run)
raven-suite.exe --search           open the hub with the search box ready
raven-suite.exe --hidden           start in the notification area (what start-with-Windows runs)
```

A second start hands its command line to the hub that is already running. On Linux the program
is the AppImage (`./RavenSuite-linux-x86_64.AppImage --search`); on macOS, the program in
`Raven Suite.app/Contents/MacOS`.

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

## Adding an app

Add an entry to [`catalog/apps.json`](catalog/apps.json) and raise its `revision`. Hubs that are
already installed fetch the catalog from this repository, so the new card appears without a new
hub release; an entry an older hub cannot read is skipped, not fatal. The fields are described
in [docs/catalog.md](docs/catalog.md); `cargo test` checks the catalog.

## Licence

Copyright (C) 2026 Mahir Hassan. Raven Suite is free software: you can share and change it under the GNU General Public License, version 3 or
(at your option) any later version. See [LICENSE](LICENSE). Versions published
before 2026-12-10 were under the MIT licence.

That is the hub, all of it, and each app as its own repository has it. The apps' Pro versions
add code that is not in those repositories and not under this licence.

The licence covers the code, not the Raven Suite name, the raven logo or the apps' names and
icons: see [TRADEMARKS.md](TRADEMARKS.md).

The fonts in [`src/assets/fonts`](src/assets/fonts) are not mine: each is under the SIL Open Font
License 1.1, with its text in the `licenses` folder there (see [Themes and fonts](#themes-and-fonts)).

## Layout

```
catalog/apps.json   the apps: names, releases, windows, actions, Pro features
docs/               the catalog format; the Pro entitlement the apps read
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
