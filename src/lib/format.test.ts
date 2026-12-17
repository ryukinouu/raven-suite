import { test } from 'node:test'
import assert from 'node:assert/strict'
import {
  checkSummary,
  editionLabel,
  formatSize,
  hitVerb,
  metaLine,
  nameList,
  offered,
  primaryFor,
  proSwitchLine,
  proVersionWaits,
  proWaitLine,
  shortMeta,
  statusFor,
  versionLabel,
} from './format.ts'
import type { Snapshot } from './types.ts'
import { appView, connect, noPro, project, read } from './fixtures.ts'

const installed = (over = {}) =>
  appView({
    ...project,
    installState: 'installed',
    installed: {
      source: 'downloaded',
      path: 'C:\\x\\PSP-Projector.exe',
      tag: 'project-v0.2.0',
      version: 'v0.2.0',
      publishedAt: '2026-12-07T06:57:01Z',
      installedAt: 0,
      pro: false,
    },
    ...over,
  })

test('version labels', () => {
  assert.equal(versionLabel('v0.2.0', null), 'v0.2.0')
  assert.equal(versionLabel('1.4', null), 'v1.4')
  assert.equal(versionLabel('latest', '2026-12-03T19:24:06Z', 'en-US'), 'Build of Dec 3, 2026')
  assert.equal(versionLabel('nightly', null), 'nightly')
  assert.equal(versionLabel(null, null), 'Unknown version')
})

test('sizes', () => {
  assert.equal(formatSize(487936), '477 KB')
  assert.equal(formatSize(16023803), '15.3 MB')
  assert.equal(formatSize(10), '1 KB')
})

test('the main button follows the state', () => {
  assert.equal(primaryFor(project).label, 'Install')
  assert.equal(primaryFor(project).disabled, false)
  assert.deepEqual(primaryFor(connect), { kind: 'none', label: 'Coming soon', disabled: true })
  assert.equal(primaryFor(installed()).kind, 'launch')
  assert.equal(primaryFor(installed({ running: true })).kind, 'show')
  assert.equal(primaryFor(installed({ installState: 'missing' })).kind, 'reinstall')
  assert.equal(primaryFor(appView({ ...project, busy: true })).label, 'Installing…')
  const noAsset = appView({
    ...project,
    latest: { tag: 'project-v9', version: 'v9', publishedAt: null, htmlUrl: '', size: null, hasAsset: false, pro: false },
  })
  assert.equal(primaryFor(noAsset).disabled, true)
  const offline = appView({ ...project, releaseError: 'Could not reach GitHub.' })
  assert.equal(primaryFor(offline).hint, 'Could not reach GitHub.')
  assert.equal(primaryFor(appView({ ...project, needsHub: '0.3.0' })).label, 'Update Raven Suite')
})

test('status pills', () => {
  assert.equal(statusFor(project).label, 'Not installed')
  assert.equal(statusFor(installed()).label, 'Installed')
  assert.equal(statusFor(installed({ updateAvailable: true })).tone, 'update')
  assert.equal(statusFor(installed({ running: true, updateAvailable: true })).label, 'Running')
  assert.equal(statusFor(connect).tone, 'soon')
})

test('meta line', () => {
  assert.equal(metaLine(installed()), 'v0.2.0 · installed by Raven Suite')
  const behind = installed({
    updateAvailable: true,
    latest: { tag: 'project-v0.3.0', version: 'v0.3.0', publishedAt: null, htmlUrl: '', size: 1, hasAsset: true, pro: false },
  })
  assert.equal(metaLine(behind), 'v0.2.0 · installed by Raven Suite · v0.3.0 available')
  const fresh = appView({
    ...read,
    latest: {
      tag: 'read-latest',
      version: 'latest',
      publishedAt: '2026-12-03T19:24:06Z',
      htmlUrl: '',
      size: 16023803,
      hasAsset: true,
      pro: false,
    },
  })
  assert.equal(metaLine(fresh, 'en-US'), 'Build of Dec 3, 2026 · 15.3 MB')
  assert.equal(metaLine(connect), 'In development')
  assert.equal(metaLine(project), 'Checking GitHub…')
})

test('search result verbs', () => {
  const demo = project.actions[0]
  const folder = project.actions[2]
  assert.deepEqual(hitVerb({ app: project, action: demo, score: 1 }), { label: 'Not installed', disabled: true })
  assert.deepEqual(hitVerb({ app: installed(), action: demo, score: 1 }), { label: 'Start', disabled: false })
  assert.equal(hitVerb({ app: installed({ running: true }), action: demo, score: 1 }).disabled, true)
  assert.deepEqual(hitVerb({ app: project, action: folder, score: 1 }), { label: 'Open', disabled: false })
  assert.equal(hitVerb({ app: installed({ running: true }), score: 1 }).label, 'Open')
})

test('the short line on a card', () => {
  assert.equal(shortMeta(connect), 'In development')
  assert.equal(shortMeta(installed({ updateAvailable: true })), 'v0.2.0')
  const fresh = appView({
    ...project,
    latest: { tag: 'project-v0.2.0', version: 'v0.2.0', publishedAt: null, htmlUrl: '', size: 487936, hasAsset: true, pro: false },
  })
  assert.equal(shortMeta(fresh), 'v0.2.0 · 477 KB')
  assert.equal(shortMeta(project), 'Checking GitHub…')
  assert.equal(shortMeta(appView({ ...project, releaseError: 'Could not reach GitHub.' })), 'Could not reach GitHub.')
})

test('what a check for updates found', () => {
  const snapshot = (over: Partial<Snapshot>): Snapshot => ({
    hubVersion: '0.2.0',
    hubUpdate: null,
    catalog: { source: 'online', revision: 3 },
    apps: [installed(), read, connect],
    pro: noPro,
    platform: 'windows',
    ...over,
  })
  assert.deepEqual(checkSummary(snapshot({})), { text: 'Everything is up to date.', tone: 'info' })
  assert.equal(checkSummary(snapshot({ apps: [installed({ updateAvailable: true }), read] })).text, 'Project has an update.')
  const both = [installed({ updateAvailable: true }), installed({ id: 'read', name: 'Read', updateAvailable: true })]
  assert.equal(
    checkSummary(snapshot({ apps: both, hubUpdate: { version: '0.3.0', notes: null } })).text,
    'Raven Suite 0.3.0 is available. Project and Read have updates.',
  )
  // An update for an app that is not installed is not news; an app still in development is not asked about.
  assert.equal(checkSummary(snapshot({ apps: [appView({ ...project, updateAvailable: true })] })).tone, 'info')
  const offline = appView({ ...read, releaseError: 'Could not reach GitHub.' })
  assert.deepEqual(checkSummary(snapshot({ apps: [installed(), offline] })), {
    text: 'Could not reach GitHub.',
    tone: 'error',
  })
})

test('apps not on this system yet are coming later, and not offered', () => {
  const later = appView({ ...project, notYetOn: 'Linux' })
  assert.equal(offered(later), false)
  assert.equal(offered(project), true)
  assert.equal(offered(connect), false)
  assert.deepEqual(primaryFor(later), {
    kind: 'none',
    label: 'Coming later',
    disabled: true,
    hint: 'Project is not available on Linux yet.',
  })
  assert.deepEqual(statusFor(later), { label: 'Not on Linux yet', tone: 'soon' })
  assert.equal(metaLine(later), 'Coming to Linux later')
  assert.equal(shortMeta(appView({ ...project, notYetOn: 'macOS' })), 'Coming to macOS later')
  // Coming soon stays coming soon everywhere.
  assert.deepEqual(statusFor(appView({ ...connect, notYetOn: 'Linux' })), { label: 'Coming soon', tone: 'soon' })
  // Not counted when checking for updates, even with an error from GitHub.
  const failing = appView({ ...later, releaseError: 'Could not reach GitHub.' })
  const snapshot: Snapshot = {
    hubVersion: '0.4.0',
    hubUpdate: null,
    catalog: { source: 'online', revision: 9 },
    apps: [failing, read],
    pro: noPro,
    platform: 'linux',
  }
  assert.deepEqual(checkSummary(snapshot), { text: 'Everything is up to date.', tone: 'info' })
})

test('an app\'s Pro version is named, and offered in place of the other build', () => {
  assert.equal(editionLabel('v1.1.0', true), 'v1.1.0 Pro')
  assert.equal(editionLabel('v1.1.0', false), 'v1.1.0')

  const latest = { tag: 'project-v1.1.0', version: 'v1.1.0', publishedAt: null, htmlUrl: '', size: 600, hasAsset: true }
  const base = installed({ proBuild: true })
  const waiting = appView({ ...base, updateAvailable: true, latest: { ...latest, pro: true } })
  assert.equal(proVersionWaits(waiting), true)
  assert.deepEqual(statusFor(waiting), { label: 'Pro version ready', tone: 'update' })
  assert.equal(metaLine(waiting), 'v0.2.0 · installed by Raven Suite · v1.1.0 Pro available')

  // An ordinary update, and a Pro version that is already the one installed.
  const update = appView({ ...base, updateAvailable: true, latest: { ...latest, pro: false } })
  assert.equal(proVersionWaits(update), false)
  assert.deepEqual(statusFor(update), { label: 'Update available', tone: 'update' })
  const pro = appView({
    ...base,
    installed: { ...base.installed!, tag: 'project-v1.1.0', version: 'v1.1.0', pro: true },
    latest: { ...latest, pro: true },
  })
  assert.equal(proVersionWaits(pro), false)
  assert.equal(shortMeta(pro), 'v1.1.0 Pro')
  assert.equal(metaLine(pro), 'v1.1.0 Pro · installed by Raven Suite')
  assert.equal(shortMeta(appView({ ...project, latest: { ...latest, pro: true } })), 'v1.1.0 Pro · 1 KB')
})

test('what is said after Pro put the Pro versions in place', () => {
  assert.equal(nameList([]), '')
  assert.equal(nameList(['Project']), 'Project')
  assert.equal(nameList(['Project', 'Read']), 'Project and Read')
  assert.equal(nameList(['Project', 'Read', 'Control']), 'Project, Read and Control')
  assert.equal(proSwitchLine(['Read']), 'Read is now its Pro version.')
  assert.equal(proSwitchLine(['Project', 'Read']), 'Project and Read are now their Pro versions.')
  assert.equal(proWaitLine(['Connect']), 'Close Connect and update it to get its Pro version.')
  assert.equal(proWaitLine(['Connect', 'Control']), 'Close Connect and Control and update them to get their Pro versions.')
})
