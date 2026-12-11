// Words that depend on the system the hub runs on (src-tauri/src/platform.rs gives it).

import type { Platform } from './types.ts'

export const systemName = (platform: Platform): string =>
  ({ windows: 'Windows', macos: 'macOS', linux: 'Linux' })[platform]

/** Where the date and time are set. */
export const settingsPlace = (platform: Platform): string =>
  ({ windows: 'Windows', macos: 'System Settings', linux: "your system's settings" })[platform]

/** "Use a copy I already have": what to point the hub at. */
export const copyToLocate = (platform: Platform, product: string): string =>
  ({
    windows: `a ${product}.exe on this PC`,
    macos: `a ${product} app on this Mac`,
    linux: `a ${product} program on this PC`,
  })[platform]

/** What uninstalling the hub does to the hub itself. */
export const uninstallEffect = (platform: Platform): string =>
  ({
    windows: 'Raven Suite closes and is removed from this PC, with its Start menu shortcuts.',
    macos: 'Raven Suite closes and goes to the Trash.',
    linux: 'Raven Suite closes, and its file and its app menu entries are deleted.',
  })[platform]

/** Where the hub's icon is while its window is closed. */
export const trayPlace = (platform: Platform): string =>
  ({ windows: 'the notification area, by the clock', macos: 'the menu bar', linux: "the panel's tray" })[platform]
