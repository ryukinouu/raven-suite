// Tickets from the hub, end to end with Discord acted out:  npm test  (in raven-bot)

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { handle, WAIT } from '../src/service.js'
import { CROCKFORD, LIMITS, LOG_BUDGET } from '../src/ticket.js'
import { REMEMBER } from '../src/discord.js'
import { FORUM_ID, GUILD, TOKEN, fakeDiscord, limit } from './fake-discord.js'

const env = { DISCORD_TOKEN: TOKEN, COMMUNITY_ROLE: 'Community', TICKETS_CHANNEL: 'tickets' }
const NOW = Date.UTC(2026, 11, 9, 12, 0, 0)

/** A ticket as the hub sends it, with changes. */
const ticket = (over = {}) => ({
  app: 'project',
  kind: 'problem',
  summary: 'The picture freezes after a minute',
  details: 'I start Project, the PSP shows up, and after about a minute the picture stops.\nSound goes on.',
  contact: 'someone on Discord',
  system: {
    hub: '0.4.0',
    os: 'Windows 11 Home 10.0.26100 (x64)',
    apps: [
      { name: 'PSP-Projector', version: 'v0.2.0' },
      { name: 'PSP-Connect', version: 'v0.1.0' },
    ],
  },
  logs: [
    { name: 'PSP-Projector log.txt', text: '12:00:01 started\n12:01:02 STATS fps=0\n' },
    { name: 'PSP-Connect.log', text: '==== 2026-12-09 ====\nlistening\n' },
  ],
  ...over,
})

const post = (body, headers = {}, path = '/v1/tickets') =>
  new Request(`https://support.test${path}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', ...headers },
    body: typeof body === 'string' ? body : JSON.stringify(body),
  })

/** Sends a ticket to a Worker with its own memory, against `discord`. */
async function send(body = ticket(), { discord = fakeDiscord(), settings = env, cache = new Map(), headers, now = () => NOW, sleep } = {}) {
  const slept = []
  const response = await handle(post(body, headers), settings, {
    fetch: discord.fetch,
    now,
    cache,
    random: (bytes) => bytes.set([0, 1, 2, 3, 30, 31]),
    sleep: sleep ?? (async (ms) => void slept.push(ms)),
  })
  return { status: response.status, body: await response.json(), response, calls: discord.calls, discord, slept }
}

/** What the post that opened the ticket carried: its JSON and its files' text. */
async function opened(call) {
  assert.ok(call.body instanceof FormData, 'a multipart body')
  const payload = JSON.parse(call.body.get('payload_json'))
  const files = []
  for (let i = 0; call.body.has(`files[${i}]`); i++) {
    const file = call.body.get(`files[${i}]`)
    files.push({ name: file.name, type: file.type, text: await file.text(), size: file.size })
  }
  return { payload, files }
}

test('a ticket becomes a post in the tickets forum, and the hub gets its number', async () => {
  const { status, body, calls, response } = await send()
  assert.equal(status, 200)
  assert.deepEqual(body, { ticket: 'RS-0123YZ' })
  assert.equal(response.headers.get('Cache-Control'), 'no-store')

  // Exactly these calls: find the server, find the forum, open the post.
  assert.deepEqual(
    calls.map((c) => `${c.method} ${c.path}`),
    ['GET /users/@me/guilds', `GET /guilds/${GUILD}/channels`, `POST /channels/${FORUM_ID}/threads`],
  )
  for (const call of calls) {
    assert.equal(call.headers.Authorization, `Bot ${TOKEN}`)
    assert.match(call.headers['User-Agent'], /^DiscordBot \(https:\/\/github\.com\/ryukinouu\/raven-suite, 1\)$/)
  }
  assert.equal(calls[2].headers['Content-Type'], undefined, 'fetch sets the multipart boundary itself')

  const { payload, files } = await opened(calls[2])
  assert.equal(payload.name, 'RS-0123YZ · Project · The picture freezes after a minute')
  assert.deepEqual(payload.applied_tags, ['1000000000000000401', '1000000000000000403'], 'Problem and Project')
  const { message } = payload
  assert.deepEqual(message.allowed_mentions, { parse: [] })
  assert.equal(message.content, 'New ticket **RS-0123YZ**: problem about Project. Everything is in RS-0123YZ.md.')
  assert.equal(message.embeds.length, 1)
  const [embed] = message.embeds
  assert.equal(embed.title, 'The picture freezes after a minute')
  assert.equal(embed.description, 'I start Project, the PSP shows up, and after about a minute the picture stops.\nSound goes on.')
  assert.equal(embed.footer.text, 'RS-0123YZ · sent from Raven Suite 0.4.0')
  assert.equal(embed.timestamp, '2026-12-09T12:00:00.000Z')
  assert.deepEqual(
    embed.fields.map((f) => [f.name, f.value]),
    [
      ['Kind', 'Problem'],
      ['About', 'Project (PSP-Projector v0.2.0)'],
      ['Raven Suite', '0.4.0'],
      ['System', 'Windows 11 Home 10.0.26100 (x64)'],
      ['Apps installed', 'PSP-Projector v0.2.0\nPSP-Connect v0.1.0'],
      ['Contact', 'someone on Discord'],
      ['Logs', 'PSP-Projector log.txt (38 bytes)\nPSP-Connect.log (31 bytes)'],
    ],
  )

  // The files: the whole ticket as one .md, then each log as a .txt.
  assert.deepEqual(
    message.attachments,
    [
      { id: 0, filename: 'RS-0123YZ.md', description: 'The whole ticket in one file: the details, the system and every log' },
      { id: 1, filename: 'PSP-Projector_log.txt', description: 'Log: PSP-Projector log.txt' },
      { id: 2, filename: 'PSP-Connect.txt', description: 'Log: PSP-Connect.log' },
    ],
  )
  assert.deepEqual(files.map((f) => f.name), ['RS-0123YZ.md', 'PSP-Projector_log.txt', 'PSP-Connect.txt'])
  assert.match(files[0].type, /^text\/markdown/)
  assert.match(files[1].type, /^text\/plain/)
  assert.equal(files[1].text, '12:00:01 started\n12:01:02 STATS fps=0\n')
  assert.equal(files[2].text, '==== 2026-12-09 ====\nlistening\n')
  assert.equal(
    files[0].text,
    [
      '# RS-0123YZ · Project · The picture freezes after a minute',
      '',
      '- Ticket: RS-0123YZ',
      '- Sent: 2026-12-09 12:00 UTC',
      '- Kind: Problem',
      '- About: Project (PSP-Projector v0.2.0)',
      '- Contact: someone on Discord',
      '',
      '## Details',
      '',
      '```text',
      'I start Project, the PSP shows up, and after about a minute the picture stops.',
      'Sound goes on.',
      '```',
      '',
      '## System',
      '',
      '- Raven Suite 0.4.0',
      '- Windows 11 Home 10.0.26100 (x64)',
      '- Apps installed:',
      '  - PSP-Projector v0.2.0',
      '  - PSP-Connect v0.1.0',
      '',
      '## Logs',
      '',
      '### PSP-Projector log.txt',
      '',
      '38 bytes.',
      '',
      '```text',
      '12:00:01 started',
      '12:01:02 STATS fps=0',
      '```',
      '',
      '### PSP-Connect.log',
      '',
      '31 bytes.',
      '',
      '```text',
      '==== 2026-12-09 ====',
      'listening',
      '```',
      '',
      '',
    ].join('\n'),
  )
})

test("a log that does not end with a line break still has its fence on a line of its own", async () => {
  const { status, calls } = await send(ticket({ logs: [{ name: 'server.log', text: 'last line, no break' }] }))
  assert.equal(status, 200)
  const { files } = await opened(calls[2])
  assert.ok(files[0].text.endsWith('```text\nlast line, no break\n```\n\n'), files[0].text)
})

test('ticket numbers are RS- and six Crockford characters, from a good random source', async () => {
  const seen = new Set()
  for (let i = 0; i < 200; i++) {
    const discord = fakeDiscord()
    const response = await handle(post(ticket()), env, { fetch: discord.fetch, cache: new Map() })
    const { ticket: id } = await response.json()
    assert.match(id, /^RS-[0-9A-HJKMNP-TV-Z]{6}$/)
    seen.add(id)
  }
  assert.ok(seen.size >= 199, 'numbers do not repeat')
  assert.equal(CROCKFORD.length, 32)
  assert.ok(!/[ILOU]/.test(CROCKFORD))
})

test('a ticket without logs, contact or details, about another thing', async () => {
  const { status, calls } = await send(ticket({ app: 'other', kind: 'idea', details: '', contact: undefined, logs: undefined }))
  assert.equal(status, 200)
  const { payload, files } = await opened(calls.at(-1))
  assert.equal(payload.name, 'RS-0123YZ · Other · The picture freezes after a minute')
  assert.deepEqual(payload.applied_tags, [], 'the forum has no Idea or Other tag: none, quietly')
  const fields = Object.fromEntries(payload.message.embeds[0].fields.map((f) => [f.name, f.value]))
  assert.equal(fields.Contact, 'None given')
  assert.equal(fields.Logs, 'None')
  assert.equal(fields.About, 'Other')
  assert.equal(payload.message.embeds[0].description, '*No details given.*')
  assert.equal(payload.message.embeds[0].color, 0x2fc1cf)
  assert.deepEqual(files.map((f) => f.name), ['RS-0123YZ.md'])
  assert.match(files[0].text, /## Details\n\nNo details given\.\n/)
  assert.match(files[0].text, /## Logs\n\nNone were sent\.\n/)
})

test('the app line says when the app is not installed, and the hub gives its own version', async () => {
  const hub = await send(ticket({ app: 'hub', kind: 'question' }))
  const about = (r) =>
    r.calls.at(-1).body && JSON.parse(r.calls.at(-1).body.get('payload_json')).message.embeds[0].fields[1].value
  assert.equal(about(hub), 'Raven Suite 0.4.0')
  const read = await send(ticket({ app: 'read', kind: 'supporter' }))
  assert.equal(about(read), 'Read (PSP-Journal, not installed)')
  const tags = JSON.parse(read.calls.at(-1).body.get('payload_json')).applied_tags
  assert.deepEqual(tags, ['1000000000000000405'], 'Supporter; the Read tag is moderated, so Raven leaves it')
})

test('nothing in a ticket can ping anyone or pass for a mention', async () => {
  const { calls } = await send(
    ticket({
      summary: '@everyone look <@1234> and <@&5678> in <#91011> @here',
      details: '**bold** [a link](https://example.invalid) <@!42>\n# heading\n> quote\n- item\n1. first\n2.5 kg',
      contact: '@here <@&1>',
      system: { hub: '0.4.0', os: 'Windows `11`', apps: [{ name: 'PSP-Projector', version: '<@1>' }] },
    }),
  )
  const { payload, files } = await opened(calls.at(-1))
  const text = JSON.stringify(payload)
  assert.deepEqual(payload.message.allowed_mentions, { parse: [] })
  assert.ok(!/@(everyone|here)/.test(text), 'no @everyone or @here as such')
  assert.ok(!/<@[!&]?\d/.test(text) && !/<#\d/.test(text), 'no mention syntax')
  assert.equal(payload.name, 'RS-0123YZ · Project · @\u200beveryone look <\u200b@1234> and <\u200b@&5678> in <\u200b#91011> @\u200bhere')
  const [embed] = payload.message.embeds
  // Shown as typed: markdown is escaped.
  assert.equal(
    embed.description,
    '\\*\\*bold\\*\\* \\[a link\\](https://example.invalid) \\<\u200b@!42\\>\n\\# heading\n\\> quote\n\\- item\n1\\. first\n2.5 kg',
  )
  assert.equal(embed.fields.find((f) => f.name === 'System').value, 'Windows \\`11\\`')
  // The .md keeps what was typed, as a file nobody is pinged by.
  assert.match(files[0].text, /\*\*bold\*\* \[a link\]\(https:\/\/example\.invalid\) <@!42>/)
})

test('a licence key typed into a ticket does not reach Discord', async () => {
  const key = '38B1460A-0FFDE22E-AE7E5B5A-2F13B0F7'
  const { calls } = await send(ticket({ details: `my key is ${key}`, contact: key.toLowerCase() }))
  const { payload, files } = await opened(calls.at(-1))
  assert.ok(!JSON.stringify(payload).toLowerCase().includes(key.toLowerCase()))
  assert.ok(!files[0].text.toLowerCase().includes(key.toLowerCase()))
  assert.match(files[0].text, /my key is <licence key>/)
})

test('a long title is cut to Discord\'s 100 characters', async () => {
  const summary = 'x'.repeat(120)
  const { calls } = await send(ticket({ summary }))
  const { payload } = await opened(calls.at(-1))
  assert.equal(payload.name.length, 100)
  assert.ok(payload.name.endsWith('…'))
  assert.ok(payload.name.startsWith('RS-0123YZ · Project · xxx'))
})

test("the embed keeps within Discord's limits, and the details' rest is in the .md", async () => {
  const details = Array.from({ length: 70 }, (_, i) => `line ${i} ${'*'.repeat(45)}`).join('\n')
  assert.ok(details.length <= LIMITS.details)
  const apps = Array.from({ length: 20 }, (_, i) => ({ name: `App number ${i} ${'_'.repeat(30)}`, version: 'v1.0.0-' + '9'.repeat(40) }))
  const { status, calls } = await send(ticket({ details, contact: '|'.repeat(200), system: { hub: '0.4.0', os: 'o'.repeat(200), apps } }))
  assert.equal(status, 200)
  const { payload, files } = await opened(calls.at(-1))
  const [embed] = payload.message.embeds
  assert.ok(embed.description.length <= 4096)
  assert.ok(embed.description.endsWith('*(The rest is in RS-0123YZ.md.)*'))
  for (const field of embed.fields) assert.ok(field.value.length <= 1024 && field.value.length > 0, field.name)
  const total = embed.title.length + embed.description.length + embed.footer.text.length +
    embed.fields.reduce((sum, f) => sum + f.name.length + f.value.length, 0)
  assert.ok(total <= 6000, `the embed has ${total} characters`)
  assert.ok(payload.message.content.length <= 2000)
  assert.ok(files[0].text.includes(details), 'all of the details are in the .md')
})

test('a log with backticks cannot end its block in the .md', async () => {
  const { calls } = await send(ticket({ logs: [{ name: 'odd.log', text: 'a ``` b ```` c' }] }))
  const { files } = await opened(calls.at(-1))
  assert.match(files[0].text, /\n`````text\na ``` b ```` c\n`````\n/)
})

test('logs too long to send whole keep their end, say so, and the files stay under 8 MB', async () => {
  const lines = (tag, n) => Array.from({ length: n }, (_, i) => `${tag} line ${String(i).padStart(7, '0')} ${'é'.repeat(20)}`).join('\n') + '\n'
  const big = lines('big', 40_000) // about 2.4 MB
  const other = lines('other', 40_000)
  const small = 'a small log\n'
  const body = ticket({
    logs: [
      { name: 'big.log', text: big },
      { name: 'small.log', text: small },
      { name: 'other.log', text: other },
    ],
  })
  assert.ok(JSON.stringify(body).length < LIMITS.request)
  const { status, calls } = await send(body)
  assert.equal(status, 200)
  const { files } = await opened(calls.at(-1))
  const total = files.reduce((sum, f) => sum + f.size, 0)
  assert.ok(total <= LIMITS.attachments, `the files are ${total} bytes`)
  const [, bigFile, smallFile, otherFile] = files
  assert.equal(smallFile.text, small, 'a small log stays whole')
  for (const [file, whole, tag] of [
    [bigFile, big, 'big'],
    [otherFile, other, 'other'],
  ]) {
    assert.match(file.text, /^\[Raven: this log was too long to send whole\. The first [\d.]+ (KB|MB) were left out; this is its last [\d.]+ (KB|MB)\.\]\n/)
    const kept = file.text.slice(file.text.indexOf('\n') + 1)
    assert.ok(whole.endsWith(kept), 'its end, as it was')
    assert.match(kept, new RegExp(`^${tag} line \\d{7} é`), 'from the start of a line')
    assert.ok(kept.length < whole.length)
    assert.ok(Buffer.byteLength(kept) <= LOG_BUDGET)
  }
  const fields = JSON.parse(calls.at(-1).body.get('payload_json')).message.embeds[0].fields
  assert.match(fields.find((f) => f.name === 'Logs').value, /big\.log \(2\.\d MB, cut to its end\)/)
  assert.match(files[0].text, /### big\.log\n\n2\.\d MB, cut: the first [\d.]+ (KB|MB) were left out\./)
})

test('malformed tickets are refused before Discord is asked, with the field that is wrong', async () => {
  const cases = [
    ['', 'body'],
    ['not json', 'body'],
    ['null', 'body'],
    ['[]', 'body'],
    [{ ...ticket(), app: 'psp' }, 'app'],
    [{ ...ticket(), app: undefined }, 'app'],
    [{ ...ticket(), app: 'toString' }, 'app'],
    [{ ...ticket(), kind: 'complaint' }, 'kind'],
    [{ ...ticket(), summary: '' }, 'summary'],
    [{ ...ticket(), summary: '   ' }, 'summary'],
    [{ ...ticket(), summary: 'x'.repeat(121) }, 'summary'],
    [{ ...ticket(), summary: 'two\nlines' }, 'summary'],
    [{ ...ticket(), summary: 42 }, 'summary'],
    [{ ...ticket(), details: 'x'.repeat(4001) }, 'details'],
    [{ ...ticket(), details: 'bell \u0007' }, 'details'],
    [{ ...ticket(), details: ['a'] }, 'details'],
    [{ ...ticket(), contact: 'c'.repeat(201) }, 'contact'],
    [{ ...ticket(), contact: 'a\nb' }, 'contact'],
    [{ ...ticket(), system: undefined }, 'system'],
    [{ ...ticket(), system: 'Windows' }, 'system'],
    [{ ...ticket(), system: { os: 'Windows' } }, 'system.hub'],
    [{ ...ticket(), system: { hub: '0.4.0' } }, 'system.os'],
    [{ ...ticket(), system: { hub: '0.4.0', os: 'Windows', apps: 'all' } }, 'system.apps'],
    [{ ...ticket(), system: { hub: '0.4.0', os: 'Windows', apps: Array(21).fill({ name: 'a' }) } }, 'system.apps'],
    [{ ...ticket(), system: { hub: '0.4.0', os: 'Windows', apps: [{ version: '1' }] } }, 'system.apps[0]'],
    [{ ...ticket(), logs: {} }, 'logs'],
    [{ ...ticket(), logs: Array(10).fill({ name: 'a', text: '' }) }, 'logs'],
    [{ ...ticket(), logs: [{ name: '', text: 'x' }] }, 'logs[0].name'],
    [{ ...ticket(), logs: [{ name: 'a', text: 'x' }, { name: 'b', text: 5 }] }, 'logs[1].text'],
    [{ ...ticket(), logs: [null] }, 'logs[0].name'],
  ]
  for (const [body, field] of cases) {
    const { status, body: answer, calls } = await send(body)
    assert.equal(status, 400, `${JSON.stringify(body)?.slice(0, 60)}`)
    assert.deepEqual(answer, { error: 'bad-request', field }, `${JSON.stringify(body)?.slice(0, 60)}`)
    assert.equal(calls.length, 0)
  }
})

test('the most a ticket may hold is taken: 120, 4000 and 200 characters, 20 apps, 9 logs', async () => {
  const { status, calls } = await send({
    ...ticket(),
    summary: '😀'.repeat(120),
    details: 'd'.repeat(4000),
    contact: 'c'.repeat(200),
    system: { hub: '0.4.0', os: 'Windows', apps: Array.from({ length: 20 }, (_, i) => ({ name: `app${i}`, version: null })) },
    logs: Array.from({ length: 9 }, (_, i) => ({ name: `log ${i}.log`, text: `log ${i}\n` })),
    fromANewerHub: { whatever: true },
  })
  assert.equal(status, 200)
  const { files } = await opened(calls.at(-1))
  assert.equal(files.length, 10, 'the .md and nine logs: the most a message carries')
})

test('a request over 6 MB is refused, whether or not it says its size', async () => {
  const declared = await send(ticket(), { headers: { 'Content-Length': String(LIMITS.request + 1) } })
  assert.equal(declared.status, 413)
  assert.deepEqual(declared.body, { error: 'too-large' })

  // Sent in pieces, without a length: reading stops once it is too long.
  let pulled = 0
  const stream = new ReadableStream({
    pull(controller) {
      pulled++
      if (pulled > 200) return controller.close()
      controller.enqueue(new Uint8Array(64 * 1024).fill(0x20))
    },
  })
  const discord = fakeDiscord()
  const request = new Request('https://support.test/v1/tickets', { method: 'POST', body: stream, duplex: 'half' })
  const response = await handle(request, env, { fetch: discord.fetch, cache: new Map() })
  assert.equal(response.status, 413)
  assert.deepEqual(await response.json(), { error: 'too-large' })
  assert.ok(pulled < 200, 'the rest was not read')
  assert.equal(discord.calls.length, 0)
})

test('too many tickets from one address are refused before anything else', async () => {
  const settings = { ...env, BY_ADDRESS: limit(2) }
  const from = (address) => send(ticket(), { settings, headers: { 'CF-Connecting-IP': address } })
  assert.equal((await from('203.0.113.7')).status, 200)
  assert.equal((await from('203.0.113.7')).status, 200)
  const third = await from('203.0.113.7')
  assert.equal(third.status, 429)
  assert.deepEqual(third.body, { error: 'too-many-requests' })
  assert.equal(third.response.headers.get('Retry-After'), String(WAIT))
  assert.equal(third.calls.length, 0, 'Discord is not asked')
  assert.equal((await from('198.51.100.20')).status, 200, 'another address is not held up')
  // Malformed tickets count too.
  const strict = { ...env, BY_ADDRESS: limit(1) }
  const bad = () => send('not json', { settings: strict, headers: { 'CF-Connecting-IP': '203.0.113.9' } })
  assert.equal((await bad()).status, 400)
  assert.equal((await bad()).status, 429)
})

test('a rate limit that fails lets tickets through', async () => {
  const broken = { limit: async () => { throw new Error('the limit cannot be asked') } }
  const { status } = await send(ticket(), { settings: { ...env, BY_ADDRESS: broken }, headers: { 'CF-Connecting-IP': '203.0.113.7' } })
  assert.equal(status, 200)
})

test('the server and the forum are looked up once, and again after ten minutes', async () => {
  const discord = fakeDiscord()
  const cache = new Map()
  let now = NOW
  const clock = () => now
  await send(ticket(), { discord, cache, now: clock })
  assert.equal(discord.calls.length, 3)
  await send(ticket(), { discord, cache, now: clock })
  assert.deepEqual(discord.calls.slice(3).map((c) => c.method), ['POST'], 'the second ticket only posts')
  now += REMEMBER + 1
  await send(ticket(), { discord, cache, now: clock })
  assert.deepEqual(discord.calls.slice(4).map((c) => `${c.method} ${c.path}`), [
    'GET /users/@me/guilds',
    `GET /guilds/${GUILD}/channels`,
    `POST /channels/${FORUM_ID}/threads`,
  ])
})

test('names are matched whatever their case, and GUILD_ID picks one of several servers', async () => {
  const discord = fakeDiscord({
    guilds: [
      { id: '1000000000000000777', name: 'Somewhere else' },
      { id: GUILD, name: 'Raven Suite Test Server' },
    ],
  })
  discord.state.channels[1].name = 'Tickets'
  const { status } = await send(ticket(), { discord, settings: { ...env, GUILD_ID: GUILD, TICKETS_CHANNEL: 'TICKETS' } })
  assert.equal(status, 200)
  assert.equal(discord.calls[1].path, `/guilds/${GUILD}/channels`)
})

test('a forum that was made again is found again, once', async () => {
  const discord = fakeDiscord()
  const cache = new Map()
  await send(ticket(), { discord, cache })
  // The forum is deleted and made again: a new channel with the same name.
  discord.state.channels[1] = { ...discord.state.channels[1], id: '1000000000000000333' }
  const { status, calls } = await send(ticket(), { discord, cache })
  assert.equal(status, 200)
  assert.deepEqual(calls.slice(3).map((c) => `${c.method} ${c.path}`), [
    `POST /channels/${FORUM_ID}/threads`,
    'GET /users/@me/guilds',
    `GET /guilds/${GUILD}/channels`,
    'POST /channels/1000000000000000333/threads',
  ])
})

test('what is not set up gives not-set-up, and the log says what', async (t) => {
  t.mock.method(console, 'error', () => {})
  const cases = [
    ['no token', { settings: { ...env, DISCORD_TOKEN: '' } }, /DISCORD_TOKEN is not set/, 0],
    ['a wrong token', { settings: { ...env, DISCORD_TOKEN: 'wrong' } }, /401/, 1],
    ['in no server', { discord: fakeDiscord({ guilds: [] }) }, /in no server/, 1],
    ['in two servers', { discord: fakeDiscord({ guilds: [{ id: '1', name: 'a' }, { id: '2', name: 'b' }] }) }, /set GUILD_ID/, 1],
    ['no forum', { discord: fakeDiscord({ channels: [] }) }, /no forum channel named tickets/, 2],
    ['a text channel named tickets', { discord: fakeDiscord({ channels: [{ id: '5', type: 0, name: 'tickets' }] }) }, /not a forum channel/, 2],
    [
      'no permission to post',
      { discord: fakeDiscord({ on: [['POST', /threads$/, { status: 403, body: { code: 50013, message: 'Missing Permissions' } }]] }) },
      /Missing Permissions/,
      3,
    ],
    [
      'a forum that requires a tag Raven does not have',
      { discord: fakeDiscord({ on: [['POST', /threads$/, { status: 400, body: { code: 40067, message: 'A tag is required to create a forum post in this channel' } }]] }) },
      /tag is required/,
      3,
    ],
  ]
  for (const [what, options, logged, asked] of cases) {
    console.error.mock.resetCalls()
    const { status, body, calls } = await send(ticket(), options)
    assert.equal(status, 503, what)
    assert.deepEqual(body, { error: 'not-set-up' }, what)
    assert.equal(calls.length, asked, `${what}: calls to Discord`)
    assert.match(String(console.error.mock.calls[0].arguments[0]), logged, what)
  }
})

test('when Discord cannot be reached or is busy, the hub is told so', async (t) => {
  t.mock.method(console, 'error', () => {})
  const down = await send(ticket(), { discord: fakeDiscord({ on: [['GET', /guilds$/, new TypeError('fetch failed')]] }) })
  assert.equal(down.status, 502)
  assert.deepEqual(down.body, { error: 'discord-unreachable' })

  const broken = await send(ticket(), { discord: fakeDiscord({ on: [['POST', /threads$/, { status: 502, body: '<html>' }]] }) })
  assert.deepEqual([broken.status, broken.body], [502, { error: 'discord-unreachable' }])

  const odd = await send(ticket(), { discord: fakeDiscord({ on: [['POST', /threads$/, { status: 400, body: { code: 50035, message: 'Invalid Form Body' } }]] }) })
  assert.deepEqual([odd.status, odd.body], [502, { error: 'discord-refused' }])

  // A short wait is waited out, once.
  let tries = 0
  const brief = fakeDiscord({
    on: [['POST', /threads$/, () => (tries++ === 0 ? { status: 429, body: { message: 'You are being rate limited.', retry_after: 1.2, global: false } } : undefined)]],
  })
  const waited = await send(ticket(), { discord: brief })
  assert.equal(waited.status, 200)
  assert.deepEqual(waited.slept, [1200])
  assert.equal(brief.calls.filter((c) => c.method === 'POST').length, 2)

  // A long one is not.
  const long = await send(ticket(), {
    discord: fakeDiscord({ on: [['POST', /threads$/, { status: 429, body: { message: 'You are being rate limited.', retry_after: 30.5 } }]] }),
  })
  assert.equal(long.status, 503)
  assert.deepEqual(long.body, { error: 'discord-busy' })
  assert.equal(long.response.headers.get('Retry-After'), '31')
  assert.deepEqual(long.slept, [])
})

test('the Worker logs that a ticket was posted, and none of what it says', async (t) => {
  t.mock.method(console, 'log', () => {})
  await send(ticket({ details: 'private words', contact: 'me@example.invalid' }))
  const logged = console.log.mock.calls.map((c) => c.arguments.join(' ')).join('\n')
  assert.match(logged, /ticket RS-0123YZ posted \(Problem, Project, 2 logs/)
  assert.ok(!logged.includes('private words') && !logged.includes('example.invalid'))
})
