// Writes latest.json, the file installed hubs read to find and check an update:
//
//   node tools/latest-json.mjs --version 0.4.0 --notes notes.md \
//     --windows-signature RavenSuite-Setup.exe.sig --windows-url https://.../RavenSuite-update-windows.exe \
//     --linux-signature RavenSuite-linux-x86_64.AppImage.sig --linux-url https://.../RavenSuite-update-linux-x86_64.AppImage \
//     --macos-signature RavenSuite-macos.app.tar.gz.sig --macos-url https://.../RavenSuite-macos.app.tar.gz \
//     > latest.json
//
// Each signature is the .sig file `tauri build` writes next to the update when
// TAURI_SIGNING_PRIVATE_KEY is set. Hubs look for `<os>-<arch>-<bundle>` first, then `<os>-<arch>`:
// both are written for each system. The Mac app is universal, so it serves both kinds of Mac.
// The Windows and Linux updates are the installer and the AppImage under names of their own (so
// that updates are not counted among their downloads): a signature is over the contents.
// `--signature` and `--url` are the Windows ones, as before 0.4.0. A system left out is not
// offered the update.

import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'

const SYSTEMS = {
  windows: ['windows-x86_64-nsis', 'windows-x86_64'],
  linux: ['linux-x86_64-appimage', 'linux-x86_64'],
  macos: ['darwin-aarch64-app', 'darwin-aarch64', 'darwin-x86_64-app', 'darwin-x86_64'],
}

const options = { version: { type: 'string' }, notes: { type: 'string' }, signature: { type: 'string' }, url: { type: 'string' } }
for (const system of Object.keys(SYSTEMS)) {
  options[`${system}-signature`] = { type: 'string' }
  options[`${system}-url`] = { type: 'string' }
}
const { values } = parseArgs({ options })
values['windows-signature'] ??= values.signature
values['windows-url'] ??= values.url

const fail = (message) => {
  console.error(`latest-json: ${message}`)
  process.exit(2)
}
if (!values.version) fail('--version is required')
if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(values.version)) fail(`${values.version} is not a version such as 0.2.0`)

const platforms = {}
for (const [system, keys] of Object.entries(SYSTEMS)) {
  const signature = values[`${system}-signature`]
  const url = values[`${system}-url`]
  if (!signature && !url) continue
  if (!signature || !url) fail(`--${system}-signature and --${system}-url go together`)
  const platform = { signature: readFileSync(signature, 'utf8').trim(), url }
  for (const key of keys) platforms[key] = platform
}
if (!Object.keys(platforms).length) fail('give the signature and the address of at least one update')

const latest = {
  version: values.version,
  notes: values.notes ? readFileSync(values.notes, 'utf8').trim() : '',
  pub_date: new Date().toISOString().replace(/\.\d{3}Z$/, 'Z'),
  platforms,
}
process.stdout.write(JSON.stringify(latest, null, 2) + '\n')
