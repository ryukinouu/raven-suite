// Release posts: when a release is published, Raven posts a short note about it in the server's
// updates channel. GitHub tells Raven (a webhook for the event "release" on raven-suite-releases,
// where the apps are released, and on raven-suite, where the hub is), signed with
// GITHUB_WEBHOOK_SECRET; Raven asks GitHub nothing.
//
// A post is one embed in the app's colour: the release's name, linked to the release; the notes'
// opening lines; their list of changes, each kept to a sentence or two, at most POST.items of them;
// and, below, the app's name in the hub and when it was published. Sections such as Download,
// SHA-256 or Known issues are left to the release itself. Pre-releases (PSP-Journal's rolling read-latest) and drafts are not posted, and
// neither is a release Raven has posted before, when GitHub sends the same notice again.

import { DiscordError, discord, findSetup, forget, remembered } from './discord.js'
import { APPS } from './ticket.js'

/** The repositories whose releases are posted: the apps' (tags such as connect-v0.4.0) and the
 *  hub's own (tags such as v0.5.1). The apps' Pro versions are released in a private repository
 *  that tells Raven nothing, so a version is posted once. */
export const SOURCES = {
  'ryukinouu/raven-suite-releases': 'apps',
  'ryukinouu/raven-suite': 'hub',
}

/** Each app's accent colour in the hub (catalog/apps.json), and the hub's violet. */
export const COLOURS = {
  hub: 0x8b7cf6,
  project: 0x38bdf8,
  read: 0xf0716a,
  connect: 0xa78bfa,
  manage: 0xa3e635,
  calibrate: 0xfbbf24,
  control: 0xf472b6,
}

export const POST = {
  /** The notes' opening lines, in characters. */
  lead: 300,
  /** Each change, in characters. */
  item: 180,
  /** Changes shown; the rest are counted. */
  items: 5,
  /** A notice from GitHub, in bytes. */
  delivery: 1024 * 1024,
  /** Raven's recent messages looked through for an earlier post of the same release. */
  history: 50,
}

/** The headings whose lists are changes. */
const CHANGES = /^(what['’]?s (new|changed)|changes|changed|new|fixe[sd]|improvements|highlights)\b/i

/**
 * Whether a notice really comes from GitHub: its X-Hub-Signature-256 is the HMAC-SHA256 of the
 * body with the webhook's secret.
 *
 * @param {Uint8Array} body
 * @param {string | null} header
 * @param {string} secret
 */
export async function signed(body, header, secret) {
  const match = /^sha256=([0-9a-f]{64})$/i.exec(header ?? '')
  if (!match || !secret) return false
  const key = await crypto.subtle.importKey('raw', new TextEncoder().encode(secret), { name: 'HMAC', hash: 'SHA-256' }, false, ['verify'])
  const given = Uint8Array.from(match[1].match(/../g), (pair) => parseInt(pair, 16))
  return crypto.subtle.verify('HMAC', key, given, body)
}

/**
 * What GitHub's release notice is about, when it is a release to post; otherwise why not.
 *
 * @param {any} payload the notice's JSON
 * @returns {{ app: string | null, title: string, url: string | null, notes: string, published: string | null }
 *   | { skipped: string }}
 */
export function announcement(payload) {
  const release = payload?.release
  const repository = payload?.repository?.full_name
  if (!release || typeof release !== 'object') return { skipped: 'no release in the notice' }
  const tag = typeof release.tag_name === 'string' ? release.tag_name : ''
  if (payload.action !== 'published') return { skipped: `${tag || 'a release'} was ${payload.action ?? 'changed'}, not published` }
  const source = SOURCES[repository]
  if (!source) return { skipped: `${repository ?? 'the repository'} is not one whose releases are posted` }
  if (release.draft) return { skipped: `${tag} is a draft` }
  if (release.prerelease) return { skipped: `${tag} is a pre-release` }

  const match = source === 'hub' ? /^v(\d+\.\d+\.\d+\S*)$/.exec(tag) : /^([a-z]+)-v(\d+\.\d+\.\d+\S*)$/.exec(tag)
  if (!match) return { skipped: `${tag} is not a version tag` }
  const id = source === 'hub' ? 'hub' : match[1]
  const app = id in COLOURS ? id : null
  const version = source === 'hub' ? match[1] : match[2]
  const name = typeof release.name === 'string' ? release.name.replace(/\s+/g, ' ').trim() : ''
  const title = name || `${app ? APPS[app].product : tag} ${version}`
  const url = typeof release.html_url === 'string' && release.html_url.startsWith(`https://github.com/${repository}/releases/`) ? release.html_url : null
  const published = typeof release.published_at === 'string' && !Number.isNaN(Date.parse(release.published_at)) ? new Date(release.published_at).toISOString() : null
  return { app, title, url, notes: typeof release.body === 'string' ? release.body : '', published }
}

// ---- the notes, condensed ------------------------------------------------------------------------

/**
 * The notes' opening lines and their changes: the first paragraph, when it is short enough to be
 * a summary, and the items of the lists before the first heading or under a heading such as
 * "What's new".
 *
 * @param {string} notes the release's Markdown
 * @returns {{ lead: string, items: string[], more: number }}
 */
export function condense(notes) {
  const sections = [{ heading: null, lines: [] }]
  let fence = null
  for (const line of String(notes).replace(/\r\n?/g, '\n').replace(/<!--[\s\S]*?-->/g, '').split('\n')) {
    const marker = /^\s*(```|~~~)/.exec(line)
    if (marker) fence = fence ? (marker[1] === fence ? null : fence) : marker[1]
    const heading = !fence && !marker && /^#{1,6}\s+(.*?)\s*#*\s*$/.exec(line)
    if (heading) sections.push({ heading: heading[1], lines: [] })
    else sections.at(-1).lines.push(line)
  }

  const intro = blocks(sections[0].lines)
  const lead = intro[0]?.type === 'paragraph' ? summary(intro[0].text) : ''
  const items = sections
    .filter((s) => s.heading === null || CHANGES.test(s.heading))
    .flatMap((s) => blocks(s.lines))
    .filter((b) => b.type === 'list')
    .flatMap((b) => b.items)
    .map((item) => shorten(item, POST.item))
    .filter(Boolean)
  return { lead, items: items.slice(0, POST.items), more: Math.max(0, items.length - POST.items) }
}

/** The paragraphs, lists and other blocks (code, tables, quotes) of some Markdown lines. */
function blocks(lines) {
  const out = []
  const indent = (line) => /^\s*/.exec(line)[0].length
  const bullet = /^\s*(?:[-*+]|\d+[.)])\s+(.*)$/
  const starts = (line) => bullet.test(line) || /^\s*(```|~~~|\||>)/.test(line)
  let i = 0
  while (i < lines.length) {
    const line = lines[i]
    if (!line.trim()) {
      i++
    } else if (/^\s*(```|~~~)/.test(line)) {
      const fence = line.trim().slice(0, 3)
      for (i++; i < lines.length && !lines[i].trim().startsWith(fence); i++);
      i++
      out.push({ type: 'other' })
    } else if (/^\s*(\||>)/.test(line)) {
      while (i < lines.length && lines[i].trim()) i++
      out.push({ type: 'other' })
    } else if (bullet.test(line) && indent(line) < 2) {
      const items = []
      while (i < lines.length) {
        const here = lines[i]
        if (bullet.test(here) && indent(here) < 2) {
          items.push(bullet.exec(here)[1])
        } else if (!here.trim()) {
          // A blank line ends the list unless the next item follows it.
          let next = i + 1
          while (next < lines.length && !lines[next].trim()) next++
          if (next >= lines.length || !(bullet.test(lines[next]) && indent(lines[next]) < 2)) break
        } else if (bullet.test(here)) {
          // a nested list: its items are details of this one
        } else if (indent(here) >= 2 || !/^\s*(#|```|~~~|\|)/.test(here)) {
          items[items.length - 1] += ` ${here.trim()}`
        } else {
          break
        }
        i++
      }
      out.push({ type: 'list', items })
    } else {
      const text = []
      while (i < lines.length && lines[i].trim() && (text.length === 0 || !starts(lines[i]))) text.push(lines[i++].trim())
      out.push({ type: 'paragraph', text: text.join(' ') })
    }
  }
  return out
}

/** The opening paragraph as a summary: whole when short, else its first sentences; nothing when
 *  even its first sentence is long (then it is no summary, but instructions or a list of files). */
function summary(text) {
  const flat = text.replace(/\s+/g, ' ').trim()
  if (flat.length <= POST.lead) return flat
  const end = sentenceEnds(flat).filter((e) => e <= POST.lead).at(-1)
  return end ? flat.slice(0, end).trim() : ''
}

/**
 * One change, kept to `max` characters: whole when it fits; else its first sentences (more than a
 * bold title alone); else cut between words, outside links, code and bold, with "…".
 */
export function shorten(text, max) {
  const flat = text.replace(/\s+/g, ' ').trim()
  if (flat.length <= max) return flat
  const ends = sentenceEnds(flat).filter((e) => e <= max)
  // A bold title, perhaps with a word in brackets: "**Friends.**", "**Upscaled picture** (Pro)."
  const titleOnly = (s) => /^\*\*[^*]+\*\*(?:\s*\([^)]*\))?[.:!]?$/.test(s.trim())
  const end = ends.filter((e) => !titleOnly(flat.slice(0, e))).at(-1)
  if (end) return flat.slice(0, end).trim()

  const kept = ranges(flat)
  let cut = -1
  for (let i = Math.min(max - 1, flat.length - 1); i > 0; i--) {
    if (flat[i] === ' ' && !kept.some(([a, b]) => i > a && i < b)) {
      cut = i
      break
    }
  }
  if (cut <= 0) {
    const plain = flat.replace(/\*|`/g, '').replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    return `${plain.slice(0, max - 1).trimEnd()}…`
  }
  return `${flat.slice(0, cut).replace(/[\s,;:(–—-]+$/, '')}…`
}

/** Where sentences end: after . ! or ? (and a closing ** ) " or '), before a space and something
 *  that is not a small letter, and not inside a link, code, bold or italics (a bold title such
 *  as "**Friends.**" ends with its closing **). */
function sentenceEnds(text) {
  const spans = ranges(text)
  const ends = []
  for (const m of text.matchAll(/[.!?](?:\*\*|[*_"'”’)])*(?=\s+[^\s\p{Ll}])/gu)) {
    const end = m.index + m[0].length
    if (!spans.some(([a, b]) => m.index > a && m.index < b && end < b)) ends.push(end)
  }
  return ends
}

/** The spans a cut must not fall into: links, code, bold and italics, as [start, end) offsets. */
function ranges(text) {
  return [...text.matchAll(/\[[^\]]*\]\([^)]*\)|`[^`]*`|\*\*[^*]+\*\*|\*[^*\s][^*]*\*|\b_[^_\s][^_]*_\b/g)].map((m) => [m.index, m.index + m[0].length])
}

// ---- the post -----------------------------------------------------------------------------------

/**
 * The embed for a release.
 *
 * @param {Exclude<ReturnType<typeof announcement>, { skipped: string }>} release
 */
export function embed(release) {
  const { lead, items, more } = condense(release.notes)
  const parts = []
  if (lead) parts.push(lead)
  if (items.length) {
    const list = items.map((item) => `- ${item}`)
    if (more) list.push(`*Plus ${more} more in the release notes.*`)
    parts.push(list.join('\n'))
  }
  const out = {
    title: release.title.length > 256 ? `${release.title.slice(0, 255)}…` : release.title,
    color: COLOURS[release.app ?? 'hub'],
  }
  // The app's name in the hub ("Connect"); the hub's own title says it already.
  if (release.app && release.app !== 'hub') out.footer = { text: APPS[release.app].label }
  if (release.url) out.url = release.url
  if (parts.length) out.description = parts.join('\n\n')
  if (release.published) out.timestamp = release.published
  return out
}

/**
 * Posts a release in the updates channel, unless Raven posted it there already; in an
 * announcement channel it is also published to the servers that follow it. Throws NotSetUp or
 * DiscordError when it cannot.
 *
 * @param {object} env
 * @param {Exclude<ReturnType<typeof announcement>, { skipped: string }>} release
 * @param {{ fetch?: typeof fetch, now?: () => number, sleep?: (ms: number) => Promise<void>, cache?: Map<string, any> }} [stand]
 * @returns {Promise<{ posted: string, channel: string } | { skipped: string }>}
 */
export async function announce(env, release, stand = {}) {
  const now = stand.now ?? Date.now
  const cache = stand.cache ?? remembered
  const api = discord(env.DISCORD_TOKEN, { fetch: stand.fetch, sleep: stand.sleep, patient: true })
  for (let attempt = 0; ; attempt++) {
    try {
      const { updates } = await findSetup(api, env, { need: 'updates', cache, now, fresh: attempt > 0 })
      if (release.url && (await postedBefore(api, updates, release.url))) return { skipped: `${release.title} is posted already` }
      const message = await api.post(`/channels/${updates.id}/messages`, { embeds: [embed(release)], allowed_mentions: { parse: [] } })
      if (updates.announcement) {
        try {
          await api.post(`/channels/${updates.id}/messages/${message.id}/crosspost`)
        } catch (e) {
          console.warn(`Raven: ${release.title} is posted, but not published to following servers: ${e instanceof Error ? e.message : e}`)
        }
      }
      return { posted: release.title, channel: updates.name }
    } catch (e) {
      // A remembered channel that is gone (deleted, or made again): look again, once.
      if (attempt === 0 && e instanceof DiscordError && e.status === 404) {
        forget(cache)
        continue
      }
      throw e
    }
  }
}

/** Whether Raven's recent messages in the channel include a post of this release. When Raven
 *  may not read the channel's history, it cannot tell, and says so in the log. */
async function postedBefore(api, updates, url) {
  try {
    const [me, messages] = await Promise.all([api.get('/users/@me'), api.get(`/channels/${updates.id}/messages?limit=${POST.history}`)])
    return messages.some((m) => m.author?.id === me.id && (m.embeds ?? []).some((e) => e.url === url))
  } catch (e) {
    if (!(e instanceof DiscordError) || e.status !== 403) throw e
    console.warn(`Raven: cannot read #${updates.name}'s history (Read Message History), so a release GitHub announces twice is posted twice`)
    return false
  }
}
