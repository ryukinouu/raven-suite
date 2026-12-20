// The licence service, run here in Node with Gumroad acted out and a key pair made for the
// tests:  npm test  (in licence-service)

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { generateKeyPairSync, verify } from 'node:crypto'
import { readFileSync } from 'node:fs'
import * as entry from '../src/index.js'
import { FEATURES, GUMROAD_VERIFY, LIFETIME, RETIRED, WAIT, handle } from '../src/service.js'

const pair = generateKeyPairSync('ed25519')
const env = {
  PRODUCT_ID: 'product-of-the-tests==',
  SIGNING_KEY: pair.privateKey.export({ type: 'pkcs8', format: 'pem' }),
}
const DEVICE = '0123456789abcdef0123456789abcdef'
const NOW = Date.UTC(2026, 11, 9, 12, 0, 0)
const now = () => NOW

const post = (body, headers = {}) =>
  new Request('https://licence.test/v1/activate', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', ...headers },
    body: typeof body === 'string' ? body : JSON.stringify(body),
  })

/** Gumroad's answer to a key check, as its API gives it: a purchase, with changes. */
const sold = (purchase = {}) => ({
  status: 200,
  body: {
    success: true,
    uses: 3,
    purchase: {
      product_id: env.PRODUCT_ID,
      product_name: 'Raven Suite Pro',
      license_key: 'not-looked-at',
      refunded: false,
      disputed: false,
      dispute_won: false,
      chargebacked: false,
      ...purchase,
    },
  },
})
const UNKNOWN = { status: 404, body: { success: false, message: 'That license does not exist for the provided product.' } }

/** A stand-in for `fetch` that answers as Gumroad would and keeps what it was asked. */
function gumroad(reply) {
  const calls = []
  const fetch = async (url, init) => {
    calls.push({ url, init })
    if (reply instanceof Error) throw reply
    const body = typeof reply.body === 'string' ? reply.body : JSON.stringify(reply.body)
    return new Response(body, { status: reply.status })
  }
  return { fetch, calls }
}

async function activate(reply, body = { key: 'A1B2C3D4-E5F60718-293A4B5C-6D7E8F90', device: DEVICE }, settings = env) {
  const store = gumroad(reply)
  const response = await handle(post(body), settings, { fetch: store.fetch, now })
  return { status: response.status, body: await response.json(), calls: store.calls, response }
}

const decode = (text) => Buffer.from(text, 'base64url')

test('a good key gets an entitlement for the device, for 30 days', async () => {
  const { status, body, response } = await activate(sold())
  assert.equal(status, 200)
  assert.deepEqual(Object.keys(body), ['entitlement'])
  assert.deepEqual(Object.keys(body.entitlement), ['payload', 'signature'])
  assert.match(body.entitlement.payload, /^[A-Za-z0-9_-]+$/, 'base64url without padding')
  assert.match(body.entitlement.signature, /^[A-Za-z0-9_-]{86}$/, '64 bytes as base64url without padding')

  const payload = JSON.parse(decode(body.entitlement.payload).toString('utf8'))
  const issued = Math.floor(NOW / 1000)
  assert.deepEqual(payload, {
    v: 1,
    tier: 'pro',
    features: [
      'project.upscaling',
      'project.frame-generation',
      'connect.find-players',
      'control.downscaling',
      'read.comics',
      'connect.friends',
    ],
    device: DEVICE,
    issued,
    expires: issued + 30 * 24 * 60 * 60,
  })
  assert.equal(LIFETIME, 30 * 24 * 60 * 60)
  assert.equal(response.headers.get('Cache-Control'), 'no-store')
})

test('the features are the Pro features of the catalog, and the retired ones', () => {
  const catalog = JSON.parse(readFileSync(new URL('../../catalog/apps.json', import.meta.url), 'utf8'))
  const ids = catalog.apps.flatMap((app) => app.pro.map((feature) => feature.id))
  assert.ok(ids.length > 0)
  assert.ok(RETIRED.every((id) => !ids.includes(id)))
  assert.deepEqual(FEATURES, [...ids, ...RETIRED])
})

test('the entitlement verifies with the public key, and not after one byte changes', async () => {
  const { body } = await activate(sold())
  const payload = decode(body.entitlement.payload)
  const signature = decode(body.entitlement.signature)
  assert.equal(signature.length, 64)
  assert.ok(verify(null, payload, pair.publicKey, signature), 'the signature is over the payload bytes as sent')

  for (const at of [0, Math.floor(payload.length / 2), payload.length - 1]) {
    const changed = Buffer.from(payload)
    changed[at] ^= 1
    assert.equal(verify(null, changed, pair.publicKey, signature), false, `payload byte ${at}`)
  }
  for (const at of [0, 31, 32, 63]) {
    const changed = Buffer.from(signature)
    changed[at] ^= 1
    assert.equal(verify(null, payload, pair.publicKey, changed), false, `signature byte ${at}`)
  }
  const other = generateKeyPairSync('ed25519').publicKey
  assert.equal(verify(null, payload, other, signature), false, 'another key')
})

test('Gumroad is asked about this product, without counting a use', async () => {
  const key = 'A1B2C3D4-E5F60718-293A4B5C-6D7E8F90'
  const { calls } = await activate(sold(), { key, device: DEVICE })
  assert.equal(calls.length, 1)
  assert.equal(calls[0].url, 'https://api.gumroad.com/v2/licenses/verify')
  assert.equal(calls[0].url, GUMROAD_VERIFY)
  assert.equal(calls[0].init.method, 'POST')
  assert.equal(calls[0].init.headers['Content-Type'], 'application/x-www-form-urlencoded')
  const form = new URLSearchParams(calls[0].init.body)
  assert.deepEqual(Object.fromEntries(form), {
    product_id: env.PRODUCT_ID,
    license_key: key,
    increment_uses_count: 'false',
  })
})

test('a key Gumroad does not know is refused', async () => {
  const { status, body } = await activate(UNKNOWN)
  assert.equal(status, 403)
  assert.deepEqual(body, { error: 'invalid-key' })
})

test('a disabled key and a key of another product are refused', async () => {
  const disabled = { status: 404, body: { success: false, message: 'This license key has been disabled.' } }
  assert.deepEqual((await activate(disabled)).body, { error: 'invalid-key' })
  const elsewhere = await activate(sold({ product_id: 'some-other-product==' }))
  assert.equal(elsewhere.status, 403)
  assert.deepEqual(elsewhere.body, { error: 'invalid-key' })
})

test('a refunded, charged back or disputed purchase is refused', async () => {
  for (const purchase of [
    { refunded: true },
    { chargebacked: true, disputed: true },
    { disputed: true },
    { refunded: true, chargebacked: true, disputed: true },
  ]) {
    const { status, body } = await activate(sold(purchase))
    assert.equal(status, 403, JSON.stringify(purchase))
    assert.deepEqual(body, { error: 'refunded' })
  }
})

test('a dispute the seller won leaves the purchase standing', async () => {
  const { status } = await activate(sold({ disputed: true, dispute_won: true, chargebacked: false }))
  assert.equal(status, 200)
})

test('when Gumroad cannot be asked, the answer is store-unreachable', async () => {
  for (const reply of [
    new TypeError('fetch failed'),
    new DOMException('The operation timed out.', 'TimeoutError'),
    { status: 500, body: { success: false, message: 'Something went wrong.' } },
    { status: 429, body: 'Too many requests' },
    { status: 200, body: '<html>maintenance</html>' },
    { status: 404, body: '<html>not found</html>' },
    { status: 200, body: { unexpected: true } },
  ]) {
    const { status, body } = await activate(reply)
    assert.equal(status, 502, reply instanceof Error ? reply.message : JSON.stringify(reply))
    assert.deepEqual(body, { error: 'store-unreachable' })
  }
})

test('malformed requests are refused before Gumroad is asked', async () => {
  const key = 'A1B2C3D4-E5F60718-293A4B5C-6D7E8F90'
  for (const body of [
    '',
    'not json',
    'null',
    '[]',
    '"text"',
    {},
    { key },
    { device: DEVICE },
    { key: '', device: DEVICE },
    { key: 42, device: DEVICE },
    { key: 'has a space', device: DEVICE },
    { key: 'k'.repeat(129), device: DEVICE },
    { key, device: 42 },
    { key, device: DEVICE.slice(1) },
    { key, device: DEVICE + '0' },
    { key, device: DEVICE.toUpperCase() },
    { key, device: 'g'.repeat(32) },
    { key, device: DEVICE, padding: 'x'.repeat(4000) },
  ]) {
    const { status, body: answer, calls } = await activate(sold(), body)
    assert.equal(status, 400, JSON.stringify(body).slice(0, 80))
    assert.deepEqual(answer, { error: 'bad-request' })
    assert.equal(calls.length, 0)
  }
})

test('only POST /v1/activate is answered', async () => {
  const store = gumroad(sold())
  const get = await handle(new Request('https://licence.test/v1/activate'), env, { fetch: store.fetch, now })
  assert.equal(get.status, 405)
  assert.equal(get.headers.get('Allow'), 'POST')
  assert.deepEqual(await get.json(), { error: 'method-not-allowed' })
  for (const path of ['/', '/v1', '/v1/activate/', '/v2/activate']) {
    const response = await handle(new Request(`https://licence.test${path}`, { method: 'POST', body: '{}' }), env, {
      fetch: store.fetch,
      now,
    })
    assert.equal(response.status, 404, path)
    assert.deepEqual(await response.json(), { error: 'not-found' })
  }
  assert.equal(store.calls.length, 0)
})

test('a service without its settings says so, and gives nothing away', async (t) => {
  t.mock.method(console, 'error', () => {})
  const body = { key: 'A1B2C3D4-E5F60718-293A4B5C-6D7E8F90', device: DEVICE }
  for (const settings of [
    { PRODUCT_ID: env.PRODUCT_ID },
    { SIGNING_KEY: env.SIGNING_KEY },
    { ...env, SIGNING_KEY: 'not a key' },
  ]) {
    const { status, body: answer } = await activate(sold(), body, settings)
    assert.equal(status, 500)
    assert.deepEqual(answer, { error: 'misconfigured' })
  }
  for (const call of console.error.mock.calls) {
    assert.ok(!String(call.arguments[0]).includes(body.key), 'the log does not hold the licence key')
  }
})

test('the signing key is read however the secret was pasted', async () => {
  const pem = env.SIGNING_KEY
  for (const pasted of [
    pem.replaceAll('\n', '\r\n'),
    pem.trim().replaceAll('\n', '\\n'),
    pem.replaceAll('\n', ''),
    `﻿${pem}\n\n`,
  ]) {
    const { status, body } = await activate(sold(), undefined, { ...env, SIGNING_KEY: pasted })
    assert.equal(status, 200)
    const { payload, signature } = body.entitlement
    assert.ok(verify(null, decode(payload), pair.publicKey, decode(signature)))
  }
})

test('the Worker answers through the same code, and its file exports nothing else', async () => {
  // The Workers runtime refuses to start a Worker whose main file exports anything it cannot
  // call, such as a constant.
  assert.deepEqual(Object.keys(entry), ['default'])
  assert.deepEqual(Object.keys(entry.default), ['fetch'])
  // Nothing here reaches Gumroad: a malformed request is refused first.
  const response = await entry.default.fetch(post('not json'), env)
  assert.equal(response.status, 400)
  assert.deepEqual(await response.json(), { error: 'bad-request' })
})

/** A stand-in for a rate limit: lets `allow` requests through per key, and keeps the keys asked. */
function limit(allow) {
  const counted = new Map()
  const keys = []
  return {
    keys,
    async limit({ key }) {
      keys.push(key)
      counted.set(key, (counted.get(key) ?? 0) + 1)
      return { success: counted.get(key) <= allow }
    },
  }
}

/** Sends one activation from an internet address, with Gumroad saying the key is good. */
async function from(address, settings, key = 'A1B2C3D4-E5F60718-293A4B5C-6D7E8F90') {
  const store = gumroad(sold())
  const response = await handle(post({ key, device: DEVICE }, { 'CF-Connecting-IP': address }), settings, {
    fetch: store.fetch,
    now,
  })
  return { status: response.status, body: await response.json(), calls: store.calls, response }
}

test('too many requests from one address are refused before Gumroad is asked', async () => {
  const settings = { ...env, BY_ADDRESS: limit(2) }
  assert.equal((await from('203.0.113.7', settings)).status, 200)
  assert.equal((await from('203.0.113.7', settings)).status, 200)
  const third = await from('203.0.113.7', settings)
  assert.equal(third.status, 429)
  assert.deepEqual(third.body, { error: 'too-many-requests' })
  assert.equal(third.response.headers.get('Retry-After'), String(WAIT))
  assert.equal(third.calls.length, 0, 'Gumroad is not asked')
  assert.equal((await from('198.51.100.20', settings)).status, 200, 'another address is not held up')
  assert.deepEqual(settings.BY_ADDRESS.keys.slice(0, 3), ['203.0.113.7', '203.0.113.7', '203.0.113.7'])
})

test('malformed requests count against their address too', async () => {
  const settings = { ...env, BY_ADDRESS: limit(1) }
  const send = (body) => handle(post(body, { 'CF-Connecting-IP': '203.0.113.7' }), settings, gumroad(sold()))
  assert.equal((await send('not json')).status, 400)
  assert.equal((await send('not json')).status, 429)
})

test('one key is checked only so often, from whatever address', async () => {
  const settings = { ...env, BY_KEY: limit(2) }
  const key = 'A1B2C3D4-E5F60718-293A4B5C-6D7E8F90'
  assert.equal((await from('203.0.113.1', settings, key)).status, 200)
  assert.equal((await from('203.0.113.2', settings, key)).status, 200)
  const third = await from('203.0.113.3', settings, key)
  assert.equal(third.status, 429)
  assert.deepEqual(third.body, { error: 'too-many-requests' })
  assert.equal(third.calls.length, 0, 'Gumroad is not asked')
  assert.equal((await from('203.0.113.3', settings, 'B1B2C3D4-E5F60718-293A4B5C-6D7E8F90')).status, 200, 'another key')
  // The limit counts by the key's SHA-256, never the key itself.
  const [counted] = settings.BY_KEY.keys
  assert.match(counted, /^[0-9a-f]{64}$/)
  assert.ok(!counted.includes(key.toLowerCase()) && !counted.includes(key))
})

test('a rate limit that fails lets requests through', async () => {
  const broken = { limit: async () => { throw new Error('the limit cannot be asked') } }
  const { status } = await from('203.0.113.7', { ...env, BY_ADDRESS: broken, BY_KEY: broken })
  assert.equal(status, 200)
})

test('wrangler.toml sets the limits the service counts by', () => {
  const toml = readFileSync(new URL('../wrangler.toml', import.meta.url), 'utf8')
  const limits = [...toml.matchAll(/\[\[ratelimits\]\]\s*name = "(\w+)"\s*namespace_id = "(\d+)"\s*simple = \{ limit = (\d+), period = (\d+) \}/g)]
  assert.deepEqual(
    limits.map(([, name, , allow, period]) => [name, Number(allow), Number(period)]),
    [
      ['BY_ADDRESS', 10, WAIT],
      ['BY_KEY', 5, WAIT],
      ['BY_DEVICE', 30, WAIT],
    ],
  )
  assert.equal(new Set(limits.map((limit) => limit[2])).size, limits.length, 'each limit has its own namespace')
})
