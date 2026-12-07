// Writes latest.json, the file installed hubs read to find and check an update:
//
//   node tools/latest-json.mjs --version 0.2.0 --notes notes.md \
//     --signature RavenSuite-Setup.exe.sig --url https://.../RavenSuite-Setup.exe > latest.json
//
// The signature is the .sig file `tauri build` writes next to the installer when
// TAURI_SIGNING_PRIVATE_KEY is set.

import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'

const { values } = parseArgs({
  options: {
    version: { type: 'string' },
    notes: { type: 'string' },
    signature: { type: 'string' },
    url: { type: 'string' },
  },
})
for (const name of ['version', 'signature', 'url']) {
  if (!values[name]) {
    console.error(`latest-json: --${name} is required`)
    process.exit(2)
  }
}
if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(values.version)) {
  console.error(`latest-json: ${values.version} is not a version such as 0.2.0`)
  process.exit(2)
}

const platform = {
  signature: readFileSync(values.signature, 'utf8').trim(),
  url: values.url,
}
const latest = {
  version: values.version,
  notes: values.notes ? readFileSync(values.notes, 'utf8').trim() : '',
  pub_date: new Date().toISOString().replace(/\.\d{3}Z$/, 'Z'),
  platforms: {
    'windows-x86_64-nsis': platform,
    'windows-x86_64': platform,
  },
}
process.stdout.write(JSON.stringify(latest, null, 2) + '\n')
