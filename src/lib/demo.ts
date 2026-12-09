// A stand-in for the Rust core, for `npm run dev` opened in a plain browser. It answers the same
// commands with the catalog's apps and acts out installs, launches and updates, so every state of
// the interface can be seen and screenshotted without building the hub. Not part of a release
// build (see api.ts).
//
// ?scene= picks the starting state: fresh (nothing installed), home (the default: Project running,
// Read with an update), idle (both installed), installing, hub-update.
// ?open= picks the page: an app's id, pro, settings, or search for the search box.
// tools/site-shots.mjs makes the website's pictures from these.

import catalog from '../../catalog/apps.json'
import { go, openPalette } from './nav.svelte.ts'
import type { AppView, LaunchOutcome, Progress, Settings, SettingsView, Snapshot } from './types.ts'

type Entry = (typeof catalog.apps)[number]

const params = new URLSearchParams(location.search)
const scene = params.get('scene') ?? 'home'
const resources: Record<string, string> = catalog.resources

const LATEST: Record<string, AppView['latest']> = {
  project: {
    tag: 'project-v0.2.0',
    version: 'v0.2.0',
    publishedAt: '2026-12-07T06:57:01Z',
    htmlUrl: '',
    size: 487_936,
    hasAsset: true,
  },
  connect: {
    tag: 'connect-v0.1.0',
    version: 'v0.1.0',
    publishedAt: '2026-12-08T05:52:40Z',
    htmlUrl: '',
    size: 7_002_624,
    hasAsset: true,
  },
  manage: {
    tag: 'manage-v0.1.0',
    version: 'v0.1.0',
    publishedAt: '2026-12-08T16:29:23Z',
    htmlUrl: '',
    size: 3_918_848,
    hasAsset: true,
  },
  read: {
    tag: 'read-v1.1.0',
    version: 'v1.1.0',
    publishedAt: '2026-12-08T20:51:17Z',
    htmlUrl: '',
    size: 16_024_520,
    hasAsset: true,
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
  }
}

/** Installed by the hub: the latest release, or an earlier version, with an update waiting. */
function installed(app: AppView, earlier?: { version: string; publishedAt: string }) {
  app.installState = 'installed'
  app.installed = {
    source: 'downloaded',
    path: `C:\\Users\\you\\AppData\\Local\\Raven Suite\\apps\\${app.id}\\${app.product}.exe`,
    tag: earlier ? `${app.id}-${earlier.version}` : (app.latest?.tag ?? null),
    version: earlier?.version ?? app.latest?.version ?? null,
    publishedAt: earlier?.publishedAt ?? app.latest?.publishedAt ?? null,
    installedAt: Date.now() / 1000,
  }
  app.updateAvailable = !!earlier
}

const snapshot: Snapshot = {
  hubVersion: '0.2.2',
  hubUpdate: scene === 'hub-update' ? { version: '0.3.0', notes: 'A sample update.' } : null,
  catalog: { source: 'online', revision: catalog.revision },
  apps: catalog.apps.map(view),
}
const app = (id: string) => {
  const found = snapshot.apps.find((a) => a.id === id)
  if (!found) throw `Raven Suite does not know an app called ${id}.`
  return found
}

if (scene !== 'fresh') {
  installed(app('project'))
  installed(app('read'), scene === 'home' ? { version: 'v1.0.0', publishedAt: '2026-12-03T18:10:00Z' } : undefined)
  if (scene === 'home') app('project').running = true
  if (scene === 'installing') {
    app('read').installState = 'not-installed'
    app('read').installed = null
    app('read').busy = true
  }
}

let settings: Settings = { keepInTray: true, startWithWindows: false, searchShortcut: 'Ctrl+Alt+R', startMenu: true }
const settingsView = (): SettingsView => ({ ...settings, shortcutError: null, systemIntegration: true })

const listeners = new Map<string, Set<(payload: never) => void>>()
function emit(event: string, payload: unknown) {
  listeners.get(event)?.forEach((fn) => (fn as (p: unknown) => void)(payload))
}
const changed = () => emit('apps-changed', structuredClone(snapshot))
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
        app(id).installed!.path = `D:\\Tools\\${app(id).product}.exe`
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
      case 'set_settings':
        settings = args.settings as Settings
        return settingsView()
      case 'take_ui_requests':
        return []
      case 'install_hub_update':
        await wait(600)
        throw 'This is the browser preview: there is no hub to update.'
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
else if (open === 'pro' || open === 'settings') go({ name: open })
else if (open) go({ name: 'app', id: open })
