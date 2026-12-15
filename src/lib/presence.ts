// What Discord is told about the PSP, in words for Settings (src-tauri/src/presence.rs decides
// what is told).

import type { PresenceView } from './types.ts'

/** The game picker's value for "no game". */
export const NO_GAME = ''

/** What the game picker shows as chosen. */
export const gameChoice = (presence: PresenceView): string => presence.chosen?.id ?? NO_GAME

const APP_NAMES: Record<string, string> = { project: 'Project', connect: 'Connect' }

/** The line under the switch: what Discord shows now, or why it shows nothing. */
export function presenceLine(presence: PresenceView): string {
  if (!presence.enabled) return 'Off: Discord is told nothing.'
  if (presence.discord === 'not-found' && presence.playing)
    return 'Discord was not found on this PC. It is told once it is running.'
  if (!presence.playing) return 'Nothing is shown now: neither Project nor Connect is open.'
  const found = presence.found
  if (found?.title) return `Showing ${found.title}, which ${APP_NAMES[found.app] ?? 'an app'} found on the PSP.`
  if (presence.chosen) return `Showing ${presence.chosen.title}, which you chose.`
  return 'Showing “Playing on the PSP”: no game was found.'
}
