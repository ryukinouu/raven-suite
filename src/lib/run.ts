// What the buttons do. Each reports its own errors as a toast, so callers need not.

import * as api from './api.ts'
import { checkSummary, primaryFor, proSwitchLine, proWaitLine } from './format.ts'
import { go } from './nav.svelte.ts'
import { keyEnding } from './proStatus.ts'
import { uninstallEffect } from './platform.ts'
import type { AppView, Platform, ProView } from './types.ts'
import { ask, busy, confirm, errorText, proForm, toast } from './ui.svelte.ts'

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

/** Removes Raven Suite from this computer, after asking; with the dialog's box ticked, the
 *  apps it installed and its settings go too. On success the hub exits. */
export async function uninstallHub(platform: Platform, pro: ProView) {
  if (busy.uninstalling) return
  const proNote = pro.hasKey ? ' Removing the settings also takes Pro off here; your key switches it on again.' : ''
  const { ok, checked } = await ask({
    title: 'Uninstall Raven Suite?',
    body: `${uninstallEffect(platform)} Each app's own settings and files stay, and nothing on your PSP changes.${proNote}`,
    option: 'Also remove the apps Raven Suite installed, and its settings',
    confirm: 'Uninstall',
    danger: true,
  })
  if (!ok) return
  busy.uninstalling = true
  try {
    // On success the hub exits here; this only returns when it could not be removed.
    await api.uninstallHub(checked)
  } catch (e) {
    toast(errorText(e), 'error')
  } finally {
    busy.uninstalling = false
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

/** Switches Pro on with the licence key in the Pro page's field. Why it did not work, when it
 *  did not, stays on the page under the field. */
export async function activatePro() {
  if (busy.pro) return
  busy.pro = true
  proForm.error = ''
  try {
    await api.activatePro(proForm.key)
    proForm.key = ''
    toast('Raven Suite Pro is active on this PC. Thank you for your support!')
    void getProVersions()
  } catch (e) {
    proForm.error = errorText(e)
  } finally {
    busy.pro = false
  }
}

/** With Pro on, the installed apps become their Pro versions: says which did, and which are
 *  open and wait for their update. Says nothing when there was nothing to change. */
export async function getProVersions() {
  try {
    const { switched, waiting } = await api.getProVersions()
    if (switched.length) toast(proSwitchLine(switched))
    if (waiting.length) toast(proWaitLine(waiting))
  } catch {
    // The apps' pages still offer their Pro versions.
  }
}

/** A link asked to switch Pro on (`ravensuite://activate?key=…`): shows the Pro page with the
 *  key filled in, and asks first. Any web page can make such a link, so nothing happens
 *  without a yes. */
export async function activateFromLink(key: string | null, pro: ProView) {
  go({ name: 'pro' })
  if (!api.proOpen || !key) return
  if (pro.hasKey) {
    // One key at a time: the stored one is kept until it is removed on the Pro page.
    if (pro.status === 'active') toast('Pro is already active on this PC.')
    else toast('A licence key is already stored on this PC. Remove it on this page to use the one from the link.')
    return
  }
  proForm.key = key
  proForm.error = ''
  const ok = await confirm({
    title: 'Switch on Raven Suite Pro on this PC?',
    body: `The link you opened carries the licence key ending in ${keyEnding(key)}. Raven Suite will check it and switch Pro on with it.`,
    confirm: 'Activate',
  })
  if (ok) await activatePro()
}

/** Asks the licence service for a fresh entitlement now. */
export async function renewPro() {
  if (busy.pro) return
  busy.pro = true
  try {
    await api.renewPro()
    toast('Your licence key is checked: Pro is on.')
  } catch (e) {
    toast(errorText(e), 'error')
  } finally {
    busy.pro = false
  }
}

export async function removePro() {
  if (busy.pro) return
  const ok = await confirm({
    title: 'Remove Pro from this PC?',
    body: "Pro's features are switched off here, and the licence key is forgotten. Your purchase is not affected: the same key switches Pro on again, on this PC or another.",
    confirm: 'Remove',
    danger: true,
  })
  if (!ok) return
  busy.pro = true
  try {
    await api.removePro()
    proForm.error = ''
    toast('Pro was removed from this PC.')
  } catch (e) {
    toast(errorText(e), 'error')
  } finally {
    busy.pro = false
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
