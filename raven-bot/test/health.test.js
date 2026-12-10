// The health check, the routes, the Worker's file and wrangler.toml.

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import * as entry from '../src/index.js'
import { handle, health, WAIT } from '../src/service.js'
import { BOT, COMMUNITY, FORUM_ID, GUILD, P, RAVEN_ROLE, TOKEN, UPDATES_ID, fakeDiscord, limit } from './fake-discord.js'

const env = { DISCORD_TOKEN: TOKEN, GITHUB_WEBHOOK_SECRET: 'secret-of-the-tests', COMMUNITY_ROLE: 'Community', TICKETS_CHANNEL: 'tickets' }

async function check(discord = fakeDiscord(), settings = env) {
  const response = await handle(new Request('https://support.test/v1/health'), settings, { fetch: discord.fetch, cache: new Map() })
  const text = await response.text()
  return { status: response.status, body: JSON.parse(text), text, discord }
}

test('when everything is in place, the health check says so, with names and nothing else', async () => {
  const { status, body, text, discord } = await check()
  assert.equal(status, 200)
  // Where Raven's permissions in the forum come from, by role name, for checking a setup
  const { raven, ...tickets } = body.tickets
  assert.ok(raven.roles.length > 0 && raven.roles.every((name) => typeof name === 'string'))
  assert.equal(raven.inForum['Send Messages (Create Posts)'], true)
  assert.ok(Array.isArray(raven.entries) && Array.isArray(raven.otherEntries))
  body.tickets = tickets
  assert.deepEqual(body, {
    ok: true,
    bot: { signedIn: true, name: 'Raven' },
    server: { found: true, name: 'Raven Suite Test Server' },
    community: { name: 'Community', found: true, membersIntent: true, manageRoles: true, belowRaven: true },
    tickets: { name: 'tickets', found: true, canPost: true, tags: ['Problem', 'Question', 'Project', 'Read', 'Supporter'] },
    updates: { name: '📢・updates', found: true, canPost: true, announcement: true, github: true },
    missing: [],
  })
  for (const id of [GUILD, BOT, COMMUNITY, RAVEN_ROLE, FORUM_ID, UPDATES_ID]) assert.ok(!text.includes(id), 'no IDs')
  assert.ok(!text.includes(TOKEN))
  assert.ok(!text.includes(env.GITHUB_WEBHOOK_SECRET))
  assert.deepEqual(
    discord.calls.map((c) => `${c.method} ${c.path}${c.search.size ? `?${c.search}` : ''}`),
    [
      'GET /users/@me',
      'GET /users/@me/guilds',
      `GET /guilds/${GUILD}/roles`,
      `GET /guilds/${GUILD}/channels`,
      `GET /guilds/${GUILD}/members/${BOT}`,
      `GET /guilds/${GUILD}/members?limit=1`,
    ],
  )
})

test('without a token it says how to set one, and asks Discord nothing', async () => {
  const { status, body, discord } = await check(fakeDiscord(), { ...env, DISCORD_TOKEN: undefined })
  assert.equal(status, 503)
  assert.equal(body.ok, false)
  assert.equal(body.bot.signedIn, false)
  assert.match(body.missing[0], /npx wrangler@4 secret put DISCORD_TOKEN/)
  assert.equal(discord.calls.length, 0)
})

test('a token Discord does not accept', async () => {
  const { status, body } = await check(fakeDiscord(), { ...env, DISCORD_TOKEN: 'wrong' })
  assert.equal(status, 503)
  assert.equal(body.bot.signedIn, false)
  assert.match(body.missing[0], /does not accept the bot token/)
})

test('without the Server Members Intent, it says where to turn it on', async () => {
  const { status, body } = await check(fakeDiscord({ membersIntent: false }))
  assert.equal(status, 503)
  assert.equal(body.community.membersIntent, false)
  assert.equal(body.community.found, true)
  assert.deepEqual(body.missing, [
    "Raven cannot list the server's members: in the Developer Portal, open Raven, Bot, and turn on Server Members Intent (under Privileged Gateway Intents).",
  ])
})

test('a Community role above Raven, or no Manage Roles, or no role at all', async () => {
  const above = fakeDiscord()
  above.state.roles[1].position = 3
  let { body } = await check(above)
  assert.equal(body.community.belowRaven, false)
  assert.match(body.missing.join('\n'), /Community is above Raven's role, so Raven cannot give it: in Server Settings, Roles, drag Raven's role above Community/)

  const powerless = fakeDiscord()
  powerless.state.roles[2].permissions = String(P.VIEW_CHANNEL)
  ;({ body } = await check(powerless))
  assert.equal(body.community.manageRoles, false)
  assert.match(body.missing.join('\n'), /Manage Roles permission/)

  const none = fakeDiscord()
  none.state.roles.splice(1, 1)
  ;({ body } = await check(none))
  assert.equal(body.community.found, false)
  assert.match(body.missing.join('\n'), /There is no role named Community: create it/)

  const managed = fakeDiscord()
  managed.state.roles[1].managed = true
  ;({ body } = await check(managed))
  assert.match(body.missing.join('\n'), /belongs to an app or integration/)
})

test('a forum Raven cannot see or post in, a channel that is not a forum, or none', async () => {
  const hidden = fakeDiscord()
  hidden.state.channels[1].permission_overwrites = hidden.state.channels[1].permission_overwrites.slice(0, 1)
  let { body } = await check(hidden)
  assert.equal(body.tickets.found, true)
  assert.equal(body.tickets.canPost, false)
  assert.match(body.missing.join('\n'), /Raven cannot post in #tickets: in the channel's settings, Permissions, add Raven and allow View Channel\.$/m)

  // Seeing it through its role is as good as being named.
  const byRole = fakeDiscord()
  byRole.state.channels[1].permission_overwrites = [
    { id: GUILD, type: 0, allow: '0', deny: String(P.VIEW_CHANNEL) },
    { id: RAVEN_ROLE, type: 0, allow: String(P.VIEW_CHANNEL | P.EMBED_LINKS | P.ATTACH_FILES), deny: '0' },
  ]
  ;({ body } = await check(byRole))
  assert.equal(body.tickets.canPost, true)
  assert.equal(body.ok, true)

  // Denied to Raven by name, whatever its role allows.
  const denied = fakeDiscord()
  denied.state.channels[1].permission_overwrites = [
    { id: RAVEN_ROLE, type: 0, allow: String(P.VIEW_CHANNEL), deny: '0' },
    { id: BOT, type: 1, allow: '0', deny: String(P.ATTACH_FILES) },
  ]
  ;({ body } = await check(denied))
  assert.equal(body.tickets.canPost, false)
  assert.match(body.missing.join('\n'), /allow Attach Files\.$/m)

  const text = fakeDiscord({ channels: [{ id: '7', type: 0, name: 'tickets', permission_overwrites: [] }] })
  ;({ body } = await check(text))
  assert.equal(body.tickets.found, false)
  assert.match(body.missing.join('\n'), /#tickets is not a forum channel/)

  ;({ body } = await check(fakeDiscord({ channels: [] })))
  assert.match(body.missing.join('\n'), /There is no forum channel named tickets: create one, private/)
})

test('a forum that requires tags, with none Raven can use', async () => {
  const strict = fakeDiscord()
  strict.state.channels[1].flags = 1 << 4
  strict.state.channels[1].available_tags = [{ id: '1', name: 'Urgent', moderated: false }, { id: '2', name: 'Problem', moderated: true }]
  const { body } = await check(strict)
  assert.match(body.missing.join('\n'), /requires a tag on every post/)

  const fine = fakeDiscord()
  fine.state.channels[1].flags = 1 << 4
  assert.equal((await check(fine)).body.ok, true, 'it has a Problem tag Raven can set')
})

test('Raven in no server, or in several without GUILD_ID', async () => {
  let { body } = await check(fakeDiscord({ guilds: [] }))
  assert.equal(body.server.found, false)
  assert.match(body.missing[0], /in no server yet: invite it/)
  ;({ body } = await check(fakeDiscord({ guilds: [{ id: '1', name: 'a' }, { id: GUILD, name: 'b' }] })))
  assert.match(body.missing[0], /in 2 servers.*set GUILD_ID/)
  ;({ body } = await check(fakeDiscord({ guilds: [{ id: '1', name: 'a' }, { id: GUILD, name: 'b' }] }), { ...env, GUILD_ID: GUILD }))
  assert.equal(body.ok, true)
  assert.equal(body.server.name, 'b')
})

test('Discord out of reach', async () => {
  const { status, body } = await check(fakeDiscord({ on: [['GET', /^\/users\/@me$/, new TypeError('fetch failed')]] }))
  assert.equal(status, 503)
  assert.match(body.missing[0], /could not be reached just now \(no answer\)/)
})

test('the health check forgets what tickets remembered, so a fix shows at once', async () => {
  const cache = new Map([['guild:', { at: Date.now(), value: { id: 'old', name: 'old' } }]])
  await health(env, { fetch: fakeDiscord().fetch, cache })
  assert.equal(cache.size, 0)
})

test('health checks are rate limited by address', async () => {
  const settings = { ...env, HEALTH_BY_ADDRESS: limit(1) }
  const ask = () =>
    handle(new Request('https://support.test/v1/health', { headers: { 'CF-Connecting-IP': '203.0.113.7' } }), settings, {
      fetch: fakeDiscord().fetch,
      cache: new Map(),
    })
  assert.equal((await ask()).status, 200)
  const second = await ask()
  assert.equal(second.status, 429)
  assert.deepEqual(await second.json(), { error: 'too-many-requests' })
  assert.equal(second.headers.get('Retry-After'), String(WAIT))
})

test('an updates channel Raven cannot post in, several like it, or none; and no GitHub secret', async () => {
  const closed = fakeDiscord()
  closed.state.channels.at(-1).permission_overwrites[1].deny = String(P.READ_MESSAGE_HISTORY)
  let { status, body } = await check(closed)
  assert.equal(status, 503)
  assert.equal(body.updates.canPost, false)
  assert.deepEqual(body.missing, ["Raven cannot post releases in #📢・updates: in the channel's settings, Permissions, add Raven and allow Read Message History."])

  // Only @everyone's entry: it may not send there, and Raven's role does not say otherwise.
  const everyone = fakeDiscord()
  everyone.state.channels.at(-1).permission_overwrites.pop()
  ;({ body } = await check(everyone))
  assert.match(body.missing.join('\n'), /allow Send Messages\.$/m)

  const two = fakeDiscord()
  two.state.channels.push({ id: '1000000000000000311', type: 0, name: 'dev-updates', permission_overwrites: [] })
  assert.equal((await check(two)).body.ok, true, 'a name like "updates" comes before one that only contains it')
  two.state.channels.push({ id: '1000000000000000312', type: 0, name: 'updates', permission_overwrites: [] })
  ;({ body } = await check(two))
  assert.equal(body.updates.name, 'updates', 'the exact name comes first')

  const twins = fakeDiscord()
  twins.state.channels.push({ id: '1000000000000000311', type: 0, name: 'update', permission_overwrites: [] })
  ;({ body } = await check(twins))
  assert.match(body.missing.join('\n'), /Several channels are named like updates \(#📢・updates, #update\): set UPDATES_CHANNEL/)

  const none = fakeDiscord()
  none.state.channels.pop()
  ;({ body } = await check(none))
  assert.equal(body.updates.found, false)
  assert.match(body.missing.join('\n'), /There is no text or announcement channel named updates/)

  ;({ status, body } = await check(fakeDiscord(), { ...env, GITHUB_WEBHOOK_SECRET: undefined }))
  assert.equal(status, 503)
  assert.equal(body.updates.github, false)
  assert.match(body.missing.join('\n'), /npx wrangler@4 secret put GITHUB_WEBHOOK_SECRET/)
})

test('only POST /v1/tickets, POST /v1/github and GET /v1/health are answered', async () => {
  const discord = fakeDiscord()
  const ask = (method, path) => handle(new Request(`https://support.test${path}`, { method }), env, { fetch: discord.fetch })
  const get = await ask('GET', '/v1/tickets')
  assert.equal(get.status, 405)
  assert.equal(get.headers.get('Allow'), 'POST')
  assert.deepEqual(await get.json(), { error: 'method-not-allowed' })
  const posted = await ask('POST', '/v1/health')
  assert.equal(posted.status, 405)
  assert.equal(posted.headers.get('Allow'), 'GET')
  const github = await ask('GET', '/v1/github')
  assert.equal(github.status, 405)
  assert.equal(github.headers.get('Allow'), 'POST')
  for (const path of ['/', '/v1', '/v1/tickets/', '/v2/tickets', '/v1/activate']) {
    const response = await ask('POST', path)
    assert.equal(response.status, 404, path)
    assert.deepEqual(await response.json(), { error: 'not-found' })
  }
  assert.equal(discord.calls.length, 0)
})

test('the Worker answers through the same code, runs the sweep on its schedule, and exports nothing else', async () => {
  assert.deepEqual(Object.keys(entry), ['default'])
  assert.deepEqual(Object.keys(entry.default).sort(), ['fetch', 'scheduled'])
  const response = await entry.default.fetch(new Request('https://support.test/v1/nothing'), env)
  assert.equal(response.status, 404)
  // Without a token the sweep stops at once, asking no one.
  const waited = []
  const warn = console.warn
  console.warn = () => {}
  try {
    entry.default.scheduled({ cron: '* * * * *', scheduledTime: Date.now() }, {}, { waitUntil: (p) => waited.push(p) })
    assert.equal(waited.length, 1)
    const report = await waited[0]
    assert.match(report.stopped, /DISCORD_TOKEN is not set/)
  } finally {
    console.warn = warn
  }
})

test('wrangler.toml: the name, the names Raven looks for, the schedule and the two limits', () => {
  const toml = readFileSync(new URL('../wrangler.toml', import.meta.url), 'utf8')
  assert.match(toml, /^name = "raven-suite-support"$/m)
  assert.match(toml, /^main = "src\/index\.js"$/m)
  assert.match(toml, /^COMMUNITY_ROLE = "Community"$/m)
  assert.match(toml, /^TICKETS_CHANNEL = "tickets"$/m)
  assert.match(toml, /^UPDATES_CHANNEL = "updates"$/m)
  assert.doesNotMatch(toml, /GITHUB_WEBHOOK_SECRET\s*=/, 'a secret, never in this file')
  assert.doesNotMatch(toml, /^GUILD_ID/m, 'no server ID to copy: Raven finds it')
  assert.doesNotMatch(toml, /DISCORD_TOKEN\s*=/, 'the token is a secret, never in this file')
  assert.match(toml, /\[triggers\]\s*crons = \["\* \* \* \* \*"\]/)
  const limits = [...toml.matchAll(/\[\[ratelimits\]\]\s*name = "(\w+)"\s*namespace_id = "(\d+)"\s*simple = \{ limit = (\d+), period = (\d+) \}/g)]
  assert.deepEqual(
    limits.map(([, name, , allow, period]) => [name, Number(allow), Number(period)]),
    [
      ['BY_ADDRESS', 2, WAIT],
      ['HEALTH_BY_ADDRESS', 10, WAIT],
    ],
  )
  // Namespaces are the account's: different from each other and from the licence service's.
  const licence = readFileSync(new URL('../../licence-service/wrangler.toml', import.meta.url), 'utf8')
  const taken = [...licence.matchAll(/namespace_id = "(\d+)"/g)].map((m) => m[1])
  const mine = limits.map((l) => l[2])
  assert.equal(new Set(mine).size, mine.length)
  for (const id of mine) assert.ok(!taken.includes(id), `namespace ${id} is the licence service's`)
})
