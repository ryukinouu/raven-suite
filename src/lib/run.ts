// What the buttons do. Each reports its own errors as a toast, so callers need not.

import * as api from './api.ts'
import { checkSummary, primaryFor } from './format.ts'
import type { AppView } from './types.ts'
import { busy, confirm, errorText, toast } from './ui.svelte.ts'

const list = (names: string[]) =>
  names.length <= 1 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`

/** Starts the app (or runs one of its actions), asking first if it would fight another app
 *  for something only one can use, such as the PSP's USB connection. */
export async function launch(app: AppView, actionId: string | null = null) {
  try {
    const outcome = await api.launchApp(app.id, actionId, false)
    if (outcome.kind === 'conflict') await resolveConflict(app, outcome, actionId)
  } catch (e) {
    toast(errorText(e), 'error')
  }
}

/** Asks whether to start `app` although running apps hold something it needs; starts it if so.
 *  Also used when the clash came from a Start-menu shortcut or the tray menu. */
export async function resolveConflict(
  app: AppView,
  conflict: { resource: string; with: string[] },
  actionId: string | null = null,
) {
  const others = list(conflict.with)
  const verb = conflict.with.length === 1 ? 'is' : 'are'
  const ok = await confirm({
    title: `${others} ${verb} using ${conflict.resource}`,
    body: `Only one app at a time can use ${conflict.resource}, so ${app.name} won't reach the PSP while ${others} ${verb} running.`,
    confirm: `Start ${app.name} anyway`,
  })
  if (!ok) return
  try {
    await api.launchApp(app.id, actionId, true)
  } catch (e) {
    toast(errorText(e), 'error')
  }
}

export async function install(app: AppView) {
  const updating = app.installState === 'installed'
  try {
    await api.installApp(app.id)
    toast(updating ? `${app.name} is up to date.` : `${app.name} is installed.`)
  } catch (e) {
    toast(errorText(e), 'error')
  }
}

export async function locate(app: AppView) {
  try {
    if (await api.locateApp(app.id)) toast(`Raven Suite will use your copy of ${app.product}.`)
  } catch (e) {
    toast(errorText(e), 'error')
  }
}

export async function remove(app: AppView) {
  const located = app.installed?.source === 'located'
  const ok = await confirm({
    title: `Remove ${app.name} from Raven Suite?`,
    body: located
      ? `Raven Suite will stop using your copy at ${app.installed?.path}. The file itself stays where it is.`
      : `The program Raven Suite downloaded is deleted. ${app.product}'s settings and files are kept.`,
    confirm: 'Remove',
    danger: true,
  })
  if (!ok) return
  try {
    await api.removeApp(app.id)
  } catch (e) {
    toast(errorText(e), 'error')
  }
}

export async function close(app: AppView) {
  try {
    await api.closeApp(app.id)
  } catch (e) {
    toast(errorText(e), 'error')
  }
}

export async function reveal(app: AppView) {
  try {
    await api.revealApp(app.id)
  } catch (e) {
    toast(errorText(e), 'error')
  }
}

export async function releases(app: AppView) {
  try {
    await api.openReleases(app.id)
  } catch (e) {
    toast(errorText(e), 'error')
  }
}

/** Updates Raven Suite itself: it closes, its installer runs, and the new version opens. */
export async function updateHub(version: string) {
  if (busy.updatingHub) return
  const ok = await confirm({
    title: `Update Raven Suite to ${version}?`,
    body: 'Raven Suite closes, updates itself and opens again in a few seconds. Apps you started keep running.',
    confirm: 'Update now',
  })
  if (!ok) return
  busy.updatingHub = true
  try {
    // On success the hub exits here; this only returns when the update could not start.
    await api.installHubUpdate()
  } catch (e) {
    toast(errorText(e), 'error')
  } finally {
    busy.updatingHub = false
  }
}

/** Looks for new versions of the apps, of the app list and of Raven Suite, and says what it
 *  found. */
export async function checkUpdates() {
  if (busy.checking) return
  busy.checking = true
  try {
    await api.checkUpdates()
    const found = checkSummary(await api.getSnapshot())
    toast(found.text, found.tone)
  } catch (e) {
    toast(errorText(e), 'error')
  } finally {
    busy.checking = false
  }
}

/** Opens Raven Suite's website in the browser. */
export async function website(page: 'home' | 'pro' | 'source' = 'home') {
  try {
    await api.openWebsite(page)
  } catch (e) {
    toast(errorText(e), 'error')
  }
}

/** The card's main button. */
export function primary(app: AppView) {
  const p = primaryFor(app)
  if (p.disabled) return
  switch (p.kind) {
    case 'install':
    case 'reinstall':
      return install(app)
    case 'launch':
    case 'show':
      return launch(app)
  }
}
