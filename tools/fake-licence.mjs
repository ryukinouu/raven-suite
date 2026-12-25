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
//   { "proRelease": { "tag": "project-v1.1.0", "files": { "PSP-Projector.exe": "text" } } }
//                               a Pro version comes out: a release of the Pro versions' repository,
//                               with these files (their contents as text)
//   { "proReleases": "none" }   no Pro version is out any more
//   { "githubDown": true }      the Pro versions' repository cannot be asked until { "githubDown": false }
//
// GitHub is acted out as well: the Pro versions' files are served here, at /pro-file/<number>.

import { createHash, createPrivateKey, createPublicKey, generateKeyPairSync } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { GUMROAD_VERIFY, handle } from '../licence-service/src/service.js'
import { GITHUB_API, forgetLists } from '../licence-service/src/proversions.js'

const arg = (name) => {
  const i = process.argv.indexOf(`--${name}`)
  return i > 0 ? process.argv[i + 1] : undefined
}
const quiet = process.argv.includes('--json')
const PORT = Number(arg('port') ?? process.env.PORT ?? 4720)
const PRODUCT_ID = 'stand-in-product=='

const keyFile = arg('key')
const privateKey = keyFile ? createPrivateKey(readFileSync(keyFile)) : generateKeyPairSync('ed25519').privateKey
const PRO_REPO = 'stand-in/pro-releases'
const env = {
  PRODUCT_ID,
  SIGNING_KEY: privateKey.export({ type: 'pkcs8', format: 'pem' }),
  PRO_RELEASES_REPO: PRO_REPO,
  PRO_RELEASES_TOKEN: 'stand-in-token',
}
// The raw 32 bytes of the public key, as the hub and the apps hold it.
const publicKey = Buffer.from(createPublicKey(privateKey).export({ format: 'jwk' }).x, 'base64url')

const act = { now: null, down: false, refunded: new Set(), githubDown: false, proReleases: [], proFiles: [] }
let address = ''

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

/** What GitHub would answer about the Pro versions' repository: its releases, and where a file is. */
async function github(url, init) {
  if (act.githubDown) throw new TypeError('fetch failed')
  if (init.headers?.Authorization !== `Bearer ${env.PRO_RELEASES_TOKEN}`) return new Response('{}', { status: 401 })
  if (url === `${GITHUB_API}/repos/${PRO_REPO}/releases?per_page=100`) {
    return new Response(JSON.stringify(act.proReleases), { status: 200 })
  }
  const file = url.match(/\/releases\/assets\/(\d+)$/)
  if (file && act.proFiles[Number(file[1])]) {
    return new Response(null, { status: 302, headers: { Location: `${address}/pro-file/${file[1]}` } })
  }
  return new Response('{}', { status: 404 })
}

/** A Pro version comes out, as GitHub would list it. */
function publish({ tag, files = {}, publishedAt }) {
  const assets = Object.entries(files).map(([name, text]) => {
    const bytes = Buffer.from(String(text), 'utf8')
    const id = act.proFiles.push(bytes) - 1
    return { id, name, size: bytes.length, digest: `sha256:${createHash('sha256').update(bytes).digest('hex')}` }
  })
  const at = publishedAt ?? new Date(stand.now()).toISOString()
  act.proReleases.push({ tag_name: String(tag), published_at: at, draft: false, prerelease: false, assets })
}

const stand = {
  fetch: (url, init) => (url === GUMROAD_VERIFY ? gumroad(url, init) : github(url, init)),
  now: () => (act.now === null ? Date.now() : act.now * 1000),
}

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
    if ('githubDown' in change) act.githubDown = !!change.githubDown
    if (change.proReleases === 'none') act.proReleases = []
    if (change.proRelease) publish(change.proRelease)
    // The service keeps a list it read for a minute: what changed here is seen at once.
    if ('proReleases' in change || 'proRelease' in change) forgetLists()
    return send(res, 200, {
      now: act.now,
      down: act.down,
      refunded: [...act.refunded],
      githubDown: act.githubDown,
      proReleases: act.proReleases.map((release) => release.tag_name),
    })
  }
  const proFile = req.method === 'GET' && req.url.match(/^\/pro-file\/(\d+)$/)
  if (proFile && act.proFiles[Number(proFile[1])]) {
    const bytes = act.proFiles[Number(proFile[1])]
    res.writeHead(200, { 'Content-Type': 'application/octet-stream', 'Content-Length': bytes.length })
    return res.end(bytes)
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
  address = url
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
