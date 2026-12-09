// Development only: answers like GitHub's release API for ryukinouu/raven-suite-releases, but
// serves local builds, so the hub's install, update and launch flow can be tried before
// anything is published.
//
//   node tools/fake-releases.mjs [--project path\to\PSP-Projector.exe] [--read path\to\PSP-Journal.exe]
//
// then start a debug build of the hub with RAVEN_SUITE_GITHUB_API=http://127.0.0.1:4710
// (and RAVEN_SUITE_HOME=some\scratch\folder to keep it away from a real installation).
// Defaults are the sibling repositories' dist folders. Release builds of the hub ignore
// RAVEN_SUITE_GITHUB_API.

import { createHash } from 'node:crypto'
import { readFileSync, statSync } from 'node:fs'
import { createServer } from 'node:http'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const PORT = Number(process.env.PORT ?? 4710)
const REPO = 'ryukinouu/raven-suite-releases'
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..')

const arg = (name) => {
  const i = process.argv.indexOf(`--${name}`)
  return i > 0 ? process.argv[i + 1] : undefined
}

// tag → { asset name, local file, pre-release? }
const builds = [
  {
    tag: process.env.PROJECT_TAG ?? 'project-v0.2.0',
    asset: 'PSP-Projector.exe',
    file: arg('project') ?? join(root, 'PSP-Projector', 'dist', 'PSP-Projector.exe'),
    prerelease: false,
  },
  {
    tag: process.env.READ_TAG ?? 'read-v1.1.0',
    asset: 'PSP-Journal.exe',
    file: arg('read') ?? join(root, 'PSP-Journal', 'dist', 'PSP-Journal.exe'),
    prerelease: false,
  },
]

const base = `http://127.0.0.1:${PORT}`
const releases = builds.map((b) => {
  const bytes = readFileSync(b.file)
  const published = statSync(b.file).mtime.toISOString().replace(/\.\d+Z$/, 'Z')
  console.log(`${b.tag}: ${b.file} (${bytes.length} bytes)`)
  return {
    bytes,
    json: {
      tag_name: b.tag,
      published_at: published,
      prerelease: b.prerelease,
      draft: false,
      html_url: `https://github.com/${REPO}/releases/tag/${b.tag}`,
      assets: [
        {
          name: b.asset,
          size: bytes.length,
          browser_download_url: `${base}/download/${b.tag}/${b.asset}`,
          digest: `sha256:${createHash('sha256').update(bytes).digest('hex')}`,
        },
      ],
    },
  }
})

const send = (res, status, body, type = 'application/json') => {
  const data = typeof body === 'string' || Buffer.isBuffer(body) ? body : JSON.stringify(body)
  res.writeHead(status, { 'Content-Type': type, 'Content-Length': Buffer.byteLength(data) })
  res.end(data)
}

createServer((req, res) => {
  const url = new URL(req.url, base)
  const path = url.pathname
  console.log(req.method, path)
  if (path === `/repos/${REPO}/releases`) return send(res, 200, releases.map((r) => r.json))
  const byTag = path.match(new RegExp(`^/repos/${REPO}/releases/tags/(.+)$`))
  if (byTag) {
    const r = releases.find((r) => r.json.tag_name === decodeURIComponent(byTag[1]))
    return r ? send(res, 200, r.json) : send(res, 404, { message: 'Not Found' })
  }
  const download = path.match(/^\/download\/([^/]+)\/([^/]+)$/)
  if (download) {
    const r = releases.find((r) => r.json.tag_name === download[1])
    if (r) return send(res, 200, r.bytes, 'application/octet-stream')
  }
  send(res, 404, { message: 'Not Found' })
}).listen(PORT, '127.0.0.1', () => console.log(`Fake GitHub releases on ${base}`))
