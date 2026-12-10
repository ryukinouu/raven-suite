// Window-wide UI state: short messages (toasts), the one confirmation dialog, and what the hub
// is busy with.

import { newForm } from './support.ts'

export type Tone = 'info' | 'error'

export interface Toast {
  id: number
  text: string
  tone: Tone
}

export const toasts: Toast[] = $state([])
let nextId = 1

export function toast(text: string, tone: Tone = 'info') {
  const id = nextId++
  toasts.push({ id, text, tone })
  setTimeout(() => dismiss(id), tone === 'error' ? 9000 : 4500)
}

export function dismiss(id: number) {
  const i = toasts.findIndex((t) => t.id === id)
  if (i >= 0) toasts.splice(i, 1)
}

export interface ConfirmOptions {
  title: string
  body: string
  confirm: string
  danger?: boolean
}

interface Pending extends ConfirmOptions {
  resolve: (ok: boolean) => void
}

export const dialog: { current: Pending | null } = $state({ current: null })

/** Shows the confirmation dialog; resolves true if the user confirms. */
export function confirm(options: ConfirmOptions): Promise<boolean> {
  dialog.current?.resolve(false)
  return new Promise((resolve) => {
    dialog.current = { ...options, resolve }
  })
}

export function answer(ok: boolean) {
  const pending = dialog.current
  dialog.current = null
  pending?.resolve(ok)
}

/** Work in progress that more than one part of the window shows. */
export const busy = $state({ checking: false, updatingHub: false, pro: false })

/** The Pro page's licence key field, and why the last try to activate did not work. A link
 *  (`ravensuite://activate?key=…`) fills the key in from outside the page. */
export const proForm = $state({ key: '', error: '' })

/** The "Get help" page: what is typed (kept while the window is open, and when sending fails),
 *  whether it is being sent, why it was not, and the number of the ticket just sent. */
export const help = $state({ form: newForm(), sending: false, error: '', sent: null as string | null })

/** The text of an error from the core (always a string) or anything else. */
export const errorText = (e: unknown) => (typeof e === 'string' ? e : e instanceof Error ? e.message : String(e))
