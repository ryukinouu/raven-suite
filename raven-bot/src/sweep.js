// The Community role: every minute (a Cron Trigger), Raven lists the server's members and gives
// the role to each one who lacks it. Bots are left out, and so are members who have not yet
// passed the server's membership screening (Discord calls them pending): they get the role at
// the first run after they agree to the rules.
//
// The free plan gives each run 10 ms of CPU time and 50 calls to other services, so a run looks
// at no more than SWEEP.pages pages of members and gives the role at most SWEEP.grants times.
// Whatever it did not get to, the next run does. On a server too big for one run, each run
// starts where the last one stopped when Cloudflare runs it in the same copy of the Worker, and
// at a random place otherwise, going round to the start at the end; so every member is reached
// within a few minutes without anything stored.

import { DiscordError, NotSetUp, OutOfCalls, discord, findSetup, forget, remembered } from './discord.js'

export const SWEEP = {
  /** Members per page: Discord's most. */
  page: 1000,
  /** Pages per run: reading a page of 1000 members costs about 1 ms of CPU time. */
  pages: 4,
  /** Roles given per run. */
  grants: 25,
  /** Calls to Discord per run, of the 50 the free plan allows. */
  calls: 40,
  /** The longest Discord's rate limit is waited out in a run, in seconds. */
  wait: 5,
}

/** Discord's first second, 2015-01-01, in Unix milliseconds: user IDs count from it. */
const EPOCH = 1_420_070_400_000

/** Where the next run starts, by server, in this copy of the Worker: the user ID to list after
 *  ('0' is the start). */
export const cursors = new Map()

/** A user ID from a random moment of Discord's life, to start a run at. */
export function randomStart(now, random) {
  const ms = Math.floor(random() * Math.max(0, now - EPOCH))
  return String(BigInt(ms) << 22n)
}

/**
 * One run. Returns what it did; says so in the Worker's log when it gave roles or ran into
 * something.
 *
 * @param {object} env
 * @param {{ fetch?: typeof fetch, now?: () => number, sleep?: (ms: number) => Promise<void>,
 *   random?: () => number, cache?: Map<string, any>, cursors?: Map<string, string> }} [stand]
 */
export async function sweep(env, stand = {}) {
  const now = stand.now ?? Date.now
  const random = stand.random ?? Math.random
  const cache = stand.cache ?? remembered
  const where = stand.cursors ?? cursors
  const sleep = stand.sleep ?? ((ms) => new Promise((resolve) => setTimeout(resolve, ms)))
  const report = { checked: 0, given: 0, had: 0, pending: 0, bots: 0, pages: 0, round: false, stopped: null }
  const done = () => {
    if (report.stopped) console.warn(`Raven: Community role: ${report.stopped}`, JSON.stringify(counts(report)))
    else if (report.given) console.log(`Raven: Community role given to ${report.given} member(s)`, JSON.stringify(counts(report)))
    return report
  }
  if (!env.DISCORD_TOKEN) {
    report.stopped = 'DISCORD_TOKEN is not set: npx wrangler@4 secret put DISCORD_TOKEN'
    return done()
  }

  const api = discord(env.DISCORD_TOKEN, { fetch: stand.fetch, sleep, calls: SWEEP.calls })
  let guild, role
  try {
    ;({ guild, role } = await findSetup(api, env, { need: 'role', cache, now }))
  } catch (e) {
    report.stopped = why(e)
    return done()
  }

  const from = where.get(guild.id) ?? randomStart(now(), random)
  const start = BigInt(from)
  let after = from
  let wrapped = false
  /** The last member handled: the next run starts after them. */
  let last = null
  try {
    pages: for (;;) {
      if (report.pages === SWEEP.pages) break
      const members = await api.get(`/guilds/${guild.id}/members?limit=${SWEEP.page}&after=${after}`)
      report.pages++
      for (const member of members) {
        const id = member.user?.id
        if (typeof id !== 'string') continue
        // Round to where this run began: everyone has been looked at.
        if (wrapped && BigInt(id) > start) {
          report.round = true
          break pages
        }
        if (!(await consider(member, id))) break pages
        last = id
        after = id
      }
      if (members.length < SWEEP.page) {
        if (wrapped || start === 0n) {
          report.round = true
          break
        }
        // The end of the list: on from its start, up to where this run began.
        wrapped = true
        after = '0'
      }
    }
  } catch (e) {
    report.stopped = why(e)
    if (e instanceof DiscordError && e.code === 10011) forget(cache)
  }
  where.set(guild.id, report.round ? '0' : (last ?? from))
  return done()

  /** Gives one member the role if they need it. False when the run has to stop here. */
  async function consider(member, id) {
    report.checked++
    if (member.user.bot) return (report.bots++, true)
    if (member.pending) return (report.pending++, true)
    if ((member.roles ?? []).includes(role.id)) return (report.had++, true)
    if (report.given === SWEEP.grants || api.left === 0) {
      report.checked--
      return false
    }
    try {
      await api.put(`/guilds/${guild.id}/members/${id}/roles/${role.id}`, 'Raven: new member')
    } catch (e) {
      // Gone since the list was made.
      if (e instanceof DiscordError && e.code === 10007) return true
      throw e
    }
    report.given++
    // Discord says how many more it takes right now: wait a moment rather than be refused.
    const { remaining, resetAfter } = api.limit
    if (remaining === 0 && resetAfter > 0) {
      if (resetAfter > SWEEP.wait) {
        report.stopped = `Discord asks to wait ${resetAfter} s before more roles are given; the next run goes on`
        last = id
        return false
      }
      await sleep(Math.ceil(resetAfter * 1000))
    }
    return true
  }
}

const counts = ({ stopped, ...rest }) => rest

/** Why a run stopped, in words for the log, with what to do about it. */
function why(e) {
  if (e instanceof NotSetUp) return e.message
  if (e instanceof OutOfCalls) return 'used the calls one run may make; the next run goes on'
  if (!(e instanceof DiscordError)) return `failed: ${e instanceof Error ? e.stack : e}`
  if (e.status === 401) return 'Discord does not accept the bot token: set it again with npx wrangler@4 secret put DISCORD_TOKEN'
  if (e.status === 429) return `Discord asks to slow down for ${e.retryAfter} s; the next run goes on`
  if (e.unreachable) return `Discord could not be reached (${e.message}); the next run tries again`
  if (e.status === 403 && /\/members\?/.test(e.message)) {
    return "Raven may not list the server's members: turn on Server Members Intent (Developer Portal, Raven, Bot, Privileged Gateway Intents)"
  }
  if (e.status === 403) {
    return "Raven may not give the role: give Raven's role Manage Roles, and drag it above the Community role (Server Settings, Roles)"
  }
  if (e.code === 10011) return 'the Community role is gone; the next run looks for it again'
  return `Discord refused: ${e.message}`
}
