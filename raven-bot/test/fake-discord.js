// Discord acted out for the tests: a server with a Community role, a private tickets forum, an
// updates channel and members, answering the REST calls Raven makes and keeping every call. Names
// and numbers here are made up.

export const TOKEN = 'token-of-the-tests'
export const GUILD = '1000000000000000001'
export const BOT = '1000000000000000900'
export const COMMUNITY = '1000000000000000201'
export const RAVEN_ROLE = '1000000000000000202'
export const FORUM_ID = '1000000000000000300'
export const UPDATES_ID = '1000000000000000310'

const bit = (n) => 1n << BigInt(n)
export const P = {
  VIEW_CHANNEL: bit(10),
  SEND_MESSAGES: bit(11),
  EMBED_LINKS: bit(14),
  ATTACH_FILES: bit(15),
  READ_MESSAGE_HISTORY: bit(16),
  MANAGE_ROLES: bit(28),
}
/** What the invite link in the README asks for. */
export const INVITED = 309506198528n

/** A member as Discord lists them. */
export const member = (id, over = {}) => ({
  user: { id: String(id), username: `member${id}`, bot: false, ...(over.user ?? {}) },
  roles: over.roles ?? [],
  pending: over.pending ?? false,
  joined_at: '2026-12-01T00:00:00.000000+00:00',
})

/**
 * A stand-in for `fetch` that answers as Discord would.
 *
 * @param {object} [over] changes to the server: guilds, roles, channels, members, botRoles,
 *   membersIntent (false: listing members answers 403), and `on`: [method, RegExp, reply] answers
 *   that come first, where reply is { status, body, headers } or a function returning one (or
 *   undefined to answer as usual), or an Error to throw.
 */
export function fakeDiscord(over = {}) {
  const state = {
    me: { id: BOT, username: 'Raven', global_name: null, bot: true },
    guilds: [{ id: GUILD, name: 'Raven Suite Test Server' }],
    roles: [
      { id: GUILD, name: '@everyone', position: 0, permissions: String(P.VIEW_CHANNEL | P.SEND_MESSAGES), managed: false },
      { id: COMMUNITY, name: 'Community', position: 1, permissions: '0', managed: false },
      { id: RAVEN_ROLE, name: 'Raven', position: 2, permissions: String(INVITED), managed: true },
    ],
    channels: [
      { id: '1000000000000000299', type: 4, name: 'Support', permission_overwrites: [] },
      {
        id: FORUM_ID,
        type: 15,
        name: 'tickets',
        flags: 0,
        parent_id: '1000000000000000299',
        available_tags: [
          { id: '1000000000000000401', name: 'Problem', moderated: false },
          { id: '1000000000000000402', name: 'Question', moderated: false },
          { id: '1000000000000000403', name: 'Project', moderated: false },
          { id: '1000000000000000404', name: 'Read', moderated: true },
          { id: '1000000000000000405', name: 'Supporter', moderated: false },
        ],
        // Private: @everyone cannot see it; Raven can.
        permission_overwrites: [
          { id: GUILD, type: 0, allow: '0', deny: String(P.VIEW_CHANNEL) },
          { id: BOT, type: 1, allow: String(P.VIEW_CHANNEL | P.SEND_MESSAGES | P.EMBED_LINKS | P.ATTACH_FILES), deny: '0' },
        ],
      },
      { id: '1000000000000000301', type: 0, name: 'general', permission_overwrites: [] },
      // An announcement channel everyone can read and only Raven (by its role) can post in.
      {
        id: UPDATES_ID,
        type: 5,
        name: '📢・updates',
        permission_overwrites: [
          { id: GUILD, type: 0, allow: '0', deny: String(P.SEND_MESSAGES) },
          { id: RAVEN_ROLE, type: 0, allow: String(P.SEND_MESSAGES), deny: '0' },
        ],
      },
    ],
    /** Messages by channel ID, newest first, as Discord lists them. */
    messages: {},
    botRoles: [RAVEN_ROLE],
    members: [member(BOT, { user: { bot: true }, roles: [RAVEN_ROLE] })],
    membersIntent: true,
    on: [],
    ...over,
  }
  const calls = []

  const reply = (status, body, headers = {}) =>
    new Response(status === 204 ? null : JSON.stringify(body), {
      status,
      headers: { 'Content-Type': 'application/json', ...headers },
    })

  async function fetch(url, init = {}) {
    const method = init.method ?? 'GET'
    const { pathname, searchParams } = new URL(url)
    const path = pathname.replace(/^\/api\/v10/, '')
    calls.push({ method, url, path, search: searchParams, headers: init.headers ?? {}, body: init.body })
    for (const [m, pattern, answer] of state.on) {
      if (m !== method || !pattern.test(path + (searchParams.size ? `?${searchParams}` : ''))) continue
      const given = typeof answer === 'function' ? answer({ method, path, search: searchParams, body: init.body }) : answer
      if (given === undefined) continue
      if (given instanceof Error) throw given
      return reply(given.status, given.body, given.headers)
    }
    if (!url.startsWith('https://discord.com/api/v10/')) return reply(404, { message: '404: Not Found', code: 0 })
    if (init.headers?.Authorization !== `Bot ${TOKEN}`) return reply(401, { message: '401: Unauthorized', code: 0 })

    let match
    if (method === 'GET' && path === '/users/@me') return reply(200, state.me)
    if (method === 'GET' && path === '/users/@me/guilds') return reply(200, state.guilds)
    if ((match = /^\/guilds\/(\d+)\/(roles|channels)$/.exec(path)) && method === 'GET') {
      if (!state.guilds.some((g) => g.id === match[1])) return reply(404, { message: 'Unknown Guild', code: 10004 })
      return reply(200, state[match[2]])
    }
    if ((match = /^\/guilds\/(\d+)\/members$/.exec(path)) && method === 'GET') {
      if (!state.membersIntent) return reply(403, { message: 'Missing Access', code: 50001 })
      const limit = Number(searchParams.get('limit') ?? 1)
      const after = BigInt(searchParams.get('after') ?? 0)
      const page = [...state.members]
        .sort((a, b) => (BigInt(a.user.id) < BigInt(b.user.id) ? -1 : 1))
        .filter((m) => BigInt(m.user.id) > after)
        .slice(0, limit)
      return reply(200, structuredClone(page))
    }
    if ((match = /^\/guilds\/(\d+)\/members\/(\d+)$/.exec(path)) && method === 'GET') {
      if (match[2] === BOT) return reply(200, { user: state.me, roles: state.botRoles })
      const found = state.members.find((m) => m.user.id === match[2])
      return found ? reply(200, found) : reply(404, { message: 'Unknown Member', code: 10007 })
    }
    if ((match = /^\/guilds\/(\d+)\/members\/(\d+)\/roles\/(\d+)$/.exec(path)) && method === 'PUT') {
      const found = state.members.find((m) => m.user.id === match[2])
      if (!found) return reply(404, { message: 'Unknown Member', code: 10007 })
      if (!state.roles.some((r) => r.id === match[3])) return reply(404, { message: 'Unknown Role', code: 10011 })
      if (!found.roles.includes(match[3])) found.roles.push(match[3])
      return reply(204)
    }
    if ((match = /^\/channels\/(\d+)\/messages$/.exec(path))) {
      if (!state.channels.some((c) => c.id === match[1])) return reply(404, { message: 'Unknown Channel', code: 10003 })
      const list = (state.messages[match[1]] ??= [])
      if (method === 'GET') return reply(200, structuredClone(list.slice(0, Number(searchParams.get('limit') ?? 50))))
      if (method === 'POST') {
        const posted = { id: String(1000000000000000600n + BigInt(list.length)), channel_id: match[1], author: { id: BOT, username: 'Raven', bot: true }, ...JSON.parse(init.body) }
        list.unshift(posted)
        return reply(200, posted)
      }
    }
    if ((match = /^\/channels\/(\d+)\/messages\/(\d+)\/crosspost$/.exec(path)) && method === 'POST') {
      const found = (state.messages[match[1]] ?? []).find((m) => m.id === match[2])
      return found ? reply(200, found) : reply(404, { message: 'Unknown Message', code: 10008 })
    }
    if ((match = /^\/channels\/(\d+)\/threads$/.exec(path)) && method === 'POST') {
      const forum = state.channels.find((c) => c.id === match[1])
      if (!forum) return reply(404, { message: 'Unknown Channel', code: 10003 })
      return reply(201, { id: '1000000000000000500', type: 11, parent_id: forum.id, message: { id: '1000000000000000500' } })
    }
    return reply(404, { message: '404: Not Found', code: 0 })
  }

  return { fetch, calls, state }
}

/** A stand-in for a rate limit: lets `allow` requests through per key, and keeps the keys asked. */
export function limit(allow) {
  const counted = new Map()
  const keys = []
  return {
    keys,
    async limit({ key }) {
      keys.push(key)
      counted.set(key, (counted.get(key) ?? 0) + 1)
      return { success: counted.get(key) <= allow }
    },
  }
}
