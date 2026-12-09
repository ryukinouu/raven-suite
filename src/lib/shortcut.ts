// Recording the search shortcut from a key press, in the form the core registers with the system
// (`Ctrl+Alt+Space`, the Windows key or a Mac's Command key written `Super`), and showing it as
// the system names the keys (`Win` or `Cmd` for `Super`, `Option` for a Mac's Alt).

import type { Platform } from './types.ts'

export interface KeyPress {
  ctrlKey: boolean
  altKey: boolean
  shiftKey: boolean
  metaKey: boolean
  /** `KeyboardEvent.code`: the physical key, whatever the keyboard layout. */
  code: string
}

export type Recorded =
  | { kind: 'shortcut'; shortcut: string }
  /** Only modifiers so far: wait for the key. */
  | { kind: 'waiting' }
  | { kind: 'refused'; reason: string }

const MODIFIER = /^(Control|Alt|Shift|Meta|OS)(Left|Right)?$/

// The keys Windows' hotkeys and the core's parser both accept (Escape cancels recording).
const NAMED = new Set([
  'Space', 'Enter', 'Tab', 'Backspace', 'Delete', 'Insert', 'Home', 'End', 'PageUp', 'PageDown',
  'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Pause',
  'Backquote', 'Minus', 'Equal', 'BracketLeft', 'BracketRight', 'Backslash', 'Semicolon', 'Quote',
  'Comma', 'Period', 'Slash',
  'NumpadAdd', 'NumpadSubtract', 'NumpadMultiply', 'NumpadDivide', 'NumpadDecimal', 'NumpadEnter',
])

/** The key's name in a shortcut, or null if it cannot be one. */
export function keyName(code: string): string | null {
  const letter = /^Key([A-Z])$/.exec(code)
  if (letter) return letter[1]
  const digit = /^Digit([0-9])$/.exec(code)
  if (digit) return digit[1]
  if (/^Numpad[0-9]$/.test(code) || /^F([1-9]|1[0-9]|2[0-4])$/.test(code) || NAMED.has(code)) return code
  return null
}

const HOLD: Record<Platform, string> = {
  windows: 'Hold Ctrl, Alt or the Windows key as well, so that typing never sets it off.',
  macos: 'Hold Control, Option or Command as well, so that typing never sets it off.',
  linux: 'Hold Ctrl, Alt or the Super key as well, so that typing never sets it off.',
}

export function record(press: KeyPress, platform: Platform = 'windows'): Recorded {
  if (MODIFIER.test(press.code)) return { kind: 'waiting' }
  const key = keyName(press.code)
  if (!key) return { kind: 'refused', reason: "That key can't be part of a shortcut." }
  if (!press.ctrlKey && !press.altKey && !press.metaKey) {
    return { kind: 'refused', reason: HOLD[platform] }
  }
  const parts = [press.ctrlKey && 'Ctrl', press.altKey && 'Alt', press.shiftKey && 'Shift', press.metaKey && 'Super', key]
  return { kind: 'shortcut', shortcut: parts.filter(Boolean).join('+') }
}

const KEY_NAMES: Record<Platform, Record<string, string>> = {
  windows: { Super: 'Win' },
  macos: { Super: 'Cmd', Alt: 'Option' },
  linux: {},
}

/** How a shortcut is shown: `Super` is the Windows key, or Command on a Mac. */
export const shortcutLabel = (shortcut: string, platform: Platform = 'windows') =>
  shortcut
    .split('+')
    .map((part) => KEY_NAMES[platform][part] ?? part)
    .join('+')
