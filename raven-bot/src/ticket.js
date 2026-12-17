// A support ticket from the hub: reading and checking it, its number, and the forum post it
// becomes (a title, an embed, RS-XXXXXX.md with everything, and each log as a .txt).
//
// Nothing here talks to Discord; service.js sends what this builds.

/** The apps a ticket can be about: the hub's ids, with what Discord shows. `names` are the forum
 *  tag names that fit (case does not matter). */
export const APPS = {
  hub: { label: 'Raven Suite', product: 'Raven Suite', names: ['hub', 'raven suite'] },
  project: { label: 'Project', product: 'PSP-Projector', names: ['project', 'psp-projector'] },
  read: { label: 'Read', product: 'PSP-Journal', names: ['read', 'psp-journal'] },
  connect: { label: 'Connect', product: 'PSP-Connect', names: ['connect', 'psp-connect'] },
  manage: { label: 'Manage', product: 'PSP-Manager', names: ['manage', 'psp-manager'] },
  calibrate: { label: 'Calibrate', product: 'PSP-Calibrate', names: ['calibrate', 'recalibrate', 'psp-calibrate', 'psp-recalibrate'] },
  control: { label: 'Control', product: 'PSP-Controller', names: ['control', 'psp-controller'] },
  other: { label: 'Other', product: null, names: ['other'] },
}

/** What a ticket is: its label, the embed's colour, and the forum tag names that fit. */
export const KINDS = {
  problem: { label: 'Problem', colour: 0xf4777a, names: ['problem', 'bug'] },
  question: { label: 'Question', colour: 0x6a8ff2, names: ['question'] },
  supporter: { label: 'Raven Suite Pro', colour: 0x8b7cf6, names: ['supporter', 'pro', 'raven suite pro'] },
  idea: { label: 'Idea', colour: 0x2fc1cf, names: ['idea', 'suggestion'] },
}

const MB = 1024 * 1024

export const LIMITS = {
  /** The whole request, in bytes. */
  request: 6 * MB,
  /** All files of the post together, in bytes. Discord takes up to 10 MB from a bot. */
  attachments: 8 * MB,
  /** In characters. */
  summary: 120,
  details: 4000,
  contact: 200,
  version: 64,
  os: 200,
  appName: 64,
  logName: 100,
  /** Entries. A message carries at most 10 files: the .md and up to 9 logs. */
  apps: 20,
  logs: 9,
}

/** The logs' share of LIMITS.attachments: each log is in the .md and in its own .txt, and the
 *  rest of the .md (at most a few tens of KB) needs room too. */
export const LOG_BUDGET = Math.floor((LIMITS.attachments - 256 * 1024) / 2)

// ---- reading and checking ----------------------------------------------------------------------

const CONTROL = /[\u0000-\u001f\u007f\u2028\u2029]/
const CONTROL_BUT_LINES = /[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/
const characters = (text) => {
  let n = 0
  for (const _ of text) n++
  return n
}
const isObject = (value) => value !== null && typeof value === 'object' && !Array.isArray(value)

/** One line of text, trimmed: undefined when it is not one, or is too short or too long. */
function line(value, min, max) {
  if (typeof value !== 'string') return undefined
  const text = value.trim()
  if (CONTROL.test(text)) return undefined
  const n = characters(text)
  return n >= min && n <= max ? text : undefined
}

/** Text of several lines, trimmed. */
function lines(value, max) {
  if (typeof value !== 'string') return undefined
  const text = value.replaceAll('\r\n', '\n').trim()
  if (CONTROL_BUT_LINES.test(text)) return undefined
  return characters(text) <= max ? text : undefined
}

/** A Gumroad licence key (four groups of eight hex digits). The hub never sends one; should one be
 *  typed into a ticket anyway, it does not reach Discord. */
const LICENCE_KEY = /\b[0-9a-f]{8}-[0-9a-f]{8}-[0-9a-f]{8}-[0-9a-f]{8}\b/gi
const unkeyed = (text) => text.replace(LICENCE_KEY, '<licence key>')

/**
 * Checks a ticket as the hub sends it. Keys it does not know are ignored, so that a newer hub can
 * send more than this Worker reads.
 *
 * @returns {{ ticket: Ticket } | { field: string }}
 */
export function check(body) {
  const bad = (field) => ({ field })
  if (!isObject(body)) return bad('body')
  if (typeof body.app !== 'string' || !Object.hasOwn(APPS, body.app)) return bad('app')
  if (typeof body.kind !== 'string' || !Object.hasOwn(KINDS, body.kind)) return bad('kind')
  const summary = line(body.summary, 1, LIMITS.summary)
  if (summary === undefined) return bad('summary')
  const details = body.details == null ? '' : lines(body.details, LIMITS.details)
  if (details === undefined) return bad('details')
  const contact = body.contact == null ? '' : line(body.contact, 0, LIMITS.contact)
  if (contact === undefined) return bad('contact')

  const system = body.system
  if (!isObject(system)) return bad('system')
  const hub = line(system.hub, 1, LIMITS.version)
  if (hub === undefined) return bad('system.hub')
  const os = line(system.os, 1, LIMITS.os)
  if (os === undefined) return bad('system.os')
  const apps = []
  if (system.apps != null) {
    if (!Array.isArray(system.apps) || system.apps.length > LIMITS.apps) return bad('system.apps')
    for (const [i, app] of system.apps.entries()) {
      const name = isObject(app) ? line(app.name, 1, LIMITS.appName) : undefined
      const version = isObject(app) ? (app.version == null ? '' : line(app.version, 0, LIMITS.version)) : undefined
      if (name === undefined || version === undefined) return bad(`system.apps[${i}]`)
      apps.push({ name, version })
    }
  }

  const logs = []
  if (body.logs != null) {
    if (!Array.isArray(body.logs) || body.logs.length > LIMITS.logs) return bad('logs')
    for (const [i, log] of body.logs.entries()) {
      const name = isObject(log) ? line(log.name, 1, LIMITS.logName) : undefined
      if (name === undefined) return bad(`logs[${i}].name`)
      if (typeof log.text !== 'string') return bad(`logs[${i}].text`)
      logs.push({ name, text: log.text })
    }
  }

  return {
    ticket: {
      app: body.app,
      kind: body.kind,
      summary: unkeyed(summary),
      details: unkeyed(details),
      contact: unkeyed(contact),
      system: { hub, os: unkeyed(os), apps },
      logs,
    },
  }
}

/**
 * @typedef {{ app: keyof typeof APPS, kind: keyof typeof KINDS, summary: string, details: string,
 *   contact: string, system: { hub: string, os: string, apps: { name: string, version: string }[] },
 *   logs: { name: string, text: string }[] }} Ticket
 */

/**
 * Reads a request's JSON body, stopping as soon as it is larger than LIMITS.request.
 *
 * @param {Request} request
 * @returns {Promise<{ ticket: Ticket } | { status: number, error: string, field?: string }>}
 */
export async function readTicket(request) {
  const tooLarge = { status: 413, error: 'too-large' }
  if (Number(request.headers.get('Content-Length') ?? 0) > LIMITS.request) return tooLarge
  if (!request.body) return { status: 400, error: 'bad-request', field: 'body' }
  const chunks = []
  let size = 0
  const reader = request.body.getReader()
  for (;;) {
    const { done, value } = await reader.read()
    if (done) break
    size += value.byteLength
    if (size > LIMITS.request) {
      await reader.cancel().catch(() => {})
      return tooLarge
    }
    chunks.push(value)
  }
  let body
  try {
    const bytes = new Uint8Array(size)
    let at = 0
    for (const chunk of chunks) {
      bytes.set(chunk, at)
      at += chunk.byteLength
    }
    body = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes))
  } catch {
    return { status: 400, error: 'bad-request', field: 'body' }
  }
  const checked = check(body)
  return 'ticket' in checked ? checked : { status: 400, error: 'bad-request', field: checked.field }
}

// ---- the ticket's number --------------------------------------------------------------------------

/** Crockford's base32: no I, L, O or U, so a number read aloud or typed again is not mistaken. */
export const CROCKFORD = '0123456789ABCDEFGHJKMNPQRSTVWXYZ'

/** A new ticket number: RS- and six random characters, about a billion possibilities. */
export function ticketId(fill = (bytes) => crypto.getRandomValues(bytes)) {
  const bytes = new Uint8Array(6)
  fill(bytes)
  return `RS-${[...bytes].map((b) => CROCKFORD[b & 31]).join('')}`
}

// ---- logs ------------------------------------------------------------------------------------------

const encoder = new TextEncoder()

/** Sizes as people read them. */
export function size(bytes) {
  if (bytes < 1024) return `${bytes} bytes`
  if (bytes < MB) return `${(bytes / 1024).toFixed(bytes < 10 * 1024 ? 1 : 0)} KB`
  return `${(bytes / MB).toFixed(1)} MB`
}

/**
 * Each log as UTF-8 bytes, cut so that together they fit `budget`: small logs stay whole, and the
 * longest ones share what is left equally. A log that is cut keeps its end (where the trouble
 * usually is), from the start of a line, and says what was left out.
 *
 * @param {{ name: string, text: string }[]} logs
 * @returns {{ name: string, bytes: Uint8Array, size: number, cut: number }[]}
 */
export function fitLogs(logs, budget = LOG_BUDGET) {
  const encoded = logs.map((log) => ({ name: log.name, bytes: encoder.encode(log.text) }))
  const keep = new Array(encoded.length)
  let left = budget
  const order = encoded.map((_, i) => i).sort((a, b) => encoded[a].bytes.length - encoded[b].bytes.length)
  order.forEach((i, n) => {
    const share = Math.floor(left / (order.length - n))
    keep[i] = Math.min(encoded[i].bytes.length, share)
    left -= keep[i]
  })
  return encoded.map(({ name, bytes }, i) => {
    if (keep[i] >= bytes.length) return { name, bytes, size: bytes.length, cut: 0 }
    let from = bytes.length - keep[i]
    // Not in the middle of a character, and from the start of a line if one begins soon.
    while (from < bytes.length && (bytes[from] & 0xc0) === 0x80) from++
    const newline = bytes.indexOf(0x0a, from)
    if (newline !== -1 && newline - from < 4096) from = newline + 1
    const note = encoder.encode(`[Raven: this log was too long to send whole. The first ${size(from)} were left out; this is its last ${size(bytes.length - from)}.]\n`)
    const kept = new Uint8Array(note.length + bytes.length - from)
    kept.set(note)
    kept.set(bytes.subarray(from), note.length)
    return { name, bytes: kept, size: bytes.length, cut: from }
  })
}

/** A file name Discord and every system accept: the log's name with .txt, without anything odd. */
export function fileName(name, taken) {
  const base =
    name
      .replace(/\.(log|txt)$/i, '')
      .replace(/[^A-Za-z0-9._-]+/g, '_')
      .replace(/^[._]+|[._]+$/g, '')
      .slice(0, 80) || 'log'
  let candidate = `${base}.txt`
  for (let n = 2; taken.has(candidate.toLowerCase()); n++) candidate = `${base}-${n}.txt`
  taken.add(candidate.toLowerCase())
  return candidate
}

// ---- what Discord shows ---------------------------------------------------------------------------

/** Text from the hub, made harmless for Discord: no control characters, and no mention of
 *  @everyone, @here, a role, a person or a channel works (allowed_mentions does the same for
 *  pings; this keeps them from even looking like mentions). */
export function tame(text) {
  return text
    .replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/g, '')
    .replace(/@(everyone|here)/gi, '@\u200b$1')
    .replace(/<(@[!&]?|#|\/)/g, '<\u200b$1')
}

/** Text shown as it was typed: Discord's markdown characters are escaped. */
export function plain(text) {
  return tame(text)
    .replace(/[\\*_~`|[\]<>]/g, '\\$&')
    .replace(/^(\s*)([#>-])/gm, '$1\\$2')
    .replace(/^(\s*\d+)\.(?=\s)/gm, '$1\\.')
}

/** At most `max` characters, with … when cut. */
export function clip(text, max) {
  if (text.length <= max) return text
  let end = max - 1
  // Not between the two halves of a character outside the BMP.
  if (/[\ud800-\udbff]/.test(text[end - 1])) end--
  return `${text.slice(0, end)}…`
}

const one = (text) => text.replace(/\s+/g, ' ').trim()

/** The forum post's title (Discord allows 100 characters). */
export function title(id, ticket) {
  return clip(one(tame(`${id} · ${APPS[ticket.app].label} · ${ticket.summary}`)), 100)
}

/** The app the ticket is about, with the version installed when the hub said. */
export function appLine(ticket) {
  const app = APPS[ticket.app]
  if (ticket.app === 'hub') return `${app.label} ${ticket.system.hub}`
  if (!app.product) return app.label
  const installed = ticket.system.apps.find((a) => a.name.toLowerCase() === app.product.toLowerCase())
  if (!installed) return `${app.label} (${app.product}, not installed)`
  return `${app.label} (${app.product}${installed.version ? ` ${installed.version}` : ''})`
}

/** Discord's limits for one embed. */
export const EMBED = { title: 256, description: 4096, fieldName: 256, fieldValue: 1024, footer: 2048, total: 6000 }

/**
 * The message that opens the post: a line of text and an embed with the ticket.
 *
 * @param {string} id
 * @param {Ticket} ticket
 * @param {{ name: string, size: number, cut: number }[]} logs the logs as sent
 * @param {number} now
 */
export function message(id, ticket, logs, now) {
  const kind = KINDS[ticket.kind]
  const list = (items) => clip(items.join('\n'), EMBED.fieldValue)
  const fields = [
    { name: 'Kind', value: kind.label, inline: true },
    { name: 'About', value: plain(appLine(ticket)), inline: true },
    { name: 'Raven Suite', value: plain(ticket.system.hub), inline: true },
    { name: 'System', value: plain(ticket.system.os), inline: false },
    {
      name: 'Apps installed',
      value: list(ticket.system.apps.map((a) => plain(`${a.name}${a.version ? ` ${a.version}` : ''}`))) || 'None',
      inline: false,
    },
    { name: 'Contact', value: ticket.contact ? plain(ticket.contact) : 'None given', inline: false },
    {
      name: 'Logs',
      value: list(logs.map((l) => plain(`${l.name} (${size(l.size)}${l.cut ? ', cut to its end' : ''})`))) || 'None',
      inline: false,
    },
  ].map((f) => ({ ...f, value: clip(f.value, EMBED.fieldValue) }))
  const embedTitle = clip(plain(one(ticket.summary)), EMBED.title)
  const footer = `${id} · sent from Raven Suite ${one(ticket.system.hub)}`
  const used = embedTitle.length + footer.length + fields.reduce((sum, f) => sum + f.name.length + f.value.length, 0)
  const room = Math.max(0, Math.min(EMBED.description, EMBED.total - used))
  const details = ticket.details ? plain(ticket.details) : '*No details given.*'
  const rest = `\n*(The rest is in ${id}.md.)*`
  const description =
    details.length <= room ? details : clip(details, Math.max(1, room - rest.length)) + rest
  return {
    content: `New ticket **${id}**: ${kind.label.toLowerCase()} about ${APPS[ticket.app].label}. Everything is in ${id}.md.`,
    embeds: [
      {
        title: embedTitle,
        description,
        color: kind.colour,
        fields,
        footer: { text: tame(footer) },
        timestamp: new Date(now).toISOString(),
      },
    ],
    allowed_mentions: { parse: [] },
  }
}

/** A Markdown code fence longer than any run of backticks in the text, so the text cannot end it. */
export function fence(text) {
  let n = 3
  const has = typeof text === 'string' ? (f) => text.includes(f) : (f) => indexOf(text, encoder.encode(f)) !== -1
  while (has('`'.repeat(n))) n++
  return '`'.repeat(n)
}

function indexOf(bytes, part) {
  let at = bytes.indexOf(part[0])
  while (at !== -1 && at + part.length <= bytes.length) {
    let i = 1
    while (i < part.length && bytes[at + i] === part[i]) i++
    if (i === part.length) return at
    at = bytes.indexOf(part[0], at + 1)
  }
  return -1
}

/**
 * RS-XXXXXX.md: the whole ticket in one file, to hand to whoever looks into it. Returned as the
 * parts of a Blob, so that the logs' bytes are not copied into one long string.
 *
 * @returns {(string | Uint8Array)[]}
 */
export function markdown(id, ticket, logs, now) {
  const kind = KINDS[ticket.kind]
  const when = new Date(now).toISOString().replace('T', ' ').slice(0, 16) + ' UTC'
  const block = (text) => {
    const f = fence(text)
    return `${f}text\n${text}\n${f}\n`
  }
  const head = [
    `# ${id} · ${APPS[ticket.app].label} · ${one(ticket.summary)}`,
    '',
    `- Ticket: ${id}`,
    `- Sent: ${when}`,
    `- Kind: ${kind.label}`,
    `- About: ${appLine(ticket)}`,
    `- Contact: ${ticket.contact || 'none given'}`,
    '',
    '## Details',
    '',
    ticket.details ? block(ticket.details) : 'No details given.\n',
    '## System',
    '',
    `- Raven Suite ${ticket.system.hub}`,
    `- ${ticket.system.os}`,
    ticket.system.apps.length ? '- Apps installed:' : '- Apps installed: none',
    ...ticket.system.apps.map((a) => `  - ${a.name}${a.version ? ` ${a.version}` : ''}`),
    '',
    '## Logs',
    '',
    logs.length ? '' : 'None were sent.\n',
  ].join('\n')
  /** @type {(string | Uint8Array)[]} */
  const parts = [head]
  for (const log of logs) {
    const f = fence(log.bytes)
    const cut = log.cut ? `, cut: the first ${size(log.cut)} were left out` : ''
    const ends = log.bytes.length > 0 && log.bytes[log.bytes.length - 1] === 0x0a
    parts.push(`### ${log.name}\n\n${size(log.size)}${cut}.\n\n${f}text\n`, log.bytes, `${ends ? '' : '\n'}${f}\n\n`)
  }
  return parts
}

/**
 * Everything the forum post is made of.
 *
 * @param {string} id
 * @param {Ticket} ticket
 * @param {number} now
 */
export function post(id, ticket, now) {
  const logs = fitLogs(ticket.logs)
  const taken = new Set([`${id}.md`.toLowerCase()])
  /** @type {{ name: string, parts: (string | Uint8Array)[], type: string, description: string }[]} */
  const files = [
    {
      name: `${id}.md`,
      parts: markdown(id, ticket, logs, now),
      type: 'text/markdown; charset=utf-8',
      description: 'The whole ticket in one file: the details, the system and every log',
    },
  ]
  for (const log of logs) {
    if (log.bytes.length === 0) continue
    files.push({
      name: fileName(log.name, taken),
      parts: [log.bytes],
      type: 'text/plain; charset=utf-8',
      description: clip(tame(one(`Log: ${log.name}`)), 1024),
    })
  }
  return { title: title(id, ticket), message: message(id, ticket, logs, now), files }
}

/** The forum's tags that fit the ticket's kind and app, by name; moderated tags are left alone,
 *  as only moderators may set them. At most 5, Discord's limit. */
export function tagsFor(ticket, tags) {
  const wanted = [...KINDS[ticket.kind].names, ...APPS[ticket.app].names]
  return tags
    .filter((t) => !t.moderated && wanted.includes(t.name.trim().toLowerCase()))
    .slice(0, 5)
    .map((t) => t.id)
}

/** The request that opens the post: payload_json and the files, as Discord's multipart form. */
export function form(built, tagIds) {
  const data = new FormData()
  const payload = {
    name: built.title,
    message: {
      ...built.message,
      attachments: built.files.map((f, i) => ({ id: i, filename: f.name, description: f.description })),
    },
    applied_tags: tagIds,
  }
  data.append('payload_json', JSON.stringify(payload))
  built.files.forEach((f, i) => data.append(`files[${i}]`, new Blob(f.parts, { type: f.type }), f.name))
  return data
}
