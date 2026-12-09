import { test } from 'node:test'
import assert from 'node:assert/strict'
import { keyEnding, proSummary, unlocked } from './proStatus.ts'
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

test('active: until when, and that it renews itself', () => {
  const s = proSummary(active, 'en-US')
  assert.equal(s.tone, 'active')
  assert.equal(s.title, 'Pro is active on this PC')
  assert.match(s.detail, /^It works until Jan 8, 2027, with or without a connection\./)
  assert.match(s.detail, /Last renewed Dec 9, 2026\.$/)
  assert.equal(s.retry, 'Renew now')
})

test('active, but the last renewal failed: only what is certain', () => {
  const s = proSummary({ ...active, renewError: 'The purchase was refunded, so Pro is not being renewed.' }, 'en-US')
  assert.equal(s.detail, 'It works until Jan 8, 2027.')
  assert.equal(s.retry, 'Renew now')
  // Without the key there is nothing to renew with, and no button that would.
  const keyless = proSummary({ ...active, hasKey: false, keyHint: null }, 'en-US')
  assert.equal(keyless.detail, 'It works until Jan 8, 2027.')
  assert.equal(keyless.retry, null)
})

test('expired', () => {
  const s = summary({ status: 'expired' })
  assert.equal(s.tone, 'warn')
  assert.equal(s.title, 'Pro has run out on this PC')
  assert.equal(
    s.detail,
    'It was last renewed on Dec 9, 2026 and lasted until Jan 8, 2027. Connect this PC to the internet and renew it.',
  )
  assert.equal(s.retry, 'Renew now')
  const keyless = summary({ status: 'expired', hasKey: false })
  assert.match(keyless.detail, /Enter your licence key below/)
  assert.equal(keyless.retry, null)
})

test('made for another PC', () => {
  const s = summary({ status: 'other-device' })
  assert.equal(s.title, 'Pro here was switched on for another PC')
  assert.equal(s.retry, 'Switch on for this PC')
  assert.equal(summary({ status: 'other-device', hasKey: false }).retry, null)
})

test('a wrong clock, a damaged file, a key without an entitlement', () => {
  assert.match(summary({ status: 'clock' }).detail, /^Pro was last renewed on Dec 9, 2026, which is later than today/)
  assert.equal(summary({ status: 'clock' }).retry, 'Try again')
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
