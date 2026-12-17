// The shapes the Rust core sends (src-tauri/src/hub.rs, pro.rs). Keep the two in step.

export type Status = 'available' | 'coming-soon' | 'unknown'
/** The system the hub runs on (src-tauri/src/platform.rs). */
export type Platform = 'windows' | 'macos' | 'linux'
export type InstallState = 'not-installed' | 'installed' | 'missing'

export interface ActionView {
  id: string
  label: string
  /** `start`: start the app with arguments. `open`: open a folder. */
  kind: 'start' | 'open'
  needsNotRunning: boolean
}

export interface ProFeature {
  id: string
  label: string
  description: string
}

export interface InstalledView {
  source: 'downloaded' | 'located'
  path: string
  tag: string | null
  /** The tag without the app's prefix (`project-v0.2.0` → `v0.2.0`). */
  version: string | null
  publishedAt: string | null
  installedAt: number
  /** The installed program is the app's Pro version. */
  pro: boolean
}

export interface LatestView {
  tag: string
  version: string
  publishedAt: string | null
  htmlUrl: string
  size: number | null
  hasAsset: boolean
  /** This is the app's Pro version. */
  pro: boolean
}

/** What switching Pro on changed among the installed apps. */
export interface ProSwitch {
  /** Names of the apps that are now their Pro version. */
  switched: string[]
  /** Names of the apps that are open, or could not be changed: an update by hand does it. */
  waiting: string[]
}

export interface AppView {
  id: string
  name: string
  product: string
  tagline: string
  keywords: string[]
  status: Status
  accent: string | null
  /** The name of the app's icon drawing (Icon.svelte); the hub falls back to the initial. */
  glyph: string | null
  repoUrl: string
  actions: ActionView[]
  pro: ProFeature[]
  /** The app has a Pro version, which the hub installs while Pro is on. */
  proBuild: boolean
  uses: string[]
  /** What `uses` names, in words: "the PSP's USB connection". */
  usesLabels: string[]
  installState: InstallState
  installed: InstalledView | null
  latest: LatestView | null
  releaseError: string | null
  releaseStale: boolean
  updateAvailable: boolean
  running: boolean
  busy: boolean
  needsHub: string | null
  /** The system's name ("Linux", "macOS") when the app is released but has no program for this
   *  system yet: it comes here later, and cannot be installed until then. */
  notYetOn: string | null
}

/** How Raven Suite Pro stands on this PC (src-tauri/src/pro.rs).
 *  `none`: not switched on here. `expired`: not renewed for 30 days. `other-device`: the
 *  entitlement here was made for another PC. `clock`: it was made after what this PC's clock
 *  says now. `unreadable`: the file is damaged or not signed by the licence service. */
export type ProStatus = 'none' | 'active' | 'expired' | 'other-device' | 'clock' | 'unreadable'

export interface ProView {
  status: ProStatus
  /** The Pro features unlocked now (ids of the apps' `pro` lists); empty unless active. */
  features: string[]
  /** When Pro was last renewed and when it runs out, in Unix seconds, if that can be read. */
  issued: number | null
  expires: number | null
  /** Whether a licence key is stored on this PC, which renewing needs. */
  hasKey: boolean
  /** The last characters of that key, to tell keys apart. */
  keyHint: string | null
  /** Why the last renewal did not work. */
  renewError: string | null
}

export interface Snapshot {
  hubVersion: string
  /** A newer Raven Suite, ready to install. */
  hubUpdate: { version: string; notes: string | null } | null
  catalog: { source: 'bundled' | 'cached' | 'online'; revision: number }
  apps: AppView[]
  pro: ProView
  platform: Platform
}

export type LaunchOutcome =
  | { kind: 'started' }
  | { kind: 'focused' }
  | { kind: 'opened' }
  | { kind: 'conflict'; resource: string; with: string[] }

/** The hub's own settings (src-tauri/src/settings.rs). */
export interface Settings {
  keepInTray: boolean
  /** Start when the user signs in: to Windows, or on macOS and Linux at login. */
  startWithWindows: boolean
  /** e.g. `Ctrl+Alt+Space`; the Windows key (Command on a Mac) is `Super`. Null: no shortcut. */
  searchShortcut: string | null
  /** Shortcuts to the installed apps in the Start menu (Linux: the app menu). */
  startMenu: boolean
  /** The theme and the font chosen for the window (appearance.ts), worn while Pro is on. */
  theme: string
  font: string
  /** Whether Discord shows what is being played on the PSP (presence.rs). */
  discordPresence: boolean
}

export interface SettingsView extends Settings {
  /** Why the search shortcut is not working, if it is not. */
  shortcutError: string | null
  /** False in a development build, which leaves the Start menu and the start-up list alone. */
  systemIntegration: boolean
  platform: Platform
  /** Whether the hub's icon is in the notification area (macOS: the menu bar). False on a Linux
   *  desktop that shows no tray icons: closing the window then quits the hub. */
  tray: boolean
  /** Why search keys cannot work on this desktop at all (Wayland), if they cannot. */
  searchKeysUnavailable: string | null
  /** The command that opens the hub with search ready, for the desktop's own shortcuts. */
  searchCommand: string | null
}

/** A PSP game by its product code (such as ULUS10391) and its title. */
export interface Game {
  id: string
  title: string
}

/** What Discord is told about the PSP, and what it is drawn from (src-tauri/src/presence.rs). */
export interface PresenceView {
  /** The setting: whether Discord is told anything. */
  enabled: boolean
  /** Whether Discord is there to tell: `unknown` until it was tried. */
  discord: 'connected' | 'not-found' | 'unknown'
  /** Whether there is something to show now: Project or Connect is open, or a game is chosen. */
  playing: boolean
  /** The game an app found on the PSP, and which app (its catalog id). `title` is null when
   *  the game's name is not known here. */
  found: { id: string; title: string | null; app: string } | null
  /** The game chosen by hand in Settings, shown when no app finds one. */
  chosen: Game | null
  /** The games on the memory stick PSP-Manager last read, to choose from. */
  games: Game[]
}

/** Something asked of the window from outside it (src-tauri/src/desktop.rs). */
export type UiRequest =
  | { kind: 'focus-search' }
  | { kind: 'confirm'; id: string; resource: string; with: string[] }
  | { kind: 'notice'; text: string }
  /** A `ravensuite://activate` link was opened; `key` is the licence key it carried, if any. */
  | { kind: 'activate'; key: string | null }

/** One app log the "Get help" page can send (src-tauri/src/support.rs). */
export interface LogFile {
  /** Tells logs apart: the app and the name. */
  id: string
  /** The catalog's id of the app that writes it. */
  app: string
  name: string
  /** Where it is on this PC. */
  path: string
  /** The file's size on disk, in bytes. */
  size: number
  /** Its last 512 KB, from the start of a line, with a first line that says so when it was cut. */
  text: string
  /** How many bytes were left out at its start. */
  cut: number
}

/** The user's name and home folder, which tickets replace with `<user>` and `<home>`. */
export interface Who {
  user: string | null
  home: string | null
}

/** What a support ticket carries from this PC (src-tauri/src/support.rs). */
export interface SupportInfo {
  hub: string
  /** The system and its version, e.g. "Windows 11 Home 24H2 (build 26100.2605), x86_64". */
  os: string
  /** The installed apps and their versions. */
  apps: { name: string; version: string }[]
  logs: LogFile[]
  who: Who
}

/** A support ticket as it is sent (raven-bot/README.md). */
export interface Ticket {
  app: 'hub' | 'project' | 'read' | 'connect' | 'manage' | 'calibrate' | 'control' | 'other'
  kind: 'problem' | 'question' | 'supporter' | 'idea'
  summary: string
  details: string
  contact: string
  system: { hub: string; os: string; apps: { name: string; version: string }[] }
  logs: { name: string; text: string }[]
}

export interface Progress {
  id: string
  received: number
  total: number
}
