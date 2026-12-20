// Raven Suite's licence service. Nothing is stored: every request is answered from what it
// carries, Gumroad's word and the signing key.
//
// The hub sends a licence key and this PC's device ID to POST /v1/activate. The key is checked
// with Gumroad, where Raven Suite Pro is bought, and the answer is an entitlement: a short JSON
// text that names the device and the Pro features, good for 30 days, signed with Ed25519. The
// hub keeps it in a file, and the apps check its signature with the public key they carry.
// Renewing is the same call again. docs/entitlement.md is the contract.
//
// A hub that holds an entitlement is also told which Pro versions of the apps there are and
// where to download one: POST /v1/pro/releases and POST /v1/pro/download (proversions.js).
//
// Settings (wrangler.toml and `wrangler secret put`):
//   PRODUCT_ID    the Gumroad product's ID (not a secret: the key check sends it)
//   SIGNING_KEY   the Ed25519 private key, as PKCS8 PEM text (a secret)
//   BY_ADDRESS    rate limit by the asking internet address (a binding); without it, none
//   BY_KEY        rate limit by licence key (a binding); without it, none
//   and proversions.js's: PRO_RELEASES_REPO, PRO_RELEASES_TOKEN, BY_DEVICE
//
// index.js is the Cloudflare Worker around this; the tests and tools/fake-licence.mjs run it
// in Node.

import catalog from '../../catalog/apps.json' with { type: 'json' }
import { PRO_APPS, Unreachable, entitled, proDownload, proReleases } from './proversions.js'

export const GUMROAD_VERIFY = 'https://api.gumroad.com/v2/licenses/verify'

/** How long an entitlement is good for, in seconds. The hub renews it long before that. */
export const LIFETIME = 30 * 24 * 60 * 60

/** How long a client is asked to wait after too many requests, in seconds: the limits' period. */
export const WAIT = 60

/**
 * Ids no longer in the catalog that an app still released checks for. `connect.friends`: friends
 * and invites, Pro in PSP-Connect 0.4.0 to 1.2.0 and free since 1.3.0.
 */
export const RETIRED = ['connect.friends']

/** Every Pro feature of the suite: the ids of the catalog's `pro` lists, then the retired ones. */
export const FEATURES = [...catalog.apps.flatMap((app) => (app.pro ?? []).map((feature) => feature.id)), ...RETIRED]

/**
 * Answers one request. The tests and the stand-in service (tools/fake-licence.mjs) pass their
 * own `fetch`, in place of Gumroad, and their own clock.
 *
 * @param {Request} request
 * @param {{ PRODUCT_ID?: string, SIGNING_KEY?: string, BY_ADDRESS?: Limit, BY_KEY?: Limit,
 *           PRO_RELEASES_REPO?: string, PRO_RELEASES_TOKEN?: string, BY_DEVICE?: Limit }} env
 * @param {{ fetch?: typeof fetch, now?: () => number, proApps?: typeof PRO_APPS }} [stand]
 * @returns {Promise<Response>}
 */
export async function handle(request, env, stand = {}) {
  const ask = stand.fetch ?? ((url, init) => fetch(url, init))
  const now = stand.now ?? Date.now

  const { pathname } = new URL(request.url)
  const pro = pathname === '/v1/pro/releases' || pathname === '/v1/pro/download'
  if (pathname !== '/v1/activate' && !pro) return refuse(404, 'not-found')
  if (request.method !== 'POST') return refuse(405, 'method-not-allowed', { Allow: 'POST' })
  if (pro) return proVersions(pathname, request, env, ask, now, stand.proApps ?? PRO_APPS)

  if (!(await allowed(env.BY_ADDRESS, request.headers.get('CF-Connecting-IP')))) return tooMany()
  const asked = await read(request)
  if (!asked) return refuse(400, 'bad-request')
  if (!(await allowed(env.BY_KEY, await digest(asked.key)))) return tooMany()
  if (!env.PRODUCT_ID || !env.SIGNING_KEY) return misconfigured('PRODUCT_ID or SIGNING_KEY is not set')

  let verdict
  try {
    verdict = await checkWithGumroad(asked.key, env.PRODUCT_ID, ask)
  } catch {
    return refuse(502, 'store-unreachable')
  }
  if (verdict !== 'good') return refuse(403, verdict)

  const issued = Math.floor(now() / 1000)
  const payload = JSON.stringify({
    v: 1,
    tier: 'pro',
    features: FEATURES,
    device: asked.device,
    issued,
    expires: issued + LIFETIME,
  })
  try {
    return answer(200, { entitlement: await seal(payload, env.SIGNING_KEY) })
  } catch (e) {
    return misconfigured(`SIGNING_KEY cannot sign: ${e instanceof Error ? e.message : e}`)
  }
}

/**
 * The Pro versions: which there are (`/v1/pro/releases`) and where one is downloaded
 * (`/v1/pro/download`). Both are answered only to an entitlement this service signed and that
 * has not run out; nothing is asked of GitHub before that is known.
 */
async function proVersions(pathname, request, env, ask, now, apps) {
  const asked = await readJson(request, 4096)
  if (!asked || !['windows', 'macos', 'linux'].includes(asked.os)) return refuse(400, 'bad-request')
  const download = pathname === '/v1/pro/download'
  if (download && typeof asked.app !== 'string') return refuse(400, 'bad-request')
  if (download && asked.tag !== undefined && typeof asked.tag !== 'string') return refuse(400, 'bad-request')
  if (!env.SIGNING_KEY) return misconfigured('SIGNING_KEY is not set')

  let claims
  try {
    claims = await entitled(asked.entitlement, (payload) => seal(payload, env.SIGNING_KEY), Math.floor(now() / 1000))
  } catch (e) {
    return misconfigured(`SIGNING_KEY cannot sign: ${e instanceof Error ? e.message : e}`)
  }
  if (!claims) return refuse(403, 'not-entitled')
  if (!(await allowed(env.BY_DEVICE, typeof claims.device === 'string' ? claims.device : null))) return tooMany()
  if (!env.PRO_RELEASES_REPO || !env.PRO_RELEASES_TOKEN) {
    return misconfigured('PRO_RELEASES_REPO or PRO_RELEASES_TOKEN is not set')
  }

  const settings = { repo: env.PRO_RELEASES_REPO, token: env.PRO_RELEASES_TOKEN }
  try {
    if (!download) return answer(200, { releases: await proReleases(asked.os, settings, ask, now(), apps) })
    const found = await proDownload(asked.app, asked.os, asked.tag, settings, ask, now(), apps)
    return found ? answer(200, found) : refuse(404, 'no-release')
  } catch (e) {
    if (!(e instanceof Unreachable)) throw e
    console.error(`Licence service: ${e.message}`)
    return refuse(502, 'releases-unreachable')
  }
}

function answer(status, body, headers = {}) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store', ...headers },
  })
}

const refuse = (status, error, headers) => answer(status, { error }, headers)

const tooMany = () => refuse(429, 'too-many-requests', { 'Retry-After': String(WAIT) })

/** @typedef {{ limit: (options: { key: string }) => Promise<{ success: boolean }> }} Limit */

/**
 * Whether a rate limit lets one more request through for this key. Yes without a limit or
 * without a key to count by, and yes when the limit cannot be asked: a fault in it must never
 * lock supporters out.
 *
 * @param {Limit | undefined} limit
 * @param {string | null} key
 */
async function allowed(limit, key) {
  if (!limit || !key) return true
  try {
    const { success } = await limit.limit({ key })
    return success !== false
  } catch {
    return true
  }
}

/** A licence key's SHA-256 in hex: what it is counted by, so that the key itself is not handed on. */
async function digest(text) {
  const hash = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text))
  return [...new Uint8Array(hash)].map((byte) => byte.toString(16).padStart(2, '0')).join('')
}

/** The service itself is set up wrongly. The reason goes to the Worker's log, never a key. */
function misconfigured(why) {
  console.error(`Licence service: ${why}`)
  return refuse(500, 'misconfigured')
}

/** The request's body as a JSON object of at most `limit` characters, or null. */
async function readJson(request, limit) {
  if (Number(request.headers.get('Content-Length') ?? 0) > limit) return null
  let body
  try {
    const text = await request.text()
    if (text.length > limit) return null
    body = JSON.parse(text)
  } catch {
    return null
  }
  return body !== null && typeof body === 'object' && !Array.isArray(body) ? body : null
}

/** The request's licence key and device ID, or null if it is not a request this service takes. */
async function read(request) {
  const body = await readJson(request, 2048)
  if (!body) return null
  const { key, device } = body
  // A licence key: visible ASCII without spaces. Gumroad's are four groups of eight hex digits.
  if (typeof key !== 'string' || !/^[\x21-\x7e]{1,128}$/.test(key)) return null
  if (typeof device !== 'string' || !/^[0-9a-f]{32}$/.test(device)) return null
  return { key, device }
}

/**
 * Asks Gumroad about a licence key: 'good', 'invalid-key' or 'refunded'. Throws when Gumroad
 * cannot be asked or gives no answer that can be relied on.
 */
async function checkWithGumroad(key, productId, ask) {
  const response = await ask(GUMROAD_VERIFY, {
    method: 'POST',
    headers: { 'Content-Type': 'application/x-www-form-urlencoded', Accept: 'application/json' },
    // Without increment_uses_count=false every renewal would count as a use of the key.
    body: new URLSearchParams({
      product_id: productId,
      license_key: key,
      increment_uses_count: 'false',
    }).toString(),
    signal: AbortSignal.timeout(10_000),
  })
  // Gumroad answers 404, with `success: false`, for a key it does not know for this product,
  // for a key the seller disabled, and for a purchase whose access was taken away. Any other
  // failure (a 404 that is not Gumroad's own, a 429, a 500) says nothing about the key.
  if (response.status !== 404 && !response.ok) throw new Error(`Gumroad answered HTTP ${response.status}`)
  const verdict = await response.json()
  if (verdict === null || typeof verdict !== 'object' || typeof verdict.success !== 'boolean') {
    throw new Error('Gumroad gave an answer that is not its own')
  }
  if (!verdict.success) return 'invalid-key'
  if (response.status === 404) throw new Error('Gumroad said both yes and no')

  const purchase = verdict.purchase ?? {}
  if (typeof purchase.product_id === 'string' && purchase.product_id !== productId) return 'invalid-key'
  // `refunded`: paid back in full. `chargebacked`: the buyer disputed the payment with their
  // bank and has not lost that dispute. `disputed` stays true after a dispute the seller won
  // (`dispute_won`), and such a purchase stands.
  const disputed = purchase.chargebacked === true || (purchase.disputed === true && purchase.dispute_won !== true)
  if (purchase.refunded === true || disputed) return 'refunded'
  return 'good'
}

const base64url = (bytes) =>
  btoa(String.fromCharCode(...bytes))
    .replaceAll('+', '-')
    .replaceAll('/', '_')
    .replace(/=+$/, '')

/** The signing key, read once for each key text this copy of the Worker sees. */
const signingKeys = new Map()

function signingKey(pem) {
  let key = signingKeys.get(pem)
  if (!key) {
    // PKCS8 PEM: base64 between two marker lines. However the secret was pasted (real line
    // breaks, "\n" written out, none at all), the base64 is what is left.
    const base64 = pem
      .replace(/-----[^-]+-----/g, '')
      .replaceAll('\\n', '')
      .replace(/[^A-Za-z0-9+/]/g, '')
    const der = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0))
    key = crypto.subtle.importKey('pkcs8', der, { name: 'Ed25519' }, false, ['sign'])
    signingKeys.set(pem, key)
    key.catch(() => signingKeys.delete(pem))
  }
  return key
}

/**
 * The entitlement as it is sent and stored: the payload's bytes and their Ed25519 signature,
 * both as base64url without padding. The signature is over exactly the bytes sent, so no reader
 * has to write the JSON out again to check it.
 */
export async function seal(payload, pem) {
  const bytes = new TextEncoder().encode(payload)
  const signature = await crypto.subtle.sign({ name: 'Ed25519' }, await signingKey(pem), bytes)
  return { payload: base64url(bytes), signature: base64url(new Uint8Array(signature)) }
}
