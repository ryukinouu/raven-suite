// Typed wrappers for the Rust core's commands (src-tauri/src/commands.rs) and events.

import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type { LaunchOutcome, Progress, Settings, SettingsView, Snapshot, UiRequest } from './types.ts'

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
/** Installs the newer hub; on success Raven Suite closes and the installer opens the new one. */
export const installHubUpdate = () => invoke<void>('install_hub_update')
export const getSettings = () => invoke<SettingsView>('get_settings')
export const setSettings = (s: Settings) =>
  invoke<SettingsView>('set_settings', {
    settings: {
      keepInTray: s.keepInTray,
      startWithWindows: s.startWithWindows,
      searchShortcut: s.searchShortcut,
      startMenu: s.startMenu,
    },
  })
/** What was asked of the window from outside it (a shortcut, the tray menu, the search key). */
export const takeUiRequests = () => invoke<UiRequest[]>('take_ui_requests')

export const onAppsChanged = (fn: (s: Snapshot) => void): Promise<UnlistenFn> =>
  listen<Snapshot>('apps-changed', (e) => fn(e.payload))
export const onInstallProgress = (fn: (p: Progress) => void): Promise<UnlistenFn> =>
  listen<Progress>('install-progress', (e) => fn(e.payload))
/** Fires when there are requests to take. */
export const onUiRequest = (fn: () => void): Promise<UnlistenFn> => listen('ui-request', () => fn())
