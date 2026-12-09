import { test } from 'node:test'
import assert from 'node:assert/strict'
import { keyEnding, proLine, proSummary, supporter, unlocked } from './proStatus.ts'
import type { ProView } from './types.ts'
import { noPro } from './fixtures.ts'

// 2026-12-09 and 2027-01-08, at noon UTC.
const ISSUED = 1_796_817_600
const EXPIRES = 1_799_409_600

const pro = (over: Partial<ProView>): ProView => ({
  ...noPro,
  issued: ISSUED,
  expires: EXPIRES,
  hasKey: true,
  keyHint: 'B0F7',
  ...over,
})
const active = pro({ status: 'active', features: ['project.upscaling', 'read.catalogs'] })
const summary = (over: Partial<ProView>) => proSummary(pro(over), 'en-US')

test('a feature is unlocked only by an active entitlement that names it', () => {
  assert.equal(unlocked(active, 'project.upscaling'), true)
  assert.equal(unlocked(active, 'project.frame-generation'), false)
  assert.equal(unlocked(noPro, 'project.upscaling'), false)
  // What an expired entitlement named no longer counts, whatever the list says.
  assert.equal(unlocked({ ...active, status: 'expired' }, 'project.upscaling'), false)
  assert.equal(unlocked({ ...active, status: 'other-device' }, 'read.catalogs'), false)
})

test('a key is named by its end', () => {
  assert.equal(keyEnding('38B1460A-0FFDE22E-AE7E5B5A-2F13B0F7'), 'B0F7')
  assert.equal(keyEnding(' 38B1460A-0FFDE22E-AE7E5B5A-2F13B0F7 \n'), 'B0F7')
})

test('nothing is said where Pro was never switched on', () => {
  assert.deepEqual(proSummary(noPro), { tone: 'none', title: '', detail: '', retry: null })
})

test('active: yours for good, with no end date, and checked by itself', () => {
  const s = proSummary(active, 'en-US')
  assert.equal(s.tone, 'active')
  assert.equal(s.title, 'Pro is yours on this PC')
  assert.match(s.detail, /stays switched on: there is nothing to renew\./)
  assert.match(s.detail, /last on Dec 9, 2026\.$/)
  assert.doesNotMatch(s.detail, /Jan 8, 2027|until/, 'no date that reads like an end')
  assert.equal(s.retry, 'Check now')
})

test('active, but the last check failed: the date only as the day to put it right by', () => {
  const s = proSummary({ ...active, renewError: 'The licence service is not working right now. Try again later.' }, 'en-US')
  assert.equal(
    s.detail,
    'Raven Suite could not check your licence key just now. Pro stays on meanwhile; if no check goes through by Jan 8, 2027, it pauses until one does.',
  )
  assert.equal(s.retry, 'Check now')
  // Without the key there is nothing to check with, and no button that would.
  const keyless = proSummary({ ...active, hasKey: false, keyHint: null }, 'en-US')
  assert.match(keyless.detail, /^Your licence key is not stored on this PC.*after Jan 8, 2027\.$/)
  assert.equal(keyless.retry, null)
})

test('not checked for 30 days: paused, not run out', () => {
  const s = summary({ status: 'expired' })
  assert.equal(s.tone, 'warn')
  assert.equal(s.title, 'Pro is paused on this PC')
  assert.equal(
    s.detail,
    'Raven Suite checks your licence key now and then while this PC is online, and could not for 30 days: the last check was on Dec 9, 2026. Connect this PC to the internet and check now, and Pro is back at once.',
  )
  assert.equal(s.retry, 'Check now')
  const keyless = summary({ status: 'expired', hasKey: false })
  assert.match(keyless.detail, /Enter it below to switch Pro back on/)
  assert.equal(keyless.retry, null)
})

test('nothing on the Pro page speaks of a subscription', () => {
  for (const over of [{}, { renewError: 'x' }, { hasKey: false }]) {
    for (const status of ['active', 'expired', 'other-device', 'clock', 'unreadable', 'none'] as const) {
      const { title, detail } = summary({ status, ...over })
      assert.doesNotMatch(`${title} ${detail}`, /run out|expire|subscri|renewed|renewing|works until|lasted until/i, `${status} ${JSON.stringify(over)}`)
    }
  }
})

test('made for another PC', () => {
  const s = summary({ status: 'other-device' })
  assert.equal(s.title, 'Pro here was switched on for another PC')
  assert.equal(s.retry, 'Switch on for this PC')
  assert.equal(summary({ status: 'other-device', hasKey: false }).retry, null)
})

test('a wrong clock, a damaged file, a key without an entitlement', () => {
  assert.match(summary({ status: 'clock' }).detail, /^Your licence key was last checked on Dec 9, 2026, which is later than today/)
  assert.equal(summary({ status: 'clock' }).retry, 'Try again')
  assert.match(summary({ status: 'clock' }).detail, /Set the date and time in Windows, and Pro works again\.$/)
  const elsewhere = (platform: 'macos' | 'linux') => proSummary({ ...noPro, status: 'clock', hasKey: true }, 'en-US', platform)
  assert.match(elsewhere('macos').detail, /Set the date and time in System Settings, and Pro works again\.$/)
  assert.match(elsewhere('linux').detail, /Set the date and time in your system's settings, and Pro works again\.$/)
  assert.equal(summary({ status: 'unreadable', issued: null, expires: null }).retry, 'Repair now')
  assert.match(summary({ status: 'unreadable', hasKey: false }).detail, /^Enter your licence key/)
  const waiting = summary({ status: 'none', issued: null, expires: null })
  assert.deepEqual([waiting.tone, waiting.title, waiting.retry], ['warn', 'Pro is not switched on yet', 'Try now'])
})

test('every state that is not plain "active" or "none" is a warning', () => {
  for (const status of ['expired', 'other-device', 'clock', 'unreadable'] as const) {
    assert.equal(summary({ status }).tone, 'warn', status)
    assert.ok(summary({ status }).title, status)
  }
})

test('whoever has a key stored has paid: thanked, never asked to pay again', () => {
  for (const status of ['active', 'expired', 'other-device', 'clock', 'unreadable', 'none'] as const) {
    assert.equal(supporter(pro({ status })), true, status)
    assert.notEqual(proLine(pro({ status })), 'Support the project and get extras.', status)
  }
  assert.equal(supporter(noPro), false)
  assert.equal(proLine(noPro), 'Support the project and get extras.')
  assert.equal(proLine(active), 'Active on this PC. Thank you!')
  assert.equal(proLine(pro({ status: 'expired' })), 'Needs a look on this PC.')
  // Pro on without a stored key (its files were brought over): still a supporter.
  assert.equal(supporter({ ...active, hasKey: false, keyHint: null }), true)
})
