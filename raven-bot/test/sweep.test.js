// The Community role's sweep, with Discord acted out.

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { SWEEP, randomStart, sweep } from '../src/sweep.js'
import { BOT, COMMUNITY, GUILD, TOKEN, fakeDiscord, member } from './fake-discord.js'

const env = { DISCORD_TOKEN: TOKEN, COMMUNITY_ROLE: 'Community' }
const NOW = Date.UTC(2026, 11, 9, 12, 0, 0)

/** A member ID from a moment of Discord's life (a fraction of it), as IDs are made. */
const idAt = (fraction, n = 0) => String(BigInt(Math.floor(fraction * (NOW - 1_420_070_400_000))) * 4194304n + BigInt(n))

/** One run with its own memory; `cursors` carries over between runs of the same copy. */
async function run(discord, { cursors = new Map(), cache = new Map(), random = () => 0, settings = env, slept = [] } = {}) {
  const report = await sweep(settings, {
    fetch: discord.fetch,
    now: () => NOW,
    random,
    cache,
    cursors,
    sleep: async (ms) => void slept.push(ms),
  })
  return report
}

const quiet = (t) => {
  t.mock.method(console, 'log', () => {})
  t.mock.method(console, 'warn', () => {})
}

const grants = (discord) => discord.calls.filter((c) => c.method === 'PUT').map((c) => c.path.split('/')[4])

test('new members get the Community role; bots, pending members and those who have it are left alone', async (t) => {
  quiet(t)
  const discord = fakeDiscord({
    members: [
      member(BOT, { user: { bot: true } }),
      member('2001'),
      member('2002', { roles: [COMMUNITY] }),
      member('2003', { pending: true }),
      member('2004', { user: { bot: true } }),
      member('2005', { roles: ['1000000000000000999'] }),
    ],
  })
  const report = await run(discord)
  assert.deepEqual(grants(discord), ['2001', '2005'])
  assert.deepEqual(
    discord.calls.map((c) => `${c.method} ${c.path}${c.search.size ? `?${c.search}` : ''}`),
    [
      'GET /users/@me/guilds',
      `GET /guilds/${GUILD}/roles`,
      `GET /guilds/${GUILD}/members?limit=1000&after=0`,
      `PUT /guilds/${GUILD}/members/2001/roles/${COMMUNITY}`,
      `PUT /guilds/${GUILD}/members/2005/roles/${COMMUNITY}`,
    ],
  )
  const put = discord.calls.find((c) => c.method === 'PUT')
  assert.equal(put.headers.Authorization, `Bot ${TOKEN}`)
  assert.equal(put.headers['X-Audit-Log-Reason'], 'Raven%3A%20new%20member')
  assert.deepEqual(report, { checked: 6, given: 2, had: 1, pending: 1, bots: 2, pages: 1, round: true, stopped: null })
  assert.equal(console.log.mock.calls.length, 1, 'giving roles is logged')

  // The next minute: nothing to do, and nothing in the log.
  discord.calls.length = 0
  const again = await run(discord)
  assert.equal(again.given, 0)
  assert.deepEqual(grants(discord), [])
  assert.equal(console.log.mock.calls.length, 1)

  // A pending member who agrees to the rules gets it at the next run.
  discord.state.members.find((m) => m.user.id === '2003').pending = false
  await run(discord)
  assert.deepEqual(grants(discord), ['2003'])
})

test('pages of 1000 are followed, a run stops after its pages, and the next run goes on from there', async (t) => {
  quiet(t)
  const members = Array.from({ length: 4600 }, (_, i) => member(3000 + i, { roles: i % 500 === 7 ? [] : [COMMUNITY] }))
  const discord = fakeDiscord({ members })
  const cursors = new Map()
  const first = await run(discord, { cursors })
  assert.equal(SWEEP.pages, 4)
  assert.equal(first.pages, 4)
  assert.equal(first.checked, 4000)
  assert.equal(first.round, false)
  assert.deepEqual(grants(discord), ['3007', '3507', '4007', '4507', '5007', '5507', '6007', '6507'])
  const lists = () => discord.calls.filter((c) => c.method === 'GET' && c.path.endsWith('/members')).map((c) => c.search.get('after'))
  assert.deepEqual(lists(), ['0', '3999', '4999', '5999'])
  assert.equal(cursors.get(GUILD), '6999')

  discord.calls.length = 0
  const second = await run(discord, { cursors })
  assert.deepEqual(lists(), ['6999', '0', '3999', '4999'], 'on to the end, then round from the start')
  assert.deepEqual(grants(discord), ['7007', '7507'])
  assert.equal(second.round, false, 'its pages were used before it came round')
  discord.calls.length = 0
  const third = await run(discord, { cursors })
  assert.equal(third.given, 0, 'everyone has it now')
})

test('a run in a new copy of the Worker starts at a random place and goes round to it', async (t) => {
  quiet(t)
  const early = Array.from({ length: 5 }, (_, i) => member(idAt(0.2, i)))
  const late = Array.from({ length: 5 }, (_, i) => member(idAt(0.8, i)))
  const discord = fakeDiscord({ members: [...early, ...late] })
  const cursors = new Map()
  const report = await run(discord, { cursors, random: () => 0.5 })
  const start = randomStart(NOW, () => 0.5)
  assert.ok(BigInt(early[4].user.id) < BigInt(start) && BigInt(start) < BigInt(late[0].user.id))
  const lists = discord.calls.filter((c) => c.path.endsWith('/members')).map((c) => c.search.get('after'))
  assert.deepEqual(lists, [start, '0'])
  assert.deepEqual(grants(discord), [...late, ...early].map((m) => m.user.id), 'everyone, once')
  assert.equal(report.round, true)
  assert.equal(cursors.get(GUILD), '0', 'a small server: next time from the start')
  assert.equal(randomStart(NOW, () => 0), '0')
})

test('at most 25 roles a run; the rest at the next', async (t) => {
  quiet(t)
  const discord = fakeDiscord({ members: Array.from({ length: 30 }, (_, i) => member(5000 + i)) })
  const cursors = new Map()
  const first = await run(discord, { cursors })
  assert.equal(first.given, SWEEP.grants)
  assert.equal(first.round, false)
  assert.equal(cursors.get(GUILD), String(5000 + SWEEP.grants - 1))
  discord.calls.length = 0
  const second = await run(discord, { cursors })
  assert.deepEqual(grants(discord), ['5025', '5026', '5027', '5028', '5029'])
  assert.equal(second.round, true)
})

test("a run never makes more calls than the free plan's 50", async (t) => {
  quiet(t)
  const discord = fakeDiscord({ members: Array.from({ length: 2500 }, (_, i) => member(6000 + i)) })
  const report = await run(discord)
  assert.ok(discord.calls.length <= 50, `${discord.calls.length} calls`)
  assert.ok(discord.calls.length <= SWEEP.calls)
  assert.equal(report.given, SWEEP.grants)
})

test("without the Server Members Intent the run stops and says where to turn it on", async (t) => {
  quiet(t)
  const discord = fakeDiscord({ membersIntent: false, members: [member('2001')] })
  const report = await run(discord)
  assert.match(report.stopped, /Server Members Intent/)
  assert.deepEqual(grants(discord), [])
  assert.match(console.warn.mock.calls[0].arguments[0], /Raven: Community role: Raven may not list the server's members/)
})

test('without Manage Roles, or below the role, the run stops at the first refusal', async (t) => {
  quiet(t)
  const discord = fakeDiscord({
    members: [member('2001'), member('2002')],
    on: [['PUT', /roles/, { status: 403, body: { code: 50013, message: 'Missing Permissions' } }]],
  })
  const cursors = new Map()
  const report = await run(discord, { cursors })
  assert.match(report.stopped, /Manage Roles, and drag it above the Community role/)
  assert.equal(discord.calls.filter((c) => c.method === 'PUT').length, 1)
  assert.equal(report.given, 0)
  assert.equal(cursors.get(GUILD), '0', 'the next run tries the same member again')
})

test("Discord's rate limits: a short wait is waited out, a long one or a 429 ends the run", async (t) => {
  quiet(t)
  const members = [member('2001'), member('2002'), member('2003')]
  const slept = []
  const short = fakeDiscord({
    members: structuredClone(members),
    on: [['PUT', /roles/, () => ({ status: 204, headers: { 'X-RateLimit-Remaining': '0', 'X-RateLimit-Reset-After': '1.5' } })]],
  })
  const waited = await run(short, { slept })
  assert.equal(waited.given, 3)
  assert.deepEqual(slept, [1500, 1500, 1500])

  const long = fakeDiscord({
    members: structuredClone(members),
    on: [['PUT', /roles/, () => ({ status: 204, headers: { 'X-RateLimit-Remaining': '0', 'X-RateLimit-Reset-After': '40' } })]],
  })
  const cursors = new Map()
  const stopped = await run(long, { cursors })
  assert.equal(stopped.given, 1)
  assert.match(stopped.stopped, /wait 40 s/)
  assert.equal(cursors.get(GUILD), '2001', 'the next run goes on after the one that got it')

  const refused = fakeDiscord({
    members: structuredClone(members),
    on: [['PUT', /roles/, { status: 429, body: { message: 'You are being rate limited.', retry_after: 3.2, global: false } }]],
  })
  const report = await run(refused)
  assert.equal(report.given, 0)
  assert.match(report.stopped, /slow down for 3.2 s/)
  assert.equal(refused.calls.filter((c) => c.method === 'PUT').length, 1, 'no waiting in the sweep: the next run goes on')

  const listing = fakeDiscord({ members, on: [['GET', /members\?/, { status: 429, body: { retry_after: 9 } }]] })
  assert.match((await run(listing)).stopped, /slow down for 9 s/)
})

test('a member who left meanwhile is passed over; a role that is gone is looked for again', async (t) => {
  quiet(t)
  const discord = fakeDiscord({
    members: [member('2001'), member('2002')],
    on: [['PUT', /members\/2001\//, { status: 404, body: { code: 10007, message: 'Unknown Member' } }]],
  })
  const report = await run(discord)
  assert.deepEqual(grants(discord), ['2001', '2002'])
  assert.equal(report.given, 1)
  assert.equal(report.stopped, null)

  const cache = new Map()
  const gone = fakeDiscord({ members: [member('2001')], on: [['PUT', /roles/, { status: 404, body: { code: 10011, message: 'Unknown Role' } }]] })
  const lost = await run(gone, { cache })
  assert.match(lost.stopped, /the Community role is gone/)
  assert.equal(cache.size, 0, 'forgotten, so the next run looks it up again')
})

test('what is missing stops the run with words for the log', async (t) => {
  quiet(t)
  const cases = [
    [{}, fakeDiscord(), /DISCORD_TOKEN is not set/],
    [{ ...env, DISCORD_TOKEN: 'wrong' }, fakeDiscord(), /does not accept the bot token/],
    [env, fakeDiscord({ guilds: [] }), /in no server yet/],
    [{ ...env, COMMUNITY_ROLE: 'Members' }, fakeDiscord(), /no role named Members/],
    [env, fakeDiscord({ on: [['GET', /guilds$/, new TypeError('fetch failed')]] }), /could not be reached/],
  ]
  for (const [settings, discord, said] of cases) {
    const report = await run(discord, { settings })
    assert.match(report.stopped, said)
    assert.deepEqual(grants(discord), [])
  }
  // A role of an app or integration cannot be given.
  const managed = fakeDiscord()
  managed.state.roles[1].managed = true
  assert.match((await run(managed)).stopped, /belongs to an app or integration/)
})

test('the role is found once per copy of the Worker, whatever its case', async (t) => {
  quiet(t)
  const discord = fakeDiscord({ members: [member('2001')] })
  const cache = new Map()
  await run(discord, { cache, settings: { ...env, COMMUNITY_ROLE: 'COMMUNITY' } })
  discord.calls.length = 0
  await run(discord, { cache, settings: { ...env, COMMUNITY_ROLE: 'COMMUNITY' } })
  assert.deepEqual(discord.calls.map((c) => `${c.method} ${c.path}`), [`GET /guilds/${GUILD}/members`])
})
