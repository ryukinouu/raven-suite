// Typed wrappers for the Rust core's commands (src-tauri/src/commands.rs) and events.
//
// `npm run dev` opened in a plain browser has no core; a stand-in (demo.ts) answers instead, so
// the interface can be worked on without building the hub. A release build leaves it out.

import { invoke as coreInvoke } from '@tauri-apps/api/core'
import { listen as coreListen, type UnlistenFn } from '@tauri-apps/api/event'
import { PRO } from './pro.ts'
import type {
  Game,
  LaunchOutcome,
  PresenceView,
  Progress,
  ProSwitch,
  Settings,
  SettingsView,
  Snapshot,
  SupportInfo,
  Ticket,
  UiRequest,
} from './types.ts'

const demo = import.meta.env.DEV && !('__TAURI_INTERNALS__' in window) ? await import('./demo.ts') : null

const invoke = <T>(command: string, args?: Record<string, unknown>): Promise<T> =>
  demo ? demo.invoke<T>(command, args) : coreInvoke<T>(command, args)
const listen = <T>(event: string, fn: (payload: T) => void): Promise<UnlistenFn> =>
  demo ? demo.listen<T>(event, fn) : coreListen<T>(event, (e) => fn(e.payload))

export const getSnapshot = () => invoke<Snapshot>('get_snapshot')
export const checkUpdates = () => invoke<void>('check_updates')
export const installApp = (id: string) => invoke<void>('install_app', { id })
/** Resolves to false if the user cancelled the file picker. */
export const locateApp = (id: string) => invoke<boolean>('locate_app', { id })
export const removeApp = (id: string) => invoke<void>('remove_app', { id })
export const launchApp = (id: string, action: string | null, force: boolean) =>
  invoke<LaunchOutcome>('launch_app', { id, action, force })
export const closeApp = (id: string) => invoke<void>('close_app', { id })
export const revealApp = (id: string) => invoke<void>('reveal_app', { id })
export const openReleases = (id: string) => invoke<void>('open_releases', { id })
/** Opens Raven Suite's website in the browser: its front page, its Pro section or the source. */
export const openWebsite = (page: 'home' | 'pro' | 'source') => invoke<void>('open_website', { page })
/** Switches Pro on for this PC with a licence key. Rejects with the reason, in words. */
export const activatePro = (key: string) => invoke<void>('activate_pro', { key })
/** With Pro on: installs the Pro version of every installed app that has one and is closed. */
export const getProVersions = () => invoke<ProSwitch>('get_pro_versions')
/** Renews Pro now with the licence key stored on this PC. */
export const renewPro = () => invoke<void>('renew_pro')
/** Takes Pro off this PC: its entitlement and the licence key are deleted. */
export const removePro = () => invoke<void>('remove_pro')
/** Installs the newer hub; on success Raven Suite closes, and the installer (Windows) or the hub
 *  itself (macOS, Linux) opens the new one. */
export const installHubUpdate = () => invoke<void>('install_hub_update')
/** Removes Raven Suite from this computer; with `removeData`, the apps it downloaded and its
 *  settings too. On success the hub exits. */
export const uninstallHub = (removeData: boolean) => invoke<void>('uninstall_hub', { removeData })
export const getSettings = () => invoke<SettingsView>('get_settings')
export const setSettings = (s: Settings) =>
  invoke<SettingsView>('set_settings', {
    settings: {
      keepInTray: s.keepInTray,
      startWithWindows: s.startWithWindows,
      searchShortcut: s.searchShortcut,
      startMenu: s.startMenu,
      theme: s.theme,
      font: s.font,
      discordPresence: s.discordPresence,
    },
  })
/** Colours the window's frame for a theme (appearance.ts). */
export const setFrame = (theme: string) => invoke<void>('set_frame', { theme })
/** What Discord is told about the PSP, and the games there are to choose from. */
export const getPresence = () => invoke<PresenceView>('get_presence')
/** Chooses the game Discord shows when no app finds one; null for none. It lasts until Raven
 *  Suite is closed. */
export const chooseGame = (game: Game | null) => invoke<PresenceView>('choose_game', { game })
/** What a support ticket carries from this PC: the system, the installed apps, their logs. */
export const supportInfo = () => invoke<SupportInfo>('support_info')
/** Sends a support ticket to the Raven Suite team; resolves to its number (RS-XXXXXX), or
 *  rejects with why not, in words. */
export const sendTicket = (ticket: Ticket) => invoke<string>('send_ticket', { ticket })
/** What was asked of the window from outside it (a shortcut, the tray menu, the search key). */
export const takeUiRequests = () => invoke<UiRequest[]>('take_ui_requests')

/** Whether the window offers to switch Pro on: once Pro is open (pro.ts). Development can turn
 *  it on before then with VITE_PRO_OPEN=1, to work on the page; a release build cannot. */
export const proOpen: boolean = PRO.available || (import.meta.env.DEV && import.meta.env.VITE_PRO_OPEN === '1')

export const onAppsChanged = (fn: (s: Snapshot) => void): Promise<UnlistenFn> => listen<Snapshot>('apps-changed', fn)
export const onInstallProgress = (fn: (p: Progress) => void): Promise<UnlistenFn> =>
  listen<Progress>('install-progress', fn)
export const onPresenceChanged = (fn: (p: PresenceView) => void): Promise<UnlistenFn> =>
  listen<PresenceView>('presence-changed', fn)
/** Fires when there are requests to take. */
export const onUiRequest = (fn: () => void): Promise<UnlistenFn> => listen<null>('ui-request', () => fn())
