// What a card or a search result says about an app, worked out from its state.

import type { AppView, Snapshot } from './types.ts'
import type { Hit } from './search.ts'

export function formatDate(iso: string, locale?: string): string {
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return iso
  return d.toLocaleDateString(locale, { month: 'short', day: 'numeric', year: 'numeric' })
}

/** `v0.2.0` stays as it is; a rolling tag such as `latest` becomes "Build of Dec 3, 2026". */
export function versionLabel(tag: string | null, publishedAt: string | null, locale?: string): string {
  if (!tag) return 'Unknown version'
  if (/^v?\d+(\.\d+)*/.test(tag)) return tag.startsWith('v') ? tag : `v${tag}`
  if (publishedAt) return `Build of ${formatDate(publishedAt, locale)}`
  return tag
}

/** A version with its build named: an app's Pro version is "v1.1.0 Pro". */
export const editionLabel = (version: string, pro: boolean): string => (pro ? `${version} Pro` : version)

/** Whether what waits for the app is its Pro version, in place of the build that is installed. */
export const proVersionWaits = (app: AppView): boolean =>
  app.updateAvailable && !!app.latest?.pro && !!app.installed && !app.installed.pro

/** "Project", "Project and Read", "Project, Read and Control". */
export function nameList(names: string[]): string {
  if (names.length <= 1) return names.join('')
  return `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`
}

/** What is said once Pro has put the Pro versions of installed apps in place. */
export const proSwitchLine = (names: string[]): string =>
  `${nameList(names)} ${names.length === 1 ? 'is now its Pro version' : 'are now their Pro versions'}.`

/** And about the apps that are open, which get theirs with an update. */
export const proWaitLine = (names: string[]): string =>
  names.length === 1
    ? `Close ${names[0]} and update it to get its Pro version.`
    : `Close ${nameList(names)} and update them to get their Pro versions.`

/** Whether the app can be installed and used here: released, with a program for this system. */
export const offered = (app: AppView): boolean => app.status === 'available' && !app.notYetOn

export function formatSize(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}

export type PrimaryKind = 'install' | 'reinstall' | 'launch' | 'show' | 'none'

export interface Primary {
  kind: PrimaryKind
  label: string
  disabled: boolean
  /** Why it is disabled, or what it will do. */
  hint?: string
}

/** The card's main button. */
export function primaryFor(app: AppView): Primary {
  if (app.status !== 'available') return { kind: 'none', label: 'Coming soon', disabled: true }
  if (app.notYetOn)
    return {
      kind: 'none',
      label: 'Coming later',
      disabled: true,
      hint: `${app.name} is not available on ${app.notYetOn} yet.`,
    }
  if (app.needsHub)
    return {
      kind: 'none',
      label: 'Update Raven Suite',
      disabled: true,
      hint: `${app.name} needs Raven Suite ${app.needsHub} or newer.`,
    }
  if (app.busy) return { kind: 'none', label: 'Installing…', disabled: true }
  switch (app.installState) {
    case 'installed':
      return app.running
        ? { kind: 'show', label: 'Open', disabled: false, hint: `Bring ${app.name}'s window to the front` }
        : { kind: 'launch', label: 'Launch', disabled: false }
    case 'missing':
      return { kind: 'reinstall', label: 'Reinstall', disabled: false, hint: 'The program file is gone.' }
    default:
      if (app.latest && !app.latest.hasAsset)
        return {
          kind: 'install',
          label: 'Install',
          disabled: true,
          hint: `The release ${app.latest.version} has no program to download.`,
        }
      if (!app.latest && app.releaseError)
        return { kind: 'install', label: 'Install', disabled: true, hint: app.releaseError }
      return { kind: 'install', label: 'Install', disabled: false }
  }
}

export type Tone = 'running' | 'update' | 'installed' | 'idle' | 'soon' | 'warn'

export function statusFor(app: AppView): { label: string; tone: Tone } {
  if (app.status !== 'available') return { label: 'Coming soon', tone: 'soon' }
  if (app.notYetOn) return { label: `Not on ${app.notYetOn} yet`, tone: 'soon' }
  if (app.busy) return { label: 'Installing', tone: 'idle' }
  if (app.running) return { label: 'Running', tone: 'running' }
  if (app.installState === 'missing') return { label: 'Missing', tone: 'warn' }
  if (app.installState === 'installed')
    return app.updateAvailable
      ? { label: proVersionWaits(app) ? 'Pro version ready' : 'Update available', tone: 'update' }
      : { label: 'Installed', tone: 'installed' }
  return { label: 'Not installed', tone: 'idle' }
}

/** The small line under the tagline: version, where it came from, what is newer. */
export function metaLine(app: AppView, locale?: string): string {
  if (app.status !== 'available') return 'In development'
  if (app.notYetOn) return `Coming to ${app.notYetOn} later`
  const parts: string[] = []
  if (app.installed) {
    parts.push(editionLabel(versionLabel(app.installed.version, app.installed.publishedAt, locale), app.installed.pro))
    parts.push(app.installed.source === 'located' ? 'your copy' : 'installed by Raven Suite')
    if (app.updateAvailable && app.latest)
      parts.push(
        `${editionLabel(versionLabel(app.latest.version, app.latest.publishedAt, locale), app.latest.pro)} available`,
      )
  } else if (app.latest) {
    parts.push(editionLabel(versionLabel(app.latest.version, app.latest.publishedAt, locale), app.latest.pro))
    if (app.latest.size) parts.push(formatSize(app.latest.size))
  } else {
    parts.push(app.releaseError ?? 'Checking GitHub…')
  }
  if (app.releaseStale) parts.push('offline')
  return parts.join(' · ')
}

/** The few words a card has room for: the version in use, or the one that would be installed. */
export function shortMeta(app: AppView, locale?: string): string {
  if (app.status !== 'available') return 'In development'
  if (app.notYetOn) return `Coming to ${app.notYetOn} later`
  if (app.installed)
    return editionLabel(versionLabel(app.installed.version, app.installed.publishedAt, locale), app.installed.pro)
  if (app.latest) {
    const version = editionLabel(versionLabel(app.latest.version, app.latest.publishedAt, locale), app.latest.pro)
    return app.latest.size ? `${version} · ${formatSize(app.latest.size)}` : version
  }
  return app.releaseError ?? 'Checking GitHub…'
}

/** What pressing Enter on a search result does, and whether it can. */
export function hitVerb(hit: Hit): { label: string; disabled: boolean } {
  const { app, action } = hit
  if (!action) {
    const p = primaryFor(app)
    return { label: p.label, disabled: p.disabled }
  }
  if (action.kind === 'open') return { label: 'Open', disabled: false }
  if (app.installState !== 'installed') return { label: 'Not installed', disabled: true }
  if (action.needsNotRunning && app.running) return { label: `Close ${app.name} first`, disabled: true }
  return { label: 'Start', disabled: false }
}

const listOf = (names: string[]) =>
  names.length <= 1 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`

/** What to say after "Check for updates": what is new, that nothing is, or why it is not known. */
export function checkSummary(snapshot: Snapshot): { text: string; tone: 'info' | 'error' } {
  const available = snapshot.apps.filter(offered)
  const failed = available.find((a) => a.releaseError)
  if (failed?.releaseError) return { text: failed.releaseError, tone: 'error' }
  const news: string[] = []
  if (snapshot.hubUpdate) news.push(`Raven Suite ${snapshot.hubUpdate.version} is available.`)
  const updates = available.filter((a) => a.installState === 'installed' && a.updateAvailable).map((a) => a.name)
  if (updates.length === 1) news.push(`${updates[0]} has an update.`)
  else if (updates.length > 1) news.push(`${listOf(updates)} have updates.`)
  return { text: news.length ? news.join(' ') : 'Everything is up to date.', tone: 'info' }
}
