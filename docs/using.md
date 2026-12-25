# Using Raven Suite

How to install Raven Suite and what it does. The [README](../README.md) is about its code.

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
  entitlement and the apps' settings are never read. [Raven](../raven-bot) posts the ticket in the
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
([`tools/make-fonts.py`](../tools/make-fonts.py)). Changed fonts carry names of their own, as their
licences ask; the licence texts are in
[`src/assets/fonts/licenses`](../src/assets/fonts/licenses).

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

## Command line

```
raven-suite.exe --launch project   start an app through the hub (what the Start-menu shortcuts run)
raven-suite.exe --search           open the hub with the search box ready
raven-suite.exe --hidden           start in the notification area (what start-with-Windows runs)
```

A second start hands its command line to the hub that is already running. On Linux the program
is the AppImage (`./RavenSuite-linux-x86_64.AppImage --search`); on macOS, the program in
`Raven Suite.app/Contents/MacOS`.
