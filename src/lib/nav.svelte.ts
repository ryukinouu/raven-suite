// Where the window is: which page shows, and whether the search palette is open.

export type Page =
  | { name: 'home' }
  | { name: 'app'; id: string }
  | { name: 'pro' }
  | { name: 'settings' }
  /** Get help: a support ticket, about the app whose page it was opened from, if any. */
  | { name: 'help'; app?: string }

export const nav: { page: Page; palette: boolean } = $state({ page: { name: 'home' }, palette: false })

export function go(page: Page) {
  nav.page = page
  nav.palette = false
}

export function openPalette() {
  nav.palette = true
}

export function closePalette() {
  nav.palette = false
}
