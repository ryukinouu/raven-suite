// Discord's REST API, as Raven uses it: with the bot token, and nothing else. Raven keeps no
// gateway connection, so Discord shows it as offline in the member list.
//
// Also here: finding the server, the Community role, the tickets forum and the updates channel by
// name (no IDs to copy anywhere), remembered for a few minutes by each copy of the Worker, and the
// permission sums the health check uses.

export const API = 'https://discord.com/api/v10'

/** Discord asks bots to say who they are in this form. */
export const USER_AGENT = 'DiscordBot (https://github.com/ryukinouu/raven-suite, 1)'

/** How long one call to Discord may take, in milliseconds. */
export const TIMEOUT = 10_000

/** The longest Discord's "slow down" is waited out, in seconds, when waiting is allowed. */
export const PATIENCE = 5

/** How long a copy of the Worker remembers what it found, in milliseconds. */
export const REMEMBER = 10 * 60 * 1000

/** Discord's channel types: a text channel, an announcement channel and a forum. */
export const TEXT = 0
export const ANNOUNCEMENT = 5
export const FORUM = 15

/** The permission bits the health check looks at. */
export const PERMISSIONS = {
  ADMINISTRATOR: 1n << 3n,
  VIEW_CHANNEL: 1n << 10n,
  SEND_MESSAGES: 1n << 11n,
  EMBED_LINKS: 1n << 14n,
  ATTACH_FILES: 1n << 15n,
  READ_MESSAGE_HISTORY: 1n << 16n,
  MANAGE_ROLES: 1n << 28n,
}

/** What Raven needs in the tickets forum to open a post with an embed and files. */
export const TO_POST = ['VIEW_CHANNEL', 'SEND_MESSAGES', 'EMBED_LINKS', 'ATTACH_FILES']

/** What Raven needs in the updates channel: to post an embed, and to see whether it posted a
 *  release already. */
export const TO_ANNOUNCE = ['VIEW_CHANNEL', 'SEND_MESSAGES', 'EMBED_LINKS', 'READ_MESSAGE_HISTORY']

/** Discord answered with an error, or could not be reached (status 0). */
export class DiscordError extends Error {
  /**
   * @param {number} status the HTTP status, 0 when there was no answer
   * @param {number} code Discord's JSON error code, 0 when it gave none
   * @param {string} message
   * @param {number} [retryAfter] seconds, for a 429
   */
  constructor(status, code, message, retryAfter = 0) {
    super(message)
    this.name = 'DiscordError'
    this.status = status
    this.code = code
    this.retryAfter = retryAfter
  }

  /** Discord was down, slow or out of reach: nothing about Raven's setup. */
  get unreachable() {
    return this.status === 0 || this.status >= 500
  }
}

/** The run used all the calls it may make (the free plan allows 50 per invocation). */
export class OutOfCalls extends Error {
  constructor() {
    super('used all the calls to Discord one run may make')
    this.name = 'OutOfCalls'
  }
}

/** Something is missing on Discord or in the settings. The message says what, for the log. */
export class NotSetUp extends Error {
  constructor(message) {
    super(message)
    this.name = 'NotSetUp'
  }
}

/**
 * A client for Discord's API with the bot token.
 *
 * @param {string} token
 * @param {{ fetch?: typeof fetch, sleep?: (ms: number) => Promise<void>, calls?: number, patient?: boolean }} [options]
 *   `calls`: the most calls it makes before it throws OutOfCalls. `patient`: wait out a 429 of
 *   up to PATIENCE seconds once, instead of failing at once.
 */
export function discord(token, options = {}) {
  const ask = options.fetch ?? ((url, init) => fetch(url, init))
  const sleep = options.sleep ?? ((ms) => new Promise((resolve) => setTimeout(resolve, ms)))
  const most = options.calls ?? Infinity
  let used = 0

  const api = {
    /** Calls made so far. */
    get used() {
      return used
    },
    /** Calls still allowed. */
    get left() {
      return most - used
    },
    /** What the last answer said about Discord's rate limit for its route. */
    limit: { remaining: Infinity, resetAfter: 0 },
    sleep,

    /**
     * @param {string} method
     * @param {string} path below API, e.g. /users/@me
     * @param {{ json?: unknown, form?: () => FormData, reason?: string }} [body]
     */
    async call(method, path, body = {}) {
      for (let attempt = 0; ; attempt++) {
        try {
          return await once(method, path, body)
        } catch (e) {
          const wait = e instanceof DiscordError && e.status === 429 && options.patient && attempt === 0
          if (!wait || e.retryAfter > PATIENCE) throw e
          await sleep(Math.ceil(e.retryAfter * 1000))
        }
      }
    },
    get: (path) => api.call('GET', path),
    put: (path, reason) => api.call('PUT', path, { reason }),
    post: (path, json) => api.call('POST', path, { json }),
    /** A multipart request: `form` makes the body, again for each try. */
    postForm: (path, form) => api.call('POST', path, { form }),
  }

  async function once(method, path, { json, form, reason }) {
    if (used >= most) throw new OutOfCalls()
    used++
    /** @type {Record<string, string>} */
    const headers = { Authorization: `Bot ${token}`, 'User-Agent': USER_AGENT }
    let payload
    if (json !== undefined) {
      headers['Content-Type'] = 'application/json'
      payload = JSON.stringify(json)
    } else if (form) {
      payload = form()
    }
    if (reason) headers['X-Audit-Log-Reason'] = encodeURIComponent(reason)

    let response
    try {
      response = await ask(`${API}${path}`, { method, headers, body: payload, signal: AbortSignal.timeout(TIMEOUT) })
    } catch (e) {
      throw new DiscordError(0, 0, `Discord could not be reached: ${e instanceof Error ? e.message : e}`)
    }
    const remaining = response.headers.get('X-RateLimit-Remaining')
    api.limit = {
      remaining: remaining === null ? Infinity : Number(remaining),
      resetAfter: Number(response.headers.get('X-RateLimit-Reset-After') ?? 0) || 0,
    }
    if (response.status === 204) return null
    let data = null
    try {
      data = await response.json()
    } catch {
      // not JSON: an error page in front of Discord, or nothing
    }
    if (response.ok && data !== null) return data
    if (response.ok) throw new DiscordError(502, 0, `Discord answered ${method} ${path} with something that is not JSON`)
    const retryAfter = Number(data?.retry_after ?? response.headers.get('Retry-After') ?? 0) || 0
    const code = typeof data?.code === 'number' ? data.code : 0
    const message = typeof data?.message === 'string' ? data.message : `HTTP ${response.status}`
    throw new DiscordError(response.status, code, `${method} ${path}: ${message} (HTTP ${response.status}, code ${code})`, retryAfter)
  }

  return api
}

// ---- finding things by name ---------------------------------------------------------------------

/** The names Raven looks for, from wrangler.toml, and its defaults. */
export function names(env) {
  return {
    role: (env.COMMUNITY_ROLE ?? '').trim() || 'Community',
    forum: (env.TICKETS_CHANNEL ?? '').trim() || 'tickets',
    updates: (env.UPDATES_CHANNEL ?? '').trim() || 'updates',
    guild: (env.GUILD_ID ?? '').trim() || null,
  }
}

const same = (a, b) => typeof a === 'string' && a.trim().toLowerCase() === b.trim().toLowerCase()

/**
 * The server Raven serves, from the servers it is in: the one named by GUILD_ID, or the only one.
 *
 * @param {{ id: string, name: string }[]} guilds
 * @param {string | null} wanted GUILD_ID
 * @returns {{ guild: { id: string, name: string } } | { problem: string }}
 */
export function pickGuild(guilds, wanted) {
  if (wanted) {
    const guild = guilds.find((g) => g.id === wanted)
    return guild ? { guild } : { problem: 'Raven is not in the server GUILD_ID names: invite it with the link in raven-bot/README.md, or correct GUILD_ID.' }
  }
  if (guilds.length === 1) return { guild: guilds[0] }
  if (guilds.length === 0) return { problem: 'Raven is in no server yet: invite it with the link in raven-bot/README.md.' }
  return {
    problem: `Raven is in ${guilds.length} servers, so it does not know which one to serve: set GUILD_ID in wrangler.toml, or remove Raven from the others.`,
  }
}

/** The role with this name (case does not matter), or null. */
export function pickRole(roles, name) {
  return roles.find((r) => same(r.name, name)) ?? null
}

/**
 * The forum with this name (case does not matter).
 *
 * @returns {{ forum: object } | { problem: string, other?: object }}
 */
export function pickForum(channels, name) {
  const named = channels.filter((c) => same(c.name, name))
  const forum = named.find((c) => c.type === FORUM)
  if (forum) return { forum }
  if (named.length) return { problem: `#${name} is not a forum channel: make a forum channel named ${name} (it can replace the other one).`, other: named[0] }
  return { problem: `There is no forum channel named ${name}: create one, private, that only you and Raven can see.` }
}

/** A name with only its letters and digits, in small letters: "📢・Updates" → "updates". */
const squash = (name) => (typeof name === 'string' ? name.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '') : '')

/**
 * The text or announcement channel release posts go to: the one with this name (case does not
 * matter); else the one whose name is this one with decorations (an emoji, a dash) or with or
 * without an s; else the only one whose name contains it ("update-log").
 *
 * @returns {{ channel: object } | { problem: string }}
 */
export function pickChannel(channels, name) {
  const usable = channels.filter((c) => c.type === TEXT || c.type === ANNOUNCEMENT)
  const named = usable.filter((c) => same(c.name, name))
  if (named.length === 1) return { channel: named[0] }
  const stem = squash(name).replace(/s$/, '')
  const like = usable.filter((c) => [stem, `${stem}s`].includes(squash(c.name)))
  const near = like.length ? like : stem ? usable.filter((c) => squash(c.name).includes(stem)) : []
  if (near.length === 1) return { channel: near[0] }
  if (near.length > 1) {
    const list = near.map((c) => `#${c.name}`).join(', ')
    return { problem: `Several channels are named like ${name} (${list}): set UPDATES_CHANNEL in wrangler.toml to the name of the one for release posts.` }
  }
  return { problem: `There is no text or announcement channel named ${name}: create one for release posts, or set UPDATES_CHANNEL in wrangler.toml to its name.` }
}

/** What a copy of the Worker remembers: key → { at, value }. */
export const remembered = new Map()

async function recall(cache, key, now, fresh, load) {
  const hit = cache.get(key)
  if (!fresh && hit && now() - hit.at < REMEMBER) return hit.value
  const value = await load()
  if (value) cache.set(key, { at: now(), value })
  else cache.delete(key)
  return value
}

/** Forgets what was found, after Discord said a remembered channel or role is gone. */
export function forget(cache = remembered) {
  cache.clear()
}

/**
 * The server and the forum, the role or the updates channel, found by name and remembered for
 * REMEMBER. Throws NotSetUp when something is missing, DiscordError when Discord fails.
 *
 * @param {ReturnType<typeof discord>} api
 * @param {object} env
 * @param {{ need: 'forum' | 'role' | 'updates', cache?: Map<string, any>, now?: () => number, fresh?: boolean }} options
 */
export async function findSetup(api, env, { need, cache = remembered, now = Date.now, fresh = false }) {
  const wanted = names(env)
  const guild = await recall(cache, `guild:${wanted.guild ?? ''}`, now, fresh, async () => {
    const picked = pickGuild(await api.get('/users/@me/guilds'), wanted.guild)
    if ('problem' in picked) throw new NotSetUp(picked.problem)
    return { id: picked.guild.id, name: picked.guild.name }
  })
  if (need === 'role') {
    const role = await recall(cache, `role:${guild.id}:${wanted.role.toLowerCase()}`, now, fresh, async () => {
      const found = pickRole(await api.get(`/guilds/${guild.id}/roles`), wanted.role)
      if (!found) throw new NotSetUp(`There is no role named ${wanted.role} in ${guild.name}: create it, below Raven's own role.`)
      if (found.managed) throw new NotSetUp(`The role ${found.name} belongs to an app or integration, so no one can give it: use a role of your own.`)
      return { id: found.id, name: found.name }
    })
    return { guild, role }
  }
  if (need === 'updates') {
    const updates = await recall(cache, `updates:${guild.id}:${wanted.updates.toLowerCase()}`, now, fresh, async () => {
      const picked = pickChannel(await api.get(`/guilds/${guild.id}/channels`), wanted.updates)
      if ('problem' in picked) throw new NotSetUp(picked.problem)
      return { id: picked.channel.id, name: picked.channel.name, announcement: picked.channel.type === ANNOUNCEMENT }
    })
    return { guild, updates }
  }
  const forum = await recall(cache, `forum:${guild.id}:${wanted.forum.toLowerCase()}`, now, fresh, async () => {
    const picked = pickForum(await api.get(`/guilds/${guild.id}/channels`), wanted.forum)
    if ('problem' in picked) throw new NotSetUp(picked.problem)
    const tags = (picked.forum.available_tags ?? []).map((t) => ({ id: t.id, name: t.name, moderated: !!t.moderated }))
    return { id: picked.forum.id, name: picked.forum.name, tags }
  })
  return { guild, forum }
}

// ---- permissions --------------------------------------------------------------------------------

export const bits = (text) => {
  try {
    return BigInt(text ?? 0)
  } catch {
    return 0n
  }
}

/** A member's permissions in the server: @everyone's and those of each of their roles. */
export function serverPermissions(guildId, roles, memberRoles) {
  let sum = 0n
  for (const role of roles) if (role.id === guildId || memberRoles.includes(role.id)) sum |= bits(role.permissions)
  return sum & PERMISSIONS.ADMINISTRATOR ? ~0n : sum
}

/** A member's permissions in one channel: the server's, then the channel's overwrites in Discord's order. */
export function channelPermissions(base, channel, guildId, memberRoles, userId) {
  if (base === ~0n) return base
  const overwrites = channel.permission_overwrites ?? []
  let sum = base
  const everyone = overwrites.find((o) => o.id === guildId)
  if (everyone) sum = (sum & ~bits(everyone.deny)) | bits(everyone.allow)
  let deny = 0n
  let allow = 0n
  for (const o of overwrites) {
    if (o.type === 0 && o.id !== guildId && memberRoles.includes(o.id)) {
      deny |= bits(o.deny)
      allow |= bits(o.allow)
    }
  }
  sum = (sum & ~deny) | allow
  const own = overwrites.find((o) => o.type === 1 && o.id === userId)
  if (own) sum = (sum & ~bits(own.deny)) | bits(own.allow)
  return sum
}

/** Whether a sum of permissions has each named one. */
export const has = (sum, ...wanted) => wanted.every((name) => (sum & PERMISSIONS[name]) === PERMISSIONS[name])
