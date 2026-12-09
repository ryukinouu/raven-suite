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

/** Where the hub's icon is while its window is closed. */
export const trayPlace = (platform: Platform): string =>
  ({ windows: 'the notification area, by the clock', macos: 'the menu bar', linux: "the panel's tray" })[platform]
