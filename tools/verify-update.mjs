// Checks an update's signature (the .sig Tauri writes next to it) against the public key the hub
// trusts (plugins.updater.pubkey in src-tauri/tauri.conf.json), as installed hubs do before they
// install an update. CI runs it on the Windows installer after it has been code-signed, so a
// release never carries an update that installed hubs would refuse.
//
// node tools/verify-update.mjs FILE [FILE.sig]
//
// The key and the signature are minisign's: "Ed" signs the file itself, "ED" its BLAKE2b-512.

import { createHash, createPublicKey, verify } from 'node:crypto'
import { readFileSync } from 'node:fs'

const [file, sigFile = `${file}.sig`] = process.argv.slice(2)
if (!file) {
  console.error('usage: node tools/verify-update.mjs FILE [FILE.sig]')
  process.exit(2)
}

// A minisign key or signature file, base64-encoded as Tauri stores it: its second line, decoded.
function payload(text) {
  const lines = Buffer.from(text.trim(), 'base64').toString('utf8').split('\n')
  return Buffer.from(lines[1].trim(), 'base64')
}

const config = JSON.parse(readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url), 'utf8'))
const key = payload(config.plugins.updater.pubkey) // "Ed", key id (8), public key (32)
const sig = payload(readFileSync(sigFile, 'utf8')) // "Ed" or "ED", key id (8), signature (64)

const algorithm = sig.subarray(0, 2).toString('latin1')
if (!sig.subarray(2, 10).equals(key.subarray(2, 10))) {
  console.error(`${sigFile}: signed with another key than the hub's`)
  process.exit(1)
}
const data = readFileSync(file)
const message = algorithm === 'ED' ? createHash('blake2b512').update(data).digest() : data
const publicKey = createPublicKey({
  key: { kty: 'OKP', crv: 'Ed25519', x: key.subarray(10, 42).toString('base64url') },
  format: 'jwk',
})
if (!verify(null, message, publicKey, sig.subarray(10, 74))) {
  console.error(`${file}: the update signature does not match (it was made over another file)`)
  process.exit(1)
}
console.log(`${file}: the update signature matches the hub's key`)
