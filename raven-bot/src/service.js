// Raven's web side: support tickets from the hub, release posts, and a health check for setting
// it up.
//
//   POST /v1/tickets   a ticket (JSON) → { "ticket": "RS-XXXXXX" }, posted in the tickets forum
//   POST /v1/github    GitHub's notice of a release (a webhook) → { "posted": "PSP-Connect 0.4.0" }
//                      in the updates channel, or { "skipped": "why not" }
//   GET  /v1/health    what Raven found on Discord and what is missing (names and yes/no only)
//
// Errors are { "error": "code" }, as the licence service answers. Settings (wrangler.toml and
// `wrangler secret put`):
//   DISCORD_TOKEN          the bot's token (a secret)
//   GITHUB_WEBHOOK_SECRET  the secret GitHub signs its notices with (a secret)
//   COMMUNITY_ROLE         the role new members get (default Community)
//   TICKETS_CHANNEL        the forum tickets go to (default tickets)
//   UPDATES_CHANNEL        the channel releases are posted in (default updates)
//   GUILD_ID               optional: the server, when Raven is in more than one
//   BY_ADDRESS             rate limit for tickets by internet address (a binding); without it, none
//   HEALTH_BY_ADDRESS      rate limit for the health check by internet address (a binding)
//
// index.js is the Cloudflare Worker around this; the tests run it in Node with Discord acted out.

import {
  ANNOUNCEMENT,
  DiscordError,
  NotSetUp,
  TO_ANNOUNCE,
  TO_POST,
  bits,
  channelPermissions,
  discord,
  findSetup,
  forget,
  has,
  names,
  pickChannel,
  pickForum,
  pickGuild,
  pickRole,
  remembered,
  serverPermissions,
} from './discord.js'
import { POST, announce, announcement, signed } from './releases.js'
import { form, post, readTicket, tagsFor, ticketId, APPS, KINDS } from './ticket.js'

/** How long a client is asked to wait after too many requests, in seconds: the limits' period. */
export const WAIT = 60

/**
 * Stand-ins the tests pass in place of the real thing.
 * @typedef {{ fetch?: typeof fetch, now?: () => number, sleep?: (ms: number) => Promise<void>,
 *   random?: (bytes: Uint8Array) => void, cache?: Map<string, any> }} Stand
 */

/**
 * Answers one request.
 *
 * @param {Request} request
 * @param {object} env
 * @param {Stand} [stand]
 */
export async function handle(request, env, stand = {}) {
  const { pathname } = new URL(request.url)
  if (pathname === '/v1/tickets') {
    if (request.method !== 'POST') return refuse(405, 'method-not-allowed', { Allow: 'POST' })
    return ticket(request, env, stand)
  }
  if (pathname === '/v1/github') {
    if (request.method !== 'POST') return refuse(405, 'method-not-allowed', { Allow: 'POST' })
    return release(request, env, stand)
  }
  if (pathname === '/v1/health') {
    if (request.method !== 'GET') return refuse(405, 'method-not-allowed', { Allow: 'GET' })
    if (!(await allowed(env.HEALTH_BY_ADDRESS, request.headers.get('CF-Connecting-IP')))) return tooMany()
    const report = await health(env, stand)
    return answer(report.ok ? 200 : 503, report, {}, 2)
  }
  return refuse(404, 'not-found')
}

function answer(status, body, headers = {}, indent = undefined) {
  return new Response(JSON.stringify(body, null, indent), {
    status,
    headers: { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store', ...headers },
  })
}

const refuse = (status, error, headers, more = {}) => answer(status, { error, ...more }, headers)

const tooMany = () => refuse(429, 'too-many-requests', { 'Retry-After': String(WAIT) })

/** @typedef {{ limit: (options: { key: string }) => Promise<{ success: boolean }> }} Limit */

/**
 * Whether a rate limit lets one more request through for this key. Yes without a limit or
 * without a key to count by, and yes when the limit cannot be asked: a fault in it must never
 * turn people away.
 *
 * @param {Limit | undefined} limit
 * @param {string | null} key
 */
async function allowed(limit, key) {
  if (!limit || !key) return true
  try {
    const { success } = await limit.limit({ key })
    return success !== false
  } catch {
    return true
  }
}

// ---- tickets ------------------------------------------------------------------------------------

/** POST /v1/tickets. */
async function ticket(request, env, stand) {
  const now = stand.now ?? Date.now
  const cache = stand.cache ?? remembered
  if (!(await allowed(env.BY_ADDRESS, request.headers.get('CF-Connecting-IP')))) return tooMany()
  const read = await readTicket(request)
  if ('error' in read) return refuse(read.status, read.error, {}, read.field ? { field: read.field } : {})
  if (!env.DISCORD_TOKEN) return failed(new NotSetUp('DISCORD_TOKEN is not set: npx wrangler@4 secret put DISCORD_TOKEN'))

  const id = ticketId(stand.random)
  const built = post(id, read.ticket, now())
  const api = discord(env.DISCORD_TOKEN, { fetch: stand.fetch, sleep: stand.sleep, patient: true })
  for (let attempt = 0; ; attempt++) {
    try {
      const { forum } = await findSetup(api, env, { need: 'forum', cache, now, fresh: attempt > 0 })
      await api.postForm(`/channels/${forum.id}/threads`, () => form(built, tagsFor(read.ticket, forum.tags)))
      const bytes = read.ticket.logs.reduce((sum, l) => sum + l.text.length, 0)
      console.log(`Raven: ticket ${id} posted (${KINDS[read.ticket.kind].label}, ${APPS[read.ticket.app].label}, ${read.ticket.logs.length} logs, ${bytes} characters of logs)`)
      return answer(200, { ticket: id })
    } catch (e) {
      // A remembered forum that is gone (deleted, or made again): look again, once.
      if (attempt === 0 && e instanceof DiscordError && e.status === 404) {
        forget(cache)
        continue
      }
      return failed(e, id)
    }
  }
}

// ---- release posts ------------------------------------------------------------------------------

/** POST /v1/github: GitHub's notice of a release. GitHub keeps the answer with the delivery
 *  (Settings, Webhooks, Recent Deliveries), where a delivery that failed can be sent again. */
async function release(request, env, stand) {
  if (!env.GITHUB_WEBHOOK_SECRET) {
    console.error('Raven: GitHub sent a notice, but GITHUB_WEBHOOK_SECRET is not set: npx wrangler@4 secret put GITHUB_WEBHOOK_SECRET')
    return refuse(503, 'not-set-up')
  }
  if (Number(request.headers.get('Content-Length') ?? 0) > POST.delivery) return refuse(413, 'too-large')
  const body = new Uint8Array(await request.arrayBuffer())
  if (body.length > POST.delivery) return refuse(413, 'too-large')
  if (!(await signed(body, request.headers.get('X-Hub-Signature-256'), env.GITHUB_WEBHOOK_SECRET))) return refuse(401, 'bad-signature')
  let payload
  try {
    payload = JSON.parse(new TextDecoder().decode(body))
  } catch {
    return refuse(400, 'bad-request', {}, { field: 'body' })
  }
  const event = request.headers.get('X-GitHub-Event')
  if (event === 'ping') return answer(200, { ok: true })
  if (event !== 'release') return answer(200, { skipped: `not a release notice (${event ?? 'no event'})` })

  const found = announcement(payload)
  if ('skipped' in found) return answer(200, found)
  if (!env.DISCORD_TOKEN) return failed(new NotSetUp('DISCORD_TOKEN is not set: npx wrangler@4 secret put DISCORD_TOKEN'), found.title)
  try {
    const done = await announce(env, found, stand)
    console.log('posted' in done ? `Raven: ${done.posted} posted in #${done.channel}` : `Raven: ${done.skipped}`)
    return answer(200, done)
  } catch (e) {
    return failed(e, found.title)
  }
}

/** Why a ticket or a release could not be posted: in the Worker's log in full, to the hub or
 *  GitHub as a code. */
function failed(e, id = 'the ticket') {
  if (e instanceof NotSetUp) {
    console.error(`Raven: ${id} was not posted: ${e.message}`)
    return refuse(503, 'not-set-up')
  }
  if (e instanceof DiscordError) {
    console.error(`Raven: ${id} was not posted: ${e.message}`)
    if (e.unreachable) return refuse(502, 'discord-unreachable')
    if (e.status === 429) return refuse(503, 'discord-busy', { 'Retry-After': String(Math.max(1, Math.ceil(e.retryAfter))) })
    // A wrong token, missing permissions, a channel or server that is gone, a forum that
    // requires a tag (40067): all things to set up on Discord. /v1/health says which.
    if (e.status === 401 || e.status === 403 || e.status === 404 || e.code === 40067) return refuse(503, 'not-set-up')
    return refuse(502, 'discord-refused')
  }
  console.error(`Raven: ${id} was not posted: ${e instanceof Error ? e.stack : e}`)
  return refuse(500, 'internal-error')
}

// ---- health -------------------------------------------------------------------------------------

/**
 * What Raven finds on Discord, looked up afresh: the bot, its server, the Community role and
 * whether Raven can give it, and the tickets forum and whether Raven can post there. Names and
 * yes/no only: no IDs, nothing secret. `missing` says, in words, what to do.
 *
 * @param {object} env
 * @param {Stand} [stand]
 */
export async function health(env, stand = {}) {
  const wanted = names(env)
  const missing = []
  const report = {
    ok: false,
    bot: { signedIn: false, name: null },
    server: { found: false, name: null },
    community: { name: wanted.role, found: false, membersIntent: false, manageRoles: false, belowRaven: false },
    tickets: { name: wanted.forum, found: false, canPost: false, tags: [] },
    updates: { name: wanted.updates, found: false, canPost: false, announcement: false, github: !!env.GITHUB_WEBHOOK_SECRET },
    missing,
  }
  if (!env.DISCORD_TOKEN) {
    missing.push("Raven has no bot token: run npx wrangler@4 secret put DISCORD_TOKEN in raven-bot and paste the token from the Developer Portal (Raven, Bot, Reset Token).")
    return report
  }
  const api = discord(env.DISCORD_TOKEN, { fetch: stand.fetch })
  const cache = stand.cache ?? remembered
  try {
    const me = await api.get('/users/@me')
    report.bot = { signedIn: true, name: me.global_name ?? me.username }

    const picked = pickGuild(await api.get('/users/@me/guilds'), wanted.guild)
    if ('problem' in picked) {
      missing.push(picked.problem)
      return report
    }
    const guild = picked.guild
    report.server = { found: true, name: guild.name }

    const [roles, channels, member] = await Promise.all([
      api.get(`/guilds/${guild.id}/roles`),
      api.get(`/guilds/${guild.id}/channels`),
      api.get(`/guilds/${guild.id}/members/${me.id}`),
    ])
    const mine = member.roles ?? []
    const base = serverPermissions(guild.id, roles, mine)
    const top = Math.max(0, ...roles.filter((r) => mine.includes(r.id)).map((r) => r.position))

    // The Community role, and whether Raven can list the members and give it.
    const role = pickRole(roles, wanted.role)
    report.community.manageRoles = has(base, 'MANAGE_ROLES')
    report.community.membersIntent = await canListMembers(api, guild.id)
    if (!report.community.membersIntent) {
      missing.push("Raven cannot list the server's members: in the Developer Portal, open Raven, Bot, and turn on Server Members Intent (under Privileged Gateway Intents).")
    }
    if (!role) {
      missing.push(`There is no role named ${wanted.role}: create it in Server Settings, Roles, below Raven's role.`)
    } else {
      report.community = { ...report.community, name: role.name, found: true, belowRaven: role.position < top && !role.managed }
      if (role.managed) missing.push(`The role ${role.name} belongs to an app or integration, so no one can give it: use a role of your own.`)
      else if (!report.community.belowRaven) {
        missing.push(`${role.name} is above Raven's role, so Raven cannot give it: in Server Settings, Roles, drag Raven's role above ${role.name}.`)
      }
    }
    if (!report.community.manageRoles) {
      missing.push("Raven may not manage roles: give Raven's role the Manage Roles permission (the invite link in the README asks for it).")
    }

    // The tickets forum, and whether Raven can open posts in it.
    const forum = pickForum(channels, wanted.forum)
    if ('problem' in forum) {
      missing.push(forum.problem)
    } else {
      const here = channelPermissions(base, forum.forum, guild.id, mine, me.id)
      const lacking = TO_POST.filter((name) => !has(here, name))
      const tags = forum.forum.available_tags ?? []
      report.tickets = {
        name: forum.forum.name,
        found: true,
        canPost: lacking.length === 0,
        tags: tags.map((t) => t.name),
      }
      // Where Raven's permissions in the forum come from, by name (no IDs): the server's, then each
      // of the forum's entries that applies to Raven, so a setup that looks right can be checked.
      const says = (sum) => Object.fromEntries(TO_POST.map((name) => [PERMISSION_WORDS[name], has(sum, name)]))
      const words = (o) => {
        const show = (sum) => TO_POST.filter((name) => has(sum, name)).map((name) => PERMISSION_WORDS[name])
        return { allow: show(bits(o.allow)), deny: show(bits(o.deny)) }
      }
      report.tickets.raven = {
        roles: roles.filter((r) => mine.includes(r.id)).map((r) => r.name),
        server: says(base),
        entries: (forum.forum.permission_overwrites ?? [])
          .filter((o) => o.id === guild.id || (o.type === 0 && mine.includes(o.id)) || (o.type === 1 && o.id === me.id))
          .map((o) => ({
            for: o.id === guild.id ? '@everyone' : o.type === 1 ? 'Raven (member)' : roles.find((r) => r.id === o.id)?.name ?? 'a role',
            ...words(o),
          })),
        otherEntries: (forum.forum.permission_overwrites ?? []).filter(
          (o) => !(o.id === guild.id || (o.type === 0 && mine.includes(o.id)) || (o.type === 1 && o.id === me.id)),
        ).map((o) => (o.type === 1 ? 'a member' : roles.find((r) => r.id === o.id)?.name ?? 'a role')),
        inForum: says(here),
      }
      if (lacking.length) {
        const words = lacking.map((name) => PERMISSION_WORDS[name]).join(', ')
        missing.push(`Raven cannot post in #${forum.forum.name}: in the channel's settings, Permissions, add Raven and allow ${words}.`)
      }
      // A forum that requires a tag refuses posts without one: Raven needs a tag it can set.
      const usable = tags.filter((t) => !t.moderated).map((t) => t.name.trim().toLowerCase())
      const fitting = [...Object.values(KINDS), ...Object.values(APPS)].flatMap((k) => k.names)
      if ((forum.forum.flags ?? 0) & REQUIRE_TAG && !usable.some((name) => fitting.includes(name))) {
        missing.push(`#${forum.forum.name} requires a tag on every post, and has none Raven can use: add tags named Problem, Question, Supporter and Idea, or turn off "Require people to select tags".`)
      }
    }
    // The updates channel, and whether Raven can post releases there.
    const updates = pickChannel(channels, wanted.updates)
    if ('problem' in updates) {
      missing.push(updates.problem)
    } else {
      const here = channelPermissions(base, updates.channel, guild.id, mine, me.id)
      const lacking = TO_ANNOUNCE.filter((name) => !has(here, name))
      report.updates = {
        ...report.updates,
        name: updates.channel.name,
        found: true,
        canPost: lacking.length === 0,
        announcement: updates.channel.type === ANNOUNCEMENT,
      }
      if (lacking.length) {
        const words = lacking.map((name) => (name === 'SEND_MESSAGES' ? 'Send Messages' : PERMISSION_WORDS[name])).join(', ')
        missing.push(`Raven cannot post releases in #${updates.channel.name}: in the channel's settings, Permissions, add Raven and allow ${words}.`)
      }
    }
    if (!env.GITHUB_WEBHOOK_SECRET) {
      missing.push("Raven has no secret to check GitHub's release notices with: run npx wrangler@4 secret put GITHUB_WEBHOOK_SECRET in raven-bot, with the secret of the webhooks (README, Release posts).")
    }

    // Something may just have been changed on Discord: tickets and releases look again from here on.
    forget(cache)
  } catch (e) {
    if (e instanceof DiscordError && e.status === 401) {
      report.bot.signedIn = false
      missing.push('Discord does not accept the bot token: reset it in the Developer Portal (Raven, Bot, Reset Token) and set it again with npx wrangler@4 secret put DISCORD_TOKEN.')
    } else if (e instanceof DiscordError && e.unreachable) {
      missing.push(`Discord could not be reached just now (${e.status ? `HTTP ${e.status}` : 'no answer'}): try again in a minute.`)
    } else if (e instanceof DiscordError) {
      missing.push(`Discord refused a question Raven asked: ${e.message}`)
    } else {
      throw e
    }
    return report
  }
  report.ok = missing.length === 0
  return report
}

/** Discord's forum flag: every post needs a tag. */
const REQUIRE_TAG = 1 << 4

const PERMISSION_WORDS = {
  VIEW_CHANNEL: 'View Channel',
  SEND_MESSAGES: 'Send Messages (Create Posts)',
  EMBED_LINKS: 'Embed Links',
  ATTACH_FILES: 'Attach Files',
  READ_MESSAGE_HISTORY: 'Read Message History',
}

/** Whether Discord lets Raven list the server's members: no without the Server Members Intent
 *  (it answers 403, Missing Access). */
async function canListMembers(api, guildId) {
  try {
    await api.get(`/guilds/${guildId}/members?limit=1`)
    return true
  } catch (e) {
    if (e instanceof DiscordError && e.status === 403) return false
    throw e
  }
}
