// Development only: Raven Suite's licence service on this PC. It runs the service's own code
// (licence-service/src/service.js, what the Cloudflare Worker runs) with Gumroad acted out, so
// activating, renewing and losing Pro can be tried without a purchase or a deployment.
//
//   node tools/fake-licence.mjs [--port 4720] [--key path\to\signing-key.pem] [--json]
//
// then start a debug build of the hub with RAVEN_SUITE_LICENCE_URL=http://127.0.0.1:4720
// (and RAVEN_SUITE_HOME=some\scratch\folder to keep it away from a real installation). Release
// builds of the hub ignore RAVEN_SUITE_LICENCE_URL.
//
// The licence key decides what "Gumroad" says:
//   TEST-…             a good purchase
//   TEST-REFUNDED…     refunded
//   TEST-CHARGEBACK…   charged back
//   TEST-DOWN…         Gumroad cannot be reached
//   anything else      a key Gumroad does not know
//
// It signs with a key pair it makes at every start. The hub accepts only entitlements signed
// with the service's real key, so a hub pointed here gets as far as "the answer was not signed
// with Raven Suite's key": enough to try the page and its errors. To see Pro switch on, give
// this the real signing key with --key (it stays on this PC and is only read). The hub's tests
// (cargo test) start this with --json and trust its key pair through a constructor that exists
// only in test builds.
//
// POST /control changes the act while it runs, with JSON of any of:
//   { "now": 1796817600 }       the service's clock, in Unix seconds (null: the real time)
//   { "refund": "TEST-ABC" }    that key's purchase is refunded from now on
//   { "down": true }            the service itself fails (HTTP 503) until { "down": false }

import { createPrivateKey, createPublicKey, generateKeyPairSync } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { handle } from '../licence-service/src/service.js'

const arg = (name) => {
  const i = process.argv.indexOf(`--${name}`)
  return i > 0 ? process.argv[i + 1] : undefined
}
const quiet = process.argv.includes('--json')
const PORT = Number(arg('port') ?? process.env.PORT ?? 4720)
const PRODUCT_ID = 'stand-in-product=='

const keyFile = arg('key')
const privateKey = keyFile ? createPrivateKey(readFileSync(keyFile)) : generateKeyPairSync('ed25519').privateKey
const env = { PRODUCT_ID, SIGNING_KEY: privateKey.export({ type: 'pkcs8', format: 'pem' }) }
// The raw 32 bytes of the public key, as the hub and the apps hold it.
const publicKey = Buffer.from(createPublicKey(privateKey).export({ format: 'jwk' }).x, 'base64url')

const act = { now: null, down: false, refunded: new Set() }

/** What Gumroad's key check would answer, by the key's text. */
async function gumroad(_url, init) {
  const key = new URLSearchParams(init.body).get('license_key') ?? ''
  const reply = (status, body) => new Response(JSON.stringify(body), { status })
  if (key.startsWith('TEST-DOWN')) throw new TypeError('fetch failed')
  if (!key.startsWith('TEST-')) {
    return reply(404, { success: false, message: 'That license does not exist for the provided product.' })
  }
  const chargedBack = key.startsWith('TEST-CHARGEBACK')
  return reply(200, {
    success: true,
    uses: 1,
    purchase: {
      product_id: PRODUCT_ID,
      product_name: 'Raven Suite Pro',
      refunded: key.startsWith('TEST-REFUNDED') || act.refunded.has(key),
      disputed: chargedBack,
      dispute_won: false,
      chargebacked: chargedBack,
    },
  })
}

const stand = { fetch: gumroad, now: () => (act.now === null ? Date.now() : act.now * 1000) }

function read(req) {
  return new Promise((resolve, reject) => {
    const chunks = []
    req.on('data', (chunk) => chunks.push(chunk))
    req.on('end', () => resolve(Buffer.concat(chunks)))
    req.on('error', reject)
  })
}

const send = (res, status, body, headers = {}) => {
  const data = typeof body === 'string' ? body : JSON.stringify(body)
  res.writeHead(status, { 'Content-Type': 'application/json', 'Content-Length': Buffer.byteLength(data), ...headers })
  res.end(data)
}

const server = createServer(async (req, res) => {
  const body = await read(req)
  if (req.method === 'POST' && req.url === '/control') {
    const change = JSON.parse(body.toString('utf8') || '{}')
    if ('now' in change) act.now = change.now
    if ('down' in change) act.down = !!change.down
    if (typeof change.refund === 'string') act.refunded.add(change.refund)
    return send(res, 200, { now: act.now, down: act.down, refunded: [...act.refunded] })
  }
  if (act.down) {
    if (!quiet) console.log(req.method, req.url, '-> 503 (down)')
    return send(res, 503, '<html>Service unavailable</html>', { 'Content-Type': 'text/html' })
  }
  const request = new Request(`http://127.0.0.1${req.url}`, {
    method: req.method,
    headers: req.headers,
    body: req.method === 'GET' || req.method === 'HEAD' ? undefined : body,
  })
  const response = await handle(request, env, stand)
  const text = await response.text()
  if (!quiet) console.log(req.method, req.url, '->', response.status, response.ok ? '' : text)
  send(res, response.status, text, Object.fromEntries(response.headers))
})

server.listen(PORT, '127.0.0.1', () => {
  const url = `http://127.0.0.1:${server.address().port}`
  if (quiet) {
    // One line for a program that started this: where it listens and whose signatures to trust.
    console.log(JSON.stringify({ url, publicKey: publicKey.toString('base64url') }))
  } else {
    console.log(`Stand-in licence service on ${url}`)
    console.log(
      keyFile
        ? `Signing with ${keyFile}`
        : `Signing with a key pair of its own (public key ${publicKey.toString('hex')}): only the hub's tests accept it`,
    )
  }
})
