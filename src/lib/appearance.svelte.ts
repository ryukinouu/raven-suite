// The window's look, put on: the theme and the font named on <html> for themes.css and
// fonts.css, and the window's frame coloured to match (frame.rs).

import * as api from './api.ts'
import { DEFAULT_LOOK, font, look, theme, type Look } from './appearance.ts'
import type { ProView } from './types.ts'

// The look last put on, kept so the next start wears it from its first moment, before the
// settings and Pro are known again.
const REMEMBERED = 'raven-suite.look'

/** What Settings holds: the supporter's choice, whether or not Pro is on just now. */
export const chosen = $state<Look & { known: boolean }>({ ...DEFAULT_LOOK, known: false })

let worn: Look | null = null

function wear(next: Look, tellFrame: boolean) {
  if (worn && worn.theme === next.theme && worn.font === next.font) return
  const frameChanged = !worn || worn.theme !== next.theme
  worn = next
  const root = document.documentElement
  root.dataset.theme = next.theme
  root.dataset.tone = theme(next.theme).tone
  root.dataset.font = next.font
  try {
    localStorage.setItem(REMEMBERED, JSON.stringify(next))
  } catch {
    // No storage: the next start begins in Raven Suite's own look and changes once it knows.
  }
  if (tellFrame && frameChanged) api.setFrame(next.theme).catch(() => {})
}

/** Before the window draws anything: the look of last time. */
export function wearRemembered() {
  let remembered = DEFAULT_LOOK
  try {
    const kept = JSON.parse(localStorage.getItem(REMEMBERED) ?? 'null')
    if (kept && typeof kept.theme === 'string' && typeof kept.font === 'string') remembered = kept
  } catch {
    // Unreadable: start in Raven Suite's own look.
  }
  // The core coloured the frame as it started, from the same settings.
  wear({ theme: theme(remembered.theme).id, font: font(remembered.font).id }, false)
}

/** Reads the choice from the settings. */
export async function loadChosen() {
  const settings = await api.getSettings()
  choose({ theme: settings.theme, font: settings.font })
}

/** Takes a choice that Settings saved. */
export function choose(next: Look) {
  chosen.theme = next.theme
  chosen.font = next.font
  chosen.known = true
}

/** Puts on the look that the choice and Pro's standing give. Nothing changes until both are known. */
export function wearFor(pro: ProView | null) {
  if (!pro || !chosen.known) return
  wear(look(chosen, pro), true)
}
