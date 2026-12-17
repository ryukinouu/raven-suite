// A stand-in for the Rust core, for `npm run dev` opened in a plain browser. It answers the same
// commands with the catalog's apps and acts out installs, launches and updates, so every state of
// the interface can be seen and screenshotted without building the hub. Not part of a release
// build (see api.ts).
//
// ?scene= picks the starting state: fresh (nothing installed), home (the default: Project running,
// Read with an update), idle (both installed), installing, hub-update.
// ?open= picks the page: an app's id, pro, settings, help, or search for the search box. On the
// help page, a ticket whose summary has OFFLINE in it is not sent, as without a connection.
// ?pro= picks how Pro stands on this pretend PC: none (the default), active, renew-failed,
// expired, other-device, clock, unreadable. The Pro page shows it once Pro is open, or with
// VITE_PRO_OPEN=1 (see api.ts). There, a licence key with REFUND in it acts refunded, one with
// OFFLINE has no connection, one with WRONG is unknown, and any other key works.
// ?link=KEY acts as if the hub had been opened by the link ravensuite://activate?key=KEY.
// ?platform= picks the system the pretend hub runs on: windows (the default), macos or linux.
// There, apps without a program for it in the catalog (release.assets) are coming later;
// ?wayland and ?notray act out a Linux desktop without search keys or tray icons.
// ?theme= and ?font= are the look chosen in Settings (appearance.ts); it is worn while Pro is
// active (?pro=active).
// ?discord= picks how Discord stands: on (the default: Discord answers), off (the setting is
// off) or absent (Discord is not running). While Project runs it "finds" a sample game;
// ?game=none makes it find none, and ?stick=empty leaves no games to choose from.
// tools/site-shots.mjs makes the website's pictures from these.

import catalog from '../../catalog/apps.json'
import { go, openPalette } from './nav.svelte.ts'
import type {
  AppView,
  Game,
  LaunchOutcome,
  PresenceView,
  Platform,
  Progress,
  ProView,
  Settings,
  SettingsView,
  Snapshot,
  SupportInfo,
  UiRequest,
} from './types.ts'

type Entry = (typeof catalog.apps)[number]

const params = new URLSearchParams(location.search)
const scene = params.get('scene') ?? 'home'
const platform: Platform = (['windows', 'macos', 'linux'] as const).find((p) => p === params.get('platform')) ?? 'windows'
const SYSTEM_NAMES: Record<Platform, string> = { windows: 'Windows', macos: 'macOS', linux: 'Linux' }
const resources: Record<string, string> = catalog.resources

const LATEST: Record<string, AppView['latest']> = {
  project: {
    tag: 'project-v1.1.0',
    version: 'v1.1.0',
    publishedAt: '2026-12-17T06:04:58Z',
    htmlUrl: '',
    size: 524_608,
    hasAsset: true,
    pro: false,
  },
  connect: {
    tag: 'connect-v1.1.0',
    version: 'v1.1.0',
    publishedAt: '2026-12-17T06:12:36Z',
    htmlUrl: '',
    size: 8_307_512,
    hasAsset: true,
    pro: false,
  },
  control: {
    tag: 'control-v0.5.0',
    version: 'v0.5.0',
    publishedAt: '2026-12-17T06:17:21Z',
    htmlUrl: '',
    size: 5_561_664,
    hasAsset: true,
    pro: false,
  },
  manage: {
    tag: 'manage-v1.0.0',
    version: 'v1.0.0',
    publishedAt: '2026-12-15T04:13:59Z',
    htmlUrl: '',
    size: 4_362_040,
    hasAsset: true,
    pro: false,
  },
  read: {
    tag: 'read-v2.1.0',
    version: 'v2.1.0',
    publishedAt: '2026-12-17T06:35:16Z',
    htmlUrl: '',
    size: 22_708_936,
    hasAsset: true,
    pro: false,
  },
  calibrate: {
    tag: 'calibrate-v0.2.4',
    version: 'v0.2.4',
    publishedAt: '2026-12-11T17:10:33Z',
    htmlUrl: '',
    size: 4_012_864,
    hasAsset: true,
    pro: false,
  },
}

function view(entry: Entry): AppView {
  const actions = (entry.actions as { id: string; label: string; open?: string; needs?: string }[]).map((a) => ({
    id: a.id,
    label: a.label,
    kind: a.open ? ('open' as const) : ('start' as const),
    needsNotRunning: a.needs === 'not-running',
  }))
  return {
    id: entry.id,
    name: entry.name,
    product: entry.product,
    tagline: entry.tagline,
    keywords: entry.keywords,
    status: entry.status as AppView['status'],
    accent: entry.accent,
    glyph: (entry as { glyph?: string }).glyph ?? null,
    repoUrl: `https://github.com/${entry.release.repo}`,
    actions,
    pro: entry.pro,
    proBuild: (entry.release as { pro_build?: boolean }).pro_build === true,
    uses: entry.uses,
    usesLabels: entry.uses.map((u) => resources[u] ?? u),
    installState: 'not-installed',
    installed: null,
    latest: entry.status === 'available' ? (LATEST[entry.id] ?? null) : null,
    releaseError: null,
    releaseStale: false,
    updateAvailable: false,
    running: false,
    busy: false,
    needsHub: null,
    notYetOn: notYetOn(entry),
  }
}

/** The system's name, when the app is available but has no program for it in the catalog. */
function notYetOn(entry: Entry): string | null {
  if (platform === 'windows' || entry.status !== 'available') return null
  const assets = (entry.release as { assets?: Record<string, string> }).assets
  return assets?.[platform] ? null : SYSTEM_NAMES[platform]
}

/** Where the hub would have put the app's program. */
function programPath(app: AppView): string {
  switch (platform) {
    case 'macos':
      return `/Users/you/Library/Application Support/Raven Suite/apps/${app.id}/${app.product}.app`
    case 'linux':
      return `/home/you/.local/share/Raven Suite/apps/${app.id}/${app.product}-linux-x86_64`
    default:
      return `C:\\Users\\you\\AppData\\Local\\Raven Suite\\apps\\${app.id}\\${app.product}.exe`
  }
}

/** Installed by the hub: the latest release, or an earlier version, with an update waiting. */
function installed(app: AppView, earlier?: { version: string; publishedAt: string }) {
  app.installState = 'installed'
  app.installed = {
    source: 'downloaded',
    path: programPath(app),
    tag: earlier ? `${app.id}-${earlier.version}` : (app.latest?.tag ?? null),
    version: earlier?.version ?? app.latest?.version ?? null,
    publishedAt: earlier?.publishedAt ?? app.latest?.publishedAt ?? null,
    installedAt: Date.now() / 1000,
    pro: false,
  }
  app.updateAvailable = !!earlier
}

const DAY = 24 * 60 * 60
const today = () => Math.floor(Date.now() / 1000)
const allProFeatures = catalog.apps.flatMap((a) => a.pro.map((f) => f.id))

/** Pro as it would stand after its last renewal `age` days ago. */
function proView(status: ProView['status'], age = 0, over: Partial<ProView> = {}): ProView {
  const issued = today() - age * DAY
  return {
    status,
    features: status === 'active' ? allProFeatures : [],
    issued: status === 'none' || status === 'unreadable' ? null : issued,
    expires: status === 'none' || status === 'unreadable' ? null : issued + 30 * DAY,
    hasKey: status !== 'none',
    keyHint: status === 'none' ? null : 'B0F7',
    renewError: null,
    ...over,
  }
}

const PRO_SCENES: Record<string, () => ProView> = {
  active: () => proView('active', 1),
  'renew-failed': () =>
    proView('active', 9, { renewError: 'Could not reach the licence service. Check the internet connection.' }),
  expired: () => proView('expired', 34),
  'other-device': () => proView('other-device', 2),
  clock: () => proView('clock', -3),
  unreadable: () => proView('unreadable'),
}

const snapshot: Snapshot = {
  hubVersion: '1.2.0',
  hubUpdate: scene === 'hub-update' ? { version: '1.3.0', notes: 'A sample update.' } : null,
  catalog: { source: 'online', revision: catalog.revision },
  apps: catalog.apps.map(view),
  pro: (PRO_SCENES[params.get('pro') ?? ''] ?? (() => proView('none')))(),
  platform,
}
const app = (id: string) => {
  const found = snapshot.apps.find((a) => a.id === id)
  if (!found) throw `Raven Suite does not know an app called ${id}.`
  return found
}

if (scene !== 'fresh') {
  if (!app('project').notYetOn) installed(app('project'))
  if (!app('read').notYetOn)
    installed(app('read'), scene === 'home' ? { version: 'v2.0.0', publishedAt: '2026-12-16T18:52:00Z' } : undefined)
  if (scene === 'home' && !app('project').notYetOn) app('project').running = true
  if (scene === 'installing') {
    app('read').installState = 'not-installed'
    app('read').installed = null
    app('read').busy = true
  }
}

let settings: Settings = {
  keepInTray: true,
  startWithWindows: false,
  searchShortcut: 'Ctrl+Alt+R',
  startMenu: true,
  theme: params.get('theme') ?? 'dark',
  font: params.get('font') ?? 'default',
  discordPresence: params.get('discord') !== 'off',
}

// Discord, and the memory stick PSP-Manager last read (made-up games).
const STICK: Game[] =
  params.get('stick') === 'empty'
    ? []
    : [
        { id: 'ULUS19001', title: 'Harbor Lights' },
        { id: 'ULUS19002', title: 'Night Glide' },
        { id: 'ULES19003', title: 'Paper Kingdoms' },
        { id: 'NPJH19004', title: 'Tiny Tactics' },
      ]
let chosenGame: Game | null = null
const presenceView = (): PresenceView => {
  const playing = ['project', 'connect'].some((id) => snapshot.apps.find((a) => a.id === id)?.running)
  return {
    enabled: settings.discordPresence,
    discord: params.get('discord') === 'absent' ? 'not-found' : 'connected',
    playing: playing || chosenGame !== null,
    found:
      app('project').running && params.get('game') !== 'none'
        ? { id: 'ULUS19002', title: 'Night Glide', app: 'project' }
        : null,
    chosen: chosenGame,
    games: STICK,
  }
}
const wayland = platform === 'linux' && params.has('wayland')
const settingsView = (): SettingsView => ({
  ...settings,
  shortcutError: null,
  systemIntegration: true,
  platform,
  tray: !(platform === 'linux' && params.has('notray')),
  searchKeysUnavailable: wayland
    ? 'Wayland desktops do not let programs set keys for the whole desktop. Add a shortcut in your desktop\'s keyboard settings that runs the command below.'
    : null,
  searchCommand: wayland ? '/home/you/Applications/RavenSuite-linux-x86_64.AppImage --search' : null,
})

const listeners = new Map<string, Set<(payload: never) => void>>()
function emit(event: string, payload: unknown) {
  listeners.get(event)?.forEach((fn) => (fn as (p: unknown) => void)(payload))
}
const changed = () => {
  emit('apps-changed', structuredClone(snapshot))
  emit('presence-changed', presenceView())
}
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))

if (scene === 'installing') {
  const total = app('read').latest?.size ?? 1
  setTimeout(() => emit('install-progress', { id: 'read', received: Math.round(total * 0.62), total } satisfies Progress), 300)
}

async function install(id: string) {
  const a = app(id)
  const total = a.latest?.size ?? 1_000_000
  a.busy = true
  changed()
  for (let step = 1; step <= 20; step++) {
    await wait(110)
    emit('install-progress', { id, received: Math.round((total * step) / 20), total } satisfies Progress)
  }
  a.busy = false
  installed(a)
  changed()
}

function launch(id: string, action: string | null, force: boolean): LaunchOutcome {
  const a = app(id)
  if (a.actions.find((x) => x.id === action)?.kind === 'open') return { kind: 'opened' }
  if (a.running) return { kind: 'focused' }
  for (const use of a.uses) {
    const holders = snapshot.apps.filter((o) => o.id !== id && o.running && o.uses.includes(use))
    if (holders.length && !force)
      return { kind: 'conflict', resource: resources[use] ?? use, with: holders.map((o) => o.name) }
  }
  a.running = true
  changed()
  return { kind: 'started' }
}

/** What a link that opened the hub asked for; taken once, like the core's own list. */
const linkRequests: UiRequest[] = params.has('link') ? [{ kind: 'activate', key: params.get('link') || null }] : []

/** The licence service, acted out by the key's text. */
async function activatePro(key: string) {
  key = key.trim().toUpperCase()
  await wait(700)
  if (!key) throw 'Enter your licence key first.'
  if (key.includes('REFUND')) throw 'That purchase was refunded, so its licence key no longer switches Pro on.'
  if (key.includes('OFFLINE')) throw 'Could not reach the licence service. Check the internet connection.'
  if (key.includes('WRONG'))
    throw 'That licence key is not one for Raven Suite Pro. Check it against your receipt and try again.'
  snapshot.pro = proView('active', 0, { keyHint: key.length >= 12 ? key.slice(-4) : null })
  changed()
}

/** What a ticket carries from this pretend PC: its system and the logs of the installed apps
 *  that keep one. */
function supportInfo(): SupportInfo {
  const home = platform === 'windows' ? 'C:\\Users\\you' : platform === 'macos' ? '/Users/you' : '/home/you'
  const installed = snapshot.apps.filter((a) => a.installState === 'installed')
  const logs =
    platform !== 'windows'
      ? []
      : [
          ['project', 'PSP-Projector log.txt', `${home}\\AppData\\Roaming\\PSP-Projector\\log.txt`, 14_812],
          ['connect', 'PSP-Connect.log', `${home}\\AppData\\Local\\PSP-Connect\\PSP-Connect.log`, 2_093_118],
          ['connect', 'PSP-Connect server.log', `${home}\\AppData\\Local\\PSP-Connect\\server\\server.log`, 3_377],
        ]
          .filter(([app]) => installed.some((a) => a.id === app))
          .map(([app, name, path, size]) => {
            const cut = Math.max(0, (size as number) - 512 * 1024)
            const lines = [`Raven Suite preview: a stand-in for ${name}.`, `Written to ${path}`, '12:00:01 started']
            if (app === 'connect') lines.push('Join code: PSPC-7KQ2M-X4D9P')
            if (cut) lines.unshift(`[Raven Suite: this log is 2.0 MB; only its last 512 KB are sent.]`)
            return { id: `${app}/${name}`, app, name, path, size, text: lines.join('\n') + '\n', cut } as SupportInfo['logs'][0]
          })
  return {
    hub: snapshot.hubVersion,
    os: { windows: 'Windows 11 Home 24H2 (build 26100.2605), x86_64', macos: 'macOS 15.1, aarch64', linux: 'Linux, Ubuntu 24.04.1 LTS, GNOME on Wayland, x86_64' }[platform],
    apps: installed.map((a) => ({ name: a.product, version: a.installed?.version ?? '' })),
    logs,
    who: { user: 'you', home },
  }
}

/** Raven, acted out: a ticket number, or no connection. */
async function sendTicket(summary: string) {
  await wait(1100)
  if (summary.toUpperCase().includes('OFFLINE'))
    throw "Could not reach Raven Suite's help desk. Check the internet connection and try again."
  const digits = '0123456789ABCDEFGHJKMNPQRSTVWXYZ'
  return 'RS-' + Array.from({ length: 6 }, () => digits[Math.floor(Math.random() * 32)]).join('')
}

export async function invoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  const id = args.id as string
  const answer = async (): Promise<unknown> => {
    switch (command) {
      case 'get_snapshot':
        return structuredClone(snapshot)
      case 'check_updates':
        return void (await wait(900))
      case 'install_app':
        return install(id)
      case 'locate_app':
        installed(app(id))
        app(id).installed!.source = 'located'
        app(id).installed!.path =
          platform === 'windows' ? `D:\\Tools\\${app(id).product}.exe` : `/home/you/Tools/${app(id).product}`
        changed()
        return true
      case 'remove_app':
        Object.assign(app(id), { installState: 'not-installed', installed: null, updateAvailable: false })
        return changed()
      case 'launch_app':
        return launch(id, (args.action as string | null) ?? null, args.force as boolean)
      case 'close_app':
        app(id).running = false
        return changed()
      case 'get_settings':
        return settingsView()
      case 'set_settings': {
        const next = args.settings as Settings
        if ((next.theme !== settings.theme || next.font !== settings.font) && snapshot.pro.status !== 'active')
          throw 'Themes and fonts are part of Raven Suite Pro.'
        settings = next
        emit('presence-changed', presenceView())
        return settingsView()
      }
      case 'set_frame':
        return
      case 'get_presence':
        return presenceView()
      case 'choose_game':
        chosenGame = (args.game as Game | null) ?? null
        emit('presence-changed', presenceView())
        return presenceView()
      case 'take_ui_requests':
        return linkRequests.splice(0)
      case 'activate_pro':
        return activatePro(args.key as string)
      case 'get_pro_versions':
        return { switched: [], waiting: [] }
      case 'renew_pro':
        await wait(700)
        snapshot.pro = proView('active', 0, { keyHint: snapshot.pro.keyHint })
        return changed()
      case 'remove_pro':
        snapshot.pro = proView('none')
        return changed()
      case 'support_info':
        await wait(300)
        return supportInfo()
      case 'send_ticket':
        return sendTicket((args.ticket as { summary: string }).summary)
      case 'install_hub_update':
        await wait(600)
        throw 'This is the browser preview: there is no hub to update.'
      case 'uninstall_hub':
        await wait(600)
        throw `This is the browser preview: there is no hub to uninstall${args.removeData ? ', nor apps or settings to remove' : ''}.`
      default:
        // reveal_app, open_releases, open_website: nothing to open here.
        return console.info(`[demo] ${command}`, args)
    }
  }
  return (await answer()) as T
}

export function listen<T>(event: string, fn: (payload: T) => void): Promise<() => void> {
  const set = listeners.get(event) ?? new Set()
  listeners.set(event, set)
  set.add(fn as (payload: never) => void)
  return Promise.resolve(() => void set.delete(fn as (payload: never) => void))
}

const open = params.get('open')
if (open === 'search') openPalette()
else if (open === 'pro' || open === 'settings' || open === 'help') go({ name: open })
else if (open) go({ name: 'app', id: open })
