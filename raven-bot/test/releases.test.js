// Release posts: GitHub's notices, which releases are posted, the post itself, and what the notes
// are condensed to.

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { createHmac } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { handle } from '../src/service.js'
import { APPS } from '../src/ticket.js'
import { COLOURS, POST, condense, shorten } from '../src/releases.js'
import { GUILD, TOKEN, UPDATES_ID, fakeDiscord } from './fake-discord.js'

const SECRET = 'secret-of-the-tests'
const env = { DISCORD_TOKEN: TOKEN, GITHUB_WEBHOOK_SECRET: SECRET }

const CONNECT_NOTES = `Friends and invites: see which friends are online and what they play, and invite them into your game with one click. With no server in between.

## What's new

- **Friends.** The new Friends page (the people button at the top right) gives your PC a friend code once you switch friends on with a name. Friends add each other: send your code to a friend and add theirs.
- **Invites in one click.** While you host, **Invite** next to a friend sends them your game.

## Download

| File | What it is |
|---|---|
| **\`PSP-Connect.exe\`** | The Windows app. |

## SHA-256

\`\`\`
7022e20216d0e769becbccb325b68075f67d7246a2fe6021bfcd0024c26f1b49  PSP-Connect.exe
\`\`\`
`

/** GitHub's notice of a release, as it sends it. */
function notice(over = {}, { action = 'published', repository = 'ryukinouu/raven-suite-releases' } = {}) {
  const tag = over.tag_name ?? 'connect-v0.4.0'
  return {
    action,
    release: {
      tag_name: tag,
      name: 'PSP-Connect 0.4.0',
      body: CONNECT_NOTES,
      draft: false,
      prerelease: false,
      html_url: `https://github.com/${repository}/releases/tag/${tag}`,
      published_at: '2026-12-10T05:25:26Z',
      ...over,
    },
    repository: { full_name: repository },
  }
}

/** Sends a notice to Raven as GitHub does: signed, with its event's name. */
async function deliver(payload, { event = 'release', discord = fakeDiscord(), settings = env, sign = SECRET, cache = new Map() } = {}) {
  const body = typeof payload === 'string' ? payload : JSON.stringify(payload)
  const headers = { 'Content-Type': 'application/json', 'X-GitHub-Event': event }
  if (sign) headers['X-Hub-Signature-256'] = `sha256=${createHmac('sha256', sign).update(body).digest('hex')}`
  const response = await handle(new Request('https://support.test/v1/github', { method: 'POST', headers, body }), settings, {
    fetch: discord.fetch,
    cache,
  })
  return { status: response.status, body: await response.json(), discord, calls: discord.calls.map((c) => `${c.method} ${c.path}`) }
}

/** Runs `fn` with console.log, .warn and .error kept instead of shown. */
async function quietly(fn) {
  const said = []
  const saved = [console.log, console.warn, console.error]
  console.log = console.warn = console.error = (...args) => said.push(args.join(' '))
  try {
    return { result: await fn(), said }
  } finally {
    ;[console.log, console.warn, console.error] = saved
  }
}

test("a published app release is posted in the updates channel, in the app's colour, and published to following servers", async () => {
  const { result, said } = await quietly(() => deliver(notice()))
  const { status, body, calls, discord } = result
  assert.equal(status, 200)
  assert.deepEqual(body, { posted: 'PSP-Connect 0.4.0', channel: '📢・updates' })
  assert.deepEqual(said, ['Raven: PSP-Connect 0.4.0 posted in #📢・updates'])
  assert.deepEqual(calls, [
    'GET /users/@me/guilds',
    `GET /guilds/${GUILD}/channels`,
    'GET /users/@me',
    `GET /channels/${UPDATES_ID}/messages`,
    `POST /channels/${UPDATES_ID}/messages`,
    `POST /channels/${UPDATES_ID}/messages/1000000000000000600/crosspost`,
  ])
  const sent = JSON.parse(discord.calls[4].body)
  assert.deepEqual(sent.allowed_mentions, { parse: [] })
  assert.equal(sent.content, undefined, 'the embed alone')
  assert.deepEqual(sent.embeds, [
    {
      title: 'PSP-Connect 0.4.0',
      url: 'https://github.com/ryukinouu/raven-suite-releases/releases/tag/connect-v0.4.0',
      color: 0xa78bfa,
      description: [
        'Friends and invites: see which friends are online and what they play, and invite them into your game with one click. With no server in between.',
        '',
        '- **Friends.** The new Friends page (the people button at the top right) gives your PC a friend code once you switch friends on with a name.',
        '- **Invites in one click.** While you host, **Invite** next to a friend sends them your game.',
      ].join('\n'),
      footer: { text: 'Connect' },
      timestamp: '2026-12-10T05:25:26.000Z',
    },
  ])
})

test("the hub's own release, in its violet", async () => {
  const hub = notice(
    {
      tag_name: 'v0.5.1',
      name: 'Raven Suite 0.5.1',
      body: 'Pro is $5 or more.\n\n- Raven Suite Pro is now a one-time payment of $5 or more (it was $10 or more), and\n  the Pro page says so.\n\nThe Windows installer is not code-signed yet.\n',
    },
    { repository: 'ryukinouu/raven-suite' },
  )
  const { result } = await quietly(() => deliver(hub))
  const [embed] = JSON.parse(result.discord.calls.find((c) => c.method === 'POST').body).embeds
  assert.equal(embed.title, 'Raven Suite 0.5.1')
  assert.equal(embed.color, 0x8b7cf6)
  assert.equal(embed.url, 'https://github.com/ryukinouu/raven-suite/releases/tag/v0.5.1')
  assert.equal(embed.description, 'Pro is $5 or more.\n\n- Raven Suite Pro is now a one-time payment of $5 or more (it was $10 or more), and the Pro page says so.')
  assert.equal(embed.footer, undefined, 'the title names it already; the time it was published stays')
  assert.equal(embed.timestamp, '2026-12-10T05:25:26.000Z')
})

test('a release Raven has posted already is not posted again (GitHub may send a notice twice)', async () => {
  const discord = fakeDiscord()
  const cache = new Map()
  await quietly(() => deliver(notice(), { discord, cache }))
  const { result, said } = await quietly(() => deliver(notice(), { discord, cache }))
  assert.equal(result.status, 200)
  assert.deepEqual(result.body, { skipped: 'PSP-Connect 0.4.0 is posted already' })
  assert.equal(discord.calls.filter((c) => c.method === 'POST' && /\/messages$/.test(c.path)).length, 1)
  assert.deepEqual(said, ['Raven: PSP-Connect 0.4.0 is posted already'])

  // A link to it posted by someone else does not count.
  const other = fakeDiscord()
  other.state.messages[UPDATES_ID] = [{ id: '5', author: { id: '42', bot: false }, embeds: [{ url: notice().release.html_url }] }]
  assert.ok('posted' in (await quietly(() => deliver(notice(), { discord: other }))).result.body)
})

test('pre-releases, drafts, other actions, other events and other repositories are not posted', async () => {
  const cases = [
    [notice({ tag_name: 'read-latest', name: 'PSP-Journal latest build', prerelease: true }), 'read-latest is a pre-release'],
    [notice({ draft: true }), 'connect-v0.4.0 is a draft'],
    [notice({}, { action: 'created' }), 'connect-v0.4.0 was created, not published'],
    [notice({}, { action: 'released' }), 'connect-v0.4.0 was released, not published'],
    [notice({}, { repository: 'someone/else' }), 'someone/else is not one whose releases are posted'],
    [notice({ tag_name: 'nightly' }), 'nightly is not a version tag'],
    [notice({ tag_name: 'connect-v0.4.0' }, { repository: 'ryukinouu/raven-suite' }), 'connect-v0.4.0 is not a version tag'],
  ]
  for (const [payload, why] of cases) {
    const { status, body, calls } = await deliver(payload)
    assert.equal(status, 200, why)
    assert.deepEqual(body, { skipped: why })
    assert.deepEqual(calls, [], 'Discord is not asked')
  }
  const push = await deliver({ ref: 'refs/heads/main' }, { event: 'push' })
  assert.deepEqual(push.body, { skipped: 'not a release notice (push)' })
  const ping = await deliver({ zen: 'Keep it logically awesome.', hook_id: 1 }, { event: 'ping' })
  assert.equal(ping.status, 200)
  assert.deepEqual(ping.body, { ok: true })
})

test('a notice without the right signature is refused, and Discord is not asked', async () => {
  for (const sign of [null, 'another-secret']) {
    const { status, body, calls } = await deliver(notice(), { sign })
    assert.equal(status, 401)
    assert.deepEqual(body, { error: 'bad-signature' })
    assert.deepEqual(calls, [])
  }
  // Signed, but changed on the way.
  const discord = fakeDiscord()
  const text = JSON.stringify(notice())
  const signature = `sha256=${createHmac('sha256', SECRET).update(text).digest('hex')}`
  const changed = text.replace('PSP-Connect 0.4.0', 'PSP-Connect 9.9.9')
  const response = await handle(
    new Request('https://support.test/v1/github', { method: 'POST', headers: { 'X-GitHub-Event': 'release', 'X-Hub-Signature-256': signature }, body: changed }),
    env,
    { fetch: discord.fetch },
  )
  assert.equal(response.status, 401)
  assert.equal(discord.calls.length, 0)

  // Without the secret set, nothing is taken.
  const { result } = await quietly(() => deliver(notice(), { settings: { DISCORD_TOKEN: TOKEN } }))
  assert.equal(result.status, 503)
  assert.deepEqual(result.body, { error: 'not-set-up' })

  const big = await deliver('x'.repeat(POST.delivery + 1))
  assert.equal(big.status, 413)
  const broken = await deliver('{"action":')
  assert.equal(broken.status, 400)
})

test('no updates channel, or Discord refusing, is an error GitHub keeps with the delivery', async () => {
  const none = fakeDiscord()
  none.state.channels.pop()
  let { result, said } = await quietly(() => deliver(notice(), { discord: none }))
  assert.equal(result.status, 503)
  assert.deepEqual(result.body, { error: 'not-set-up' })
  assert.match(said.join('\n'), /PSP-Connect 0\.4\.0 was not posted: There is no text or announcement channel named updates/)

  const refusing = fakeDiscord({ on: [['POST', /\/messages$/, { status: 403, body: { message: 'Missing Permissions', code: 50013 } }]] })
  ;({ result } = await quietly(() => deliver(notice(), { discord: refusing })))
  assert.equal(result.status, 503)

  // Without Read Message History it cannot look for an earlier post, and posts all the same.
  const blind = fakeDiscord({ on: [['GET', /\/messages\?/, { status: 403, body: { message: 'Missing Access', code: 50001 } }]] })
  ;({ result, said } = await quietly(() => deliver(notice(), { discord: blind })))
  assert.equal(result.status, 200)
  assert.match(said.join('\n'), /cannot read #📢・updates's history/)

  // A plain text channel: posted, not published.
  const plain = fakeDiscord()
  plain.state.channels.at(-1).type = 0
  ;({ result } = await quietly(() => deliver(notice(), { discord: plain })))
  assert.equal(result.status, 200)
  assert.ok(!result.calls.some((c) => c.endsWith('/crosspost')))
})

test('the notes are condensed to their opening lines and changes', () => {
  // Bullets wrapped over lines, a nested list, a second paragraph and other sections.
  const notes = [
    'Get help, and two new apps.',
    '',
    '- Get help (in the sidebar): ask a question, report a problem or share an idea. It goes to',
    '  the Discord server.',
    '  - a detail of it',
    '- Two new apps.',
    '',
    'The Windows installer is not code-signed yet.',
    '',
    '## Known issues',
    '',
    '- Not a change.',
  ].join('\n')
  assert.deepEqual(condense(notes), {
    lead: 'Get help, and two new apps.',
    items: ['Get help (in the sidebar): ask a question, report a problem or share an idea. It goes to the Discord server.', 'Two new apps.'],
    more: 0,
  })

  // A first paragraph that lists files is no summary; notes that start with a heading have none.
  const files = 'PSP-Journal.exe is the downloader for Windows, and PSP-Journal-linux-x86_64 the one for Linux (make it executable first: chmod +x PSP-Journal-linux-x86_64), and here is a great deal more about each of the files that come with this release, what each of them is for and how to put them on the memory stick by hand when the downloader cannot.'
  assert.deepEqual(condense(files), { lead: '', items: [], more: 0 })
  assert.deepEqual(condense(`## Download\n\n${files}`), { lead: '', items: [], more: 0 })
  assert.deepEqual(condense(''), { lead: '', items: [], more: 0 })

  // At most POST.items changes; the rest are counted, and said in the post.
  const many = Array.from({ length: POST.items + 2 }, (_, i) => `- Change ${i + 1}.`).join('\n')
  assert.deepEqual(condense(`## What's new\n\n${many}`), { lead: '', items: Array.from({ length: POST.items }, (_, i) => `Change ${i + 1}.`), more: 2 })
})

test('a long change keeps its first sentences, or is cut between words with its markup whole', () => {
  const max = 100
  assert.equal(shorten('**Friends.** A short one. And a second sentence that goes on for long enough, and longer, to pass the limit.', max), '**Friends.** A short one.')
  // A bold title is not enough: the cut goes into the sentence after it.
  const cut = shorten('**Upscaled picture** (Pro). The picture is enlarged with AMD FidelityFX Super Resolution 1: edges come out finer than with *Smooth*, without the blocks.', max)
  assert.match(cut, /^\*\*Upscaled picture\*\* \(Pro\)\. The picture is enlarged .*…$/)
  assert.ok(cut.length <= max)
  for (const text of [
    'Uses `a very long piece of code that should never be cut in the middle because it would break` and more words after it.',
    'See [the release notes of this version, which are long](https://github.com/ryukinouu/raven-suite-releases/releases) for more.',
    'Some words, then *an italic part that runs on for quite a while past the limit of the cut* and more.',
  ]) {
    const short = shorten(text, max)
    assert.ok(short.length <= max, short)
    assert.equal((short.match(/`/g) ?? []).length % 2, 0, short)
    assert.equal((short.match(/\*/g) ?? []).length % 2, 0, short)
    assert.ok(!/\[[^\]]*$|\]\([^)]*$/.test(short), short)
  }
  assert.equal(shorten('Fits.', max), 'Fits.')
})

test("each app's colour is its accent in the catalog, and every catalog app has one", () => {
  const catalog = JSON.parse(readFileSync(new URL('../../catalog/apps.json', import.meta.url), 'utf8'))
  for (const app of catalog.apps) {
    assert.equal(COLOURS[app.id], parseInt(app.accent.slice(1), 16), app.id)
    assert.ok(APPS[app.id], `${app.id} is one of Raven's apps`)
  }
  assert.deepEqual(Object.keys(COLOURS).sort(), ['hub', ...catalog.apps.map((a) => a.id)].sort())
})
