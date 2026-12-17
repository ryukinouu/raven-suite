// The Pro versions' part of the licence service, run here in Node with GitHub acted out and a
// key pair made for the tests:  npm test  (in licence-service)

import { test, beforeEach } from 'node:test'
import assert from 'node:assert/strict'
import { generateKeyPairSync } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { handle, seal } from '../src/service.js'
import { GITHUB_API, LIST_AGE, PRO_APPS, forgetLists, newest, proApps } from '../src/proversions.js'

const pair = generateKeyPairSync('ed25519')
const other = generateKeyPairSync('ed25519')
const pem = (key) => key.export({ type: 'pkcs8', format: 'pem' })
const env = {
  PRODUCT_ID: 'product-of-the-tests==',
  SIGNING_KEY: pem(pair.privateKey),
  PRO_RELEASES_REPO: 'someone/pro-releases',
  PRO_RELEASES_TOKEN: 'token-of-the-tests',
}
const DEVICE = '0123456789abcdef0123456789abcdef'
const NOW = Date.UTC(2026, 11, 16, 12, 0, 0)
const SECONDS = Math.floor(NOW / 1000)
const HEX = '191ade2c5482122f44c2497236c4757631c88bddce3d91a7eaac5410b529d8a5'

const APPS = [
  { id: 'project', prefix: 'project-', assets: { windows: 'PSP-Projector.exe', linux: 'PSP-Projector-linux-x86_64' } },
  { id: 'read', prefix: 'read-', assets: { windows: 'PSP-Journal.exe', macos: 'PSP-Journal-macos.zip' } },
]

beforeEach(() => forgetLists())

/** An entitlement as the service signs one, with changes. */
const entitlement = (changes = {}, key = pair.privateKey) =>
  seal(
    JSON.stringify({
      v: 1,
      tier: 'pro',
      features: ['project.upscaling'],
      device: DEVICE,
      issued: SECONDS - 3600,
      expires: SECONDS + 29 * 24 * 60 * 60,
      ...changes,
    }),
    pem(key),
  )

const release = (tag, published, assets, more = {}) => ({
  tag_name: tag,
  published_at: published,
  draft: false,
  prerelease: false,
  assets: assets.map(([name, id, size]) => ({ id, name, size, digest: `sha256:${HEX}` })),
  ...more,
})

const RELEASES = [
  release('project-v1.0.0', '2026-12-10T00:00:00Z', [['PSP-Projector.exe', 10, 500]]),
  release('project-v1.1.0', '2026-12-16T00:00:00Z', [
    ['PSP-Projector.exe', 11, 600],
    ['PSP-Projector-linux-x86_64', 12, 700],
  ]),
  release('project-v1.2.0', '2026-12-17T00:00:00Z', [['PSP-Projector.exe', 13, 800]], { draft: true }),
  release('read-v2.1.0', '2026-12-16T01:00:00Z', [['PSP-Journal.exe', 21, 900]]),
  release('control-v0.5.0', '2026-12-16T02:00:00Z', [['PSP-Controller.exe', 31, 100]]),
]

/** A stand-in for `fetch` that answers as GitHub would and keeps what it was asked. */
function github(releases = RELEASES, { fail = false, etag = '"one"' } = {}) {
  const calls = []
  const fetch = async (url, init = {}) => {
    calls.push({ url, init })
    if (fail) throw new TypeError('fetch failed')
    if (url === `${GITHUB_API}/repos/someone/pro-releases/releases?per_page=100`) {
      if (init.headers['If-None-Match'] === etag) return new Response(null, { status: 304 })
      return new Response(JSON.stringify(releases), { status: 200, headers: { ETag: etag } })
    }
    const asset = url.match(/\/repos\/someone\/pro-releases\/releases\/assets\/(\d+)$/)
    if (asset) {
      return new Response(null, { status: 302, headers: { Location: `https://files.test/signed/${asset[1]}?sig=abc` } })
    }
    return new Response('{}', { status: 404 })
  }
  return { fetch, calls }
}

async function ask(path, body, { store = github(), settings = env, at = NOW } = {}) {
  const request = new Request(`https://licence.test${path}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: typeof body === 'string' ? body : JSON.stringify(body),
  })
  const response = await handle(request, settings, { fetch: store.fetch, now: () => at, proApps: APPS })
  return { status: response.status, body: await response.json(), calls: store.calls, response }
}

test('the apps with a Pro version are the catalog entries marked pro_build', () => {
  const catalog = JSON.parse(readFileSync(new URL('../../catalog/apps.json', import.meta.url), 'utf8'))
  const marked = catalog.apps.filter((app) => app.release.pro_build === true)
  assert.deepEqual(PRO_APPS.map((app) => app.id), marked.map((app) => app.id))
  for (const app of marked) {
    assert.ok(app.pro.length > 0, `${app.id} has Pro features`)
    assert.equal(typeof app.release.pick.prefix, 'string', `${app.id} is picked by a tag prefix`)
  }
  // An app has a Pro version exactly when it has Pro features.
  assert.deepEqual(marked.map((app) => app.id), catalog.apps.filter((app) => app.pro.length > 0).map((app) => app.id))
  const [first] = proApps({
    apps: [{ id: 'x', release: { pro_build: true, pick: { prefix: 'x-' }, asset: 'X.exe', assets: { linux: 'X-linux', windows: 'no' } } }],
  })
  assert.deepEqual(first, { id: 'x', prefix: 'x-', assets: { linux: 'X-linux', windows: 'X.exe' } })
})

test('a supporter is told the newest Pro version of each app, for the system asked about', async () => {
  const { status, body, calls, response } = await ask('/v1/pro/releases', { entitlement: await entitlement(), os: 'windows' })
  assert.equal(status, 200)
  assert.deepEqual(body, {
    releases: {
      project: {
        tag: 'project-v1.1.0',
        publishedAt: '2026-12-16T00:00:00Z',
        asset: { name: 'PSP-Projector.exe', size: 600, sha256: HEX },
      },
      read: { tag: 'read-v2.1.0', publishedAt: '2026-12-16T01:00:00Z', asset: { name: 'PSP-Journal.exe', size: 900, sha256: HEX } },
    },
  })
  assert.equal(response.headers.get('Cache-Control'), 'no-store')
  assert.equal(calls.length, 1)
  assert.equal(calls[0].init.headers.Authorization, 'Bearer token-of-the-tests')
  assert.ok(calls[0].init.headers['User-Agent'])

  // A system an app has no program for: the release is named, without a file.
  const linux = await ask('/v1/pro/releases', { entitlement: await entitlement(), os: 'linux' })
  assert.equal(linux.body.releases.project.asset.name, 'PSP-Projector-linux-x86_64')
  assert.equal(linux.body.releases.read.asset, null)
})

test('newest release: published, not a draft or pre-release, by the tag prefix', () => {
  assert.equal(newest(RELEASES, 'project-').tag_name, 'project-v1.1.0')
  assert.equal(newest(RELEASES, 'connect-'), null)
  assert.equal(newest([release('read-latest', '2027-01-01T00:00:00Z', [], { prerelease: true })], 'read-'), null)
  assert.equal(newest([null, 'x', {}], 'read-'), null)
})

test('a download address is given for a named release, and comes from GitHub', async () => {
  const sealed = await entitlement()
  const { status, body, calls } = await ask('/v1/pro/download', { entitlement: sealed, os: 'windows', app: 'project', tag: 'project-v1.1.0' })
  assert.equal(status, 200)
  assert.deepEqual(body, {
    tag: 'project-v1.1.0',
    name: 'PSP-Projector.exe',
    size: 600,
    sha256: HEX,
    url: 'https://files.test/signed/11?sig=abc',
  })
  const last = calls.at(-1)
  assert.equal(last.url, `${GITHUB_API}/repos/someone/pro-releases/releases/assets/11`)
  assert.equal(last.init.headers.Accept, 'application/octet-stream')
  assert.equal(last.init.redirect, 'manual')

  // Without a tag: the newest. An older release can still be asked for by its tag.
  const newestOne = await ask('/v1/pro/download', { entitlement: sealed, os: 'linux', app: 'project' })
  assert.equal(newestOne.body.url, 'https://files.test/signed/12?sig=abc')
  const older = await ask('/v1/pro/download', { entitlement: sealed, os: 'windows', app: 'project', tag: 'project-v1.0.0' })
  assert.equal(older.body.url, 'https://files.test/signed/10?sig=abc')
})

test('what is not there is not found', async () => {
  const sealed = await entitlement()
  const tries = [
    { app: 'project', os: 'macos' }, // no program for that system
    { app: 'project', os: 'windows', tag: 'project-v9.9.9' }, // no such release
    { app: 'project', os: 'windows', tag: 'project-v1.2.0' }, // a draft
    { app: 'project', os: 'windows', tag: 'read-v2.1.0' }, // another app's release
    { app: 'control', os: 'windows' }, // an app without a Pro version in the list
    { app: 'nothing', os: 'windows' },
  ]
  for (const one of tries) {
    const { status, body } = await ask('/v1/pro/download', { entitlement: sealed, ...one })
    assert.equal(status, 404, JSON.stringify(one))
    assert.deepEqual(body, { error: 'no-release' })
  }
})

test('only an entitlement this service signed, and that has not run out, is answered', async () => {
  const good = await entitlement()
  const flipped = { ...good, signature: (good.signature[0] === 'A' ? 'B' : 'A') + good.signature.slice(1) }
  const padded = { payload: Buffer.from(Buffer.from(good.payload, 'base64url').toString() + ' ').toString('base64url'), signature: good.signature }
  const refused = [
    ['signed with another key', await entitlement({}, other.privateKey)],
    ['a changed signature', flipped],
    ['a changed payload', padded],
    ['run out', await entitlement({ expires: SECONDS })],
    ['made in the future', await entitlement({ issued: SECONDS + 2 * 24 * 60 * 60 })],
    ['another version', await entitlement({ v: 2 })],
    ['another tier', await entitlement({ tier: 'free' })],
    ['no dates', await entitlement({ expires: undefined })],
    ['not an object', 'entitlement'],
    ['nothing', undefined],
    ['wrong shapes', { payload: 5, signature: [] }],
  ]
  for (const [name, sealed] of refused) {
    for (const path of ['/v1/pro/releases', '/v1/pro/download']) {
      const { status, body, calls } = await ask(path, { entitlement: sealed, os: 'windows', app: 'project' })
      assert.equal(status, 403, `${name} at ${path}`)
      assert.deepEqual(body, { error: 'not-entitled' })
      assert.equal(calls.length, 0, `${name}: GitHub is not asked`)
    }
  }
  // An entitlement for another device is as good: whoever holds it holds Pro.
  const elsewhere = await ask('/v1/pro/releases', { entitlement: await entitlement({ device: 'f'.repeat(32) }), os: 'windows' })
  assert.equal(elsewhere.status, 200)
})

test('malformed requests are refused', async () => {
  const sealed = await entitlement()
  const bad = [
    ['/v1/pro/releases', '{'],
    ['/v1/pro/releases', '[]'],
    ['/v1/pro/releases', { entitlement: sealed }],
    ['/v1/pro/releases', { entitlement: sealed, os: 'amiga' }],
    ['/v1/pro/download', { entitlement: sealed, os: 'windows' }],
    ['/v1/pro/download', { entitlement: sealed, os: 'windows', app: 5 }],
    ['/v1/pro/download', { entitlement: sealed, os: 'windows', app: 'project', tag: 7 }],
    ['/v1/pro/releases', JSON.stringify({ entitlement: sealed, os: 'windows', filler: 'x'.repeat(5000) })],
  ]
  for (const [path, body] of bad) {
    const { status, body: said, calls } = await ask(path, body)
    assert.equal(status, 400, JSON.stringify(body).slice(0, 60))
    assert.deepEqual(said, { error: 'bad-request' })
    assert.equal(calls.length, 0)
  }
  const request = new Request('https://licence.test/v1/pro/releases')
  const response = await handle(request, env, { fetch: github().fetch, now: () => NOW })
  assert.equal(response.status, 405)
})

test('GitHub is asked at most once a minute, and its last list stands in when it cannot be asked', async () => {
  const sealed = await entitlement()
  const store = github()
  await ask('/v1/pro/releases', { entitlement: sealed, os: 'windows' }, { store })
  await ask('/v1/pro/releases', { entitlement: sealed, os: 'linux' }, { store, at: NOW + LIST_AGE - 1 })
  assert.equal(store.calls.length, 1)

  // After a minute it is asked again, with the list's ETag; "not changed" keeps the list.
  const again = await ask('/v1/pro/releases', { entitlement: sealed, os: 'windows' }, { store, at: NOW + LIST_AGE })
  assert.equal(store.calls.length, 2)
  assert.equal(store.calls[1].init.headers['If-None-Match'], '"one"')
  assert.equal(again.body.releases.project.tag, 'project-v1.1.0')

  // GitHub down: the list read before is used.
  const down = github(RELEASES, { fail: true })
  const kept = await ask('/v1/pro/releases', { entitlement: sealed, os: 'windows' }, { store: down, at: NOW + 3 * LIST_AGE })
  assert.equal(kept.status, 200)
  assert.equal(kept.body.releases.read.tag, 'read-v2.1.0')
})

test('when GitHub cannot be asked and nothing was read before, the answer is releases-unreachable', async (t) => {
  t.mock.method(console, 'error', () => {})
  const sealed = await entitlement()
  for (const store of [github(RELEASES, { fail: true }), { fetch: async () => new Response('nope', { status: 500 }), calls: [] }]) {
    forgetLists()
    const { status, body } = await ask('/v1/pro/releases', { entitlement: sealed, os: 'windows' }, { store })
    assert.equal(status, 502)
    assert.deepEqual(body, { error: 'releases-unreachable' })
  }
  // A list is there, but GitHub gives no address for the file.
  forgetLists()
  const noRedirect = {
    calls: [],
    fetch: async (url) =>
      url.includes('/assets/') ? new Response('file', { status: 200 }) : new Response(JSON.stringify(RELEASES), { status: 200 }),
  }
  const { status, body } = await ask('/v1/pro/download', { entitlement: sealed, os: 'windows', app: 'project' }, { store: noRedirect })
  assert.equal(status, 502)
  assert.deepEqual(body, { error: 'releases-unreachable' })
})

test('a service without its settings says so, and gives nothing away', async (t) => {
  const logged = t.mock.method(console, 'error', () => {})
  const sealed = await entitlement()
  for (const missing of ['PRO_RELEASES_REPO', 'PRO_RELEASES_TOKEN', 'SIGNING_KEY']) {
    const settings = { ...env, [missing]: undefined }
    const { status, body, calls } = await ask('/v1/pro/releases', { entitlement: sealed, os: 'windows' }, { settings })
    assert.equal(status, 500, missing)
    assert.deepEqual(body, { error: 'misconfigured' })
    assert.equal(calls.length, 0)
  }
  for (const call of logged.mock.calls) assert.doesNotMatch(String(call.arguments[0]), /token-of-the-tests/)
})

test('one device asks only so often, counted after its entitlement is known to be good', async () => {
  const counted = []
  const BY_DEVICE = { limit: async ({ key }) => (counted.push(key), { success: counted.length <= 2 }) }
  const settings = { ...env, BY_DEVICE }
  const sealed = await entitlement()
  const bad = await ask('/v1/pro/releases', { entitlement: await entitlement({}, other.privateKey), os: 'windows' }, { settings })
  assert.equal(bad.status, 403)
  assert.deepEqual(counted, [], 'a bad entitlement uses nothing of the limit')
  assert.equal((await ask('/v1/pro/releases', { entitlement: sealed, os: 'windows' }, { settings })).status, 200)
  assert.equal((await ask('/v1/pro/download', { entitlement: sealed, os: 'windows', app: 'project' }, { settings })).status, 200)
  const third = await ask('/v1/pro/releases', { entitlement: sealed, os: 'windows' }, { settings })
  assert.equal(third.status, 429)
  assert.deepEqual(third.body, { error: 'too-many-requests' })
  assert.equal(third.response.headers.get('Retry-After'), '60')
  assert.deepEqual(counted, [DEVICE, DEVICE, DEVICE])
})
