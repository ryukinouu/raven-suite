// Checks an update's signature (the .sig Tauri writes next to it) against the public key the hub
// trusts (plugins.updater.pubkey in src-tauri/tauri.conf.json), as installed hubs do before they
// install an update. CI runs it on the Windows installer after it has been code-signed, so a
// release never carries an update that installed hubs would refuse.
//
// node tools/verify-update.mjs FILE [FILE.sig]
//
// And a whole release, as installed hubs will meet it: every update latest.json names has to be
// a file of the release (looked for in DIR, by the name at the end of its address) and has to
// match the signature latest.json gives for it.
//
// node tools/verify-update.mjs --latest latest.json DIR
//
// The key and the signature are minisign's: "Ed" signs the file itself, "ED" its BLAKE2b-512.

import { createHash, createPublicKey, verify } from 'node:crypto'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

const args = process.argv.slice(2)
if (!args[0] || (args[0] === '--latest' && args.length !== 3)) {
  console.error('usage: node tools/verify-update.mjs FILE [FILE.sig]')
  console.error('       node tools/verify-update.mjs --latest latest.json DIR')
  process.exit(2)
}

// A minisign key or signature file, base64-encoded as Tauri stores it: its second line, decoded.
function payload(text) {
  const lines = Buffer.from(text.trim(), 'base64').toString('utf8').split('\n')
  return Buffer.from(lines[1].trim(), 'base64')
}

const config = JSON.parse(readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url), 'utf8'))
const key = payload(config.plugins.updater.pubkey) // "Ed", key id (8), public key (32)
const publicKey = createPublicKey({
  key: { kty: 'OKP', crv: 'Ed25519', x: key.subarray(10, 42).toString('base64url') },
  format: 'jwk',
})

// Why installed hubs would refuse the file with this signature (the text of a .sig file), or
// null when they would take it.
function refusal(file, signature) {
  const sig = payload(signature) // "Ed" or "ED", key id (8), signature (64)
  if (!sig.subarray(2, 10).equals(key.subarray(2, 10))) return "signed with another key than the hub's"
  const data = readFileSync(file)
  const message = sig.subarray(0, 2).toString('latin1') === 'ED' ? createHash('blake2b512').update(data).digest() : data
  if (!verify(null, message, publicKey, sig.subarray(10, 74))) {
    return 'the update signature does not match (it was made over another file)'
  }
  return null
}

if (args[0] === '--latest') {
  const [, latestFile, dir] = args
  const { platforms = {} } = JSON.parse(readFileSync(latestFile, 'utf8'))
  // Several systems can share one update (the two kinds of Mac, for example): each is checked once.
  const updates = new Map()
  for (const [system, { url, signature }] of Object.entries(platforms)) {
    const id = `${url}\n${signature}`
    if (!updates.has(id)) updates.set(id, { url, signature, systems: [] })
    updates.get(id).systems.push(system)
  }
  if (!updates.size) {
    console.error(`${latestFile}: names no update`)
    process.exit(1)
  }
  let refused = false
  for (const { url, signature, systems } of updates.values()) {
    const name = decodeURIComponent(new URL(url).pathname.split('/').pop())
    const file = join(dir, name)
    const why = existsSync(file) ? refusal(file, signature) : `is not in ${dir}`
    if (why) refused = true
    const line = `${name} (${systems.join(', ')}): ${why ?? "the update signature matches the hub's key"}`
    if (why) console.error(line)
    else console.log(line)
  }
  process.exit(refused ? 1 : 0)
}

const [file, sigFile = `${file}.sig`] = args
const why = refusal(file, readFileSync(sigFile, 'utf8'))
if (why) {
  console.error(`${why.startsWith('signed') ? sigFile : file}: ${why}`)
  process.exit(1)
}
console.log(`${file}: the update signature matches the hub's key`)
