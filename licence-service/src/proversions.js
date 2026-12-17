// The apps' Pro versions, handed to supporters.
//
// An app with Pro features has two builds: the one everyone can download, and a Pro build that
// holds the Pro features. The Pro builds are releases of a private repository. The hub of a
// supporter shows its entitlement here and is told which Pro versions there are
// (POST /v1/pro/releases) and where to download one (POST /v1/pro/download): an address at
// GitHub that works for a few minutes. No file passes through this service.
//
// Settings (wrangler.toml and `wrangler secret put`):
//   PRO_RELEASES_REPO    the private repository, as `owner/name` (not a secret)
//   PRO_RELEASES_TOKEN   a GitHub token that can read that repository's contents and nothing
//                        else (a secret)
//   BY_DEVICE            rate limit by the entitlement's device (a binding); without it, none

import catalog from '../../catalog/apps.json' with { type: 'json' }

export const GITHUB_API = 'https://api.github.com'

/** How long a list of releases is used before GitHub is asked again, in milliseconds. */
export const LIST_AGE = 60_000

const DAY = 24 * 60 * 60

/**
 * The apps that have a Pro version, from the catalog: the entries whose `release.pro_build` is
 * true. Their Pro releases carry the same tags and file names as the public ones.
 *
 * @param {{ apps: any[] }} from
 * @returns {{ id: string, prefix: string, assets: Record<string, string> }[]}
 */
export function proApps(from = catalog) {
  return from.apps
    .filter((app) => app.release?.pro_build === true && typeof app.release?.pick?.prefix === 'string')
    .map((app) => ({
      id: app.id,
      prefix: app.release.pick.prefix,
      assets: { ...(app.release.assets ?? {}), windows: app.release.asset },
    }))
}

export const PRO_APPS = proApps()

/** The release lists read from GitHub, by repository, kept for `LIST_AGE` in this copy of the Worker. */
const lists = new Map()

/** Forgets the lists that were read. For the tests. */
export function forgetLists() {
  lists.clear()
}

const decode = (text) => Uint8Array.from(atob(text.replaceAll('-', '+').replaceAll('_', '/')), (c) => c.charCodeAt(0))

/**
 * The payload of an entitlement that counts now, or null. An entitlement counts when this
 * service signed it (signing the same bytes again gives the same signature: Ed25519 signatures
 * are fixed by the key and the text), it is of the kind this service makes, and it has not run
 * out. The device it names is not looked at: whoever holds it holds Pro.
 *
 * @param {unknown} sealed  `{ payload, signature }`, base64url without padding
 * @param {(payload: string) => Promise<{ payload: string, signature: string }>} seal
 * @param {number} now  Unix seconds
 */
export async function entitled(sealed, seal, now) {
  if (sealed === null || typeof sealed !== 'object') return null
  const { payload, signature } = sealed
  if (typeof payload !== 'string' || !/^[A-Za-z0-9_-]{1,2048}$/.test(payload)) return null
  if (typeof signature !== 'string' || !/^[A-Za-z0-9_-]{86}$/.test(signature)) return null
  let text
  let claims
  try {
    text = new TextDecoder('utf-8', { fatal: true }).decode(decode(payload))
    claims = JSON.parse(text)
  } catch {
    return null
  }
  if (claims === null || typeof claims !== 'object') return null
  const again = await seal(text)
  if (again.payload !== payload || again.signature !== signature) return null
  if (claims.v !== 1 || claims.tier !== 'pro') return null
  if (typeof claims.expires !== 'number' || claims.expires <= now) return null
  if (typeof claims.issued !== 'number' || claims.issued > now + DAY) return null
  return claims
}

/** GitHub cannot be asked, or gives no answer that can be used. */
export class Unreachable extends Error {}

const githubHeaders = (token, accept) => ({
  Accept: accept,
  Authorization: `Bearer ${token}`,
  'User-Agent': 'raven-suite-licence-service',
  'X-GitHub-Api-Version': '2022-11-28',
})

/**
 * The private repository's releases, as GitHub's API lists them. Asked at most once in
 * `LIST_AGE`; when GitHub cannot be asked, the last list read is used.
 */
async function releaseList(repo, token, ask, nowMs) {
  const kept = lists.get(repo)
  if (kept && nowMs - kept.at < LIST_AGE) return kept.releases
  const useKept = (why) => {
    if (kept) return kept.releases
    throw new Unreachable(why)
  }
  let response
  try {
    const headers = githubHeaders(token, 'application/vnd.github+json')
    if (kept?.etag) headers['If-None-Match'] = kept.etag
    response = await ask(`${GITHUB_API}/repos/${repo}/releases?per_page=100`, {
      headers,
      signal: AbortSignal.timeout(10_000),
    })
  } catch {
    return useKept('GitHub could not be reached')
  }
  if (response.status === 304 && kept) {
    kept.at = nowMs
    return kept.releases
  }
  if (!response.ok) return useKept(`GitHub answered HTTP ${response.status}`)
  let releases
  try {
    releases = await response.json()
  } catch {
    return useKept('GitHub gave an answer that is not a list')
  }
  if (!Array.isArray(releases)) return useKept('GitHub gave an answer that is not a list')
  lists.set(repo, { at: nowMs, etag: response.headers.get('ETag'), releases })
  return releases
}

/** The newest published release (not a draft or pre-release) whose tag starts with `prefix`. */
export function newest(releases, prefix) {
  let found = null
  for (const release of releases) {
    if (release === null || typeof release !== 'object') continue
    if (release.draft || release.prerelease) continue
    if (typeof release.tag_name !== 'string' || !release.tag_name.startsWith(prefix)) continue
    // ISO 8601 times in UTC sort as text.
    if (!found || String(release.published_at ?? '') > String(found.published_at ?? '')) found = release
  }
  return found
}

/** `"sha256:<64 hex digits>"` → the hex digits, lowercase. */
function sha256Of(digest) {
  const hex = typeof digest === 'string' && digest.startsWith('sha256:') ? digest.slice(7) : ''
  return /^[0-9a-fA-F]{64}$/.test(hex) ? hex.toLowerCase() : null
}

/** A release's file of this name, as the hub is told about it; `id` is GitHub's, for the download. */
function fileOf(release, name) {
  if (typeof name !== 'string') return null
  const wanted = name.toLowerCase()
  const asset = (release.assets ?? []).find((a) => typeof a?.name === 'string' && a.name.toLowerCase() === wanted)
  if (!asset) return null
  return { id: asset.id, name: asset.name, size: asset.size, sha256: sha256Of(asset.digest) }
}

/**
 * The Pro version of every app that has one out, for one system.
 *
 * @returns {Promise<Record<string, { tag: string, publishedAt: string | null, asset: { name: string, size: number, sha256: string | null } | null }>>}
 */
export async function proReleases(os, settings, ask, nowMs, apps = PRO_APPS) {
  const releases = await releaseList(settings.repo, settings.token, ask, nowMs)
  const out = {}
  for (const app of apps) {
    const release = newest(releases, app.prefix)
    if (!release) continue
    const file = fileOf(release, app.assets[os])
    out[app.id] = {
      tag: release.tag_name,
      publishedAt: release.published_at ?? null,
      asset: file && { name: file.name, size: file.size, sha256: file.sha256 },
    }
  }
  return out
}

/**
 * Where one app's Pro version can be downloaded for the next few minutes, or null when there
 * is no such release (`tag`, when given, names the release that is meant) or no file for the
 * system.
 */
export async function proDownload(appId, os, tag, settings, ask, nowMs, apps = PRO_APPS) {
  const app = apps.find((a) => a.id === appId)
  if (!app) return null
  const releases = await releaseList(settings.repo, settings.token, ask, nowMs)
  const release =
    tag === undefined
      ? newest(releases, app.prefix)
      : (releases.find((r) => r?.tag_name === tag && tag.startsWith(app.prefix) && !r.draft) ?? null)
  if (!release) return null
  const file = fileOf(release, app.assets[os])
  if (!file) return null

  // GitHub answers a request for a release file with a redirect to where the file is: an
  // address that carries its own short-lived permission and needs no token.
  let response
  try {
    response = await ask(`${GITHUB_API}/repos/${settings.repo}/releases/assets/${file.id}`, {
      headers: githubHeaders(settings.token, 'application/octet-stream'),
      redirect: 'manual',
      signal: AbortSignal.timeout(10_000),
    })
  } catch {
    throw new Unreachable('GitHub could not be reached')
  }
  const url = response.headers.get('Location')
  if (response.status < 300 || response.status >= 400 || !url || !/^https?:\/\//.test(url)) {
    throw new Unreachable(`GitHub answered HTTP ${response.status} where a download address was expected`)
  }
  return { tag: release.tag_name, name: file.name, size: file.size, sha256: file.sha256, url }
}
