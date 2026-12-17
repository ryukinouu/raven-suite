// The hub's look: its theme and its font, chosen in Settings. Dark, Light and High contrast
// are everyone's; the other themes and the fonts are a thank-you to supporters. The themes and
// the fonts are those of PSP-Journal's reader; their colours and files are in themes.css and
// fonts.css. Everyone starts with Dark and the system's font.

import type { ProView } from './types.ts'

export interface Theme {
  /** What settings.json holds, and the name themes.css knows the theme by. */
  id: string
  name: string
  /** Paper with ink on it, or ink with light on it. */
  tone: 'dark' | 'light'
  about: string
  /** Everyone can wear it. The others come with Pro. */
  free: boolean
}

export interface Font {
  /** What settings.json holds, and the name fonts.css knows the font by. */
  id: string
  name: string
  about: string
}

// In the reader's order: Dark first, then the light ones, then the dark ones.
export const THEMES: Theme[] = [
  { id: 'dark', name: 'Dark', tone: 'dark', about: "Raven Suite's own look", free: true },
  { id: 'light', name: 'Light', tone: 'light', about: 'Paper, for daylight', free: true },
  { id: 'pink', name: 'Pink', tone: 'light', about: 'Rose paper, plum ink and hearts', free: false },
  { id: 'sepia', name: 'Sepia', tone: 'light', about: 'Old paper and brown ink', free: false },
  { id: 'forest', name: 'Forest', tone: 'light', about: 'Pale sage and leaves', free: false },
  { id: 'dusk', name: 'Dusk', tone: 'dark', about: 'A violet evening sky', free: false },
  { id: 'night', name: 'Night', tone: 'dark', about: 'Black and amber, for a dark room', free: false },
  { id: 'contrast', name: 'High contrast', tone: 'dark', about: 'White and yellow on black', free: true },
  { id: 'mono', name: 'Monochrome', tone: 'dark', about: 'Black, white and grey, with no colour', free: false },
]

export const FONTS: Font[] = [
  { id: 'default', name: 'Default', about: "Your system's own font" },
  { id: 'serif', name: 'Serif', about: 'A book face made for screens' },
  { id: 'sans', name: 'Sans', about: 'Letters made to be told apart at a glance' },
  { id: 'classic', name: 'Classic', about: 'A traditional book face' },
  { id: 'slab', name: 'Slab', about: 'Sturdy slab serifs' },
  { id: 'rounded', name: 'Rounded', about: 'A soft, round sans' },
  { id: 'dyslexic', name: 'Dyslexic', about: 'Heavy-bottomed, widely spaced letters' },
]

export const DEFAULT_THEME = 'dark'
export const DEFAULT_FONT = 'default'

/** The look a window has: a theme and a font by their ids. */
export interface Look {
  theme: string
  font: string
}

export const DEFAULT_LOOK: Look = { theme: DEFAULT_THEME, font: DEFAULT_FONT }

export const theme = (id: string): Theme => THEMES.find((t) => t.id === id) ?? THEMES[0]
export const font = (id: string): Font => FONTS.find((f) => f.id === id) ?? FONTS[0]

/** The themes everyone can wear, by id. */
export const FREE_THEMES: string[] = THEMES.filter((t) => t.free).map((t) => t.id)

/** Whether Pro's part of the look can be chosen on this PC: the other themes, and the fonts. */
export const canChoose = (pro: ProView): boolean => pro.status === 'active'

/** Whether this theme can be chosen on this PC. */
export const themeOpen = (id: string, pro: ProView): boolean => theme(id).free || canChoose(pro)

/** Whether this font can be chosen on this PC: the system's own always can. */
export const fontOpen = (id: string, pro: ProView): boolean => font(id).id === DEFAULT_FONT || canChoose(pro)

/**
 * The look the window takes: what was chosen in Settings, where that is everyone's or Pro is
 * on, and Raven Suite's own otherwise. The choice itself is kept, so it is back the moment Pro
 * is.
 */
export function look(chosen: Look, pro: ProView): Look {
  const t = theme(chosen.theme).id
  const f = font(chosen.font).id
  return { theme: themeOpen(t, pro) ? t : DEFAULT_THEME, font: fontOpen(f, pro) ? f : DEFAULT_FONT }
}
