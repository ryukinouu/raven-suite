import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import {
  KINDS,
  LIMITS,
  appChoices,
  characters,
  included,
  newForm,
  preview,
  problem,
  redact,
  ticketApp,
  ticketBody,
  ticketSize,
  toggle,
  typedIn,
} from './support.ts'
import { searchCommands } from './search.ts'
import { COMMANDS } from './commands.ts'
import { all, appView } from './fixtures.ts'
import type { LogFile, SupportInfo, Who } from './types.ts'

const cases: { who: Who; text: string; redacted: string }[] = JSON.parse(
  readFileSync(new URL('./redaction-cases.json', import.meta.url), 'utf8'),
)

const log = (over: Partial<LogFile> & Pick<LogFile, 'id' | 'name'>): LogFile => ({
  app: 'project',
  path: 'C:\\Users\\Alex\\AppData\\Roaming\\PSP-Projector\\log.txt',
  size: 40,
  text: 'started\n',
  cut: 0,
  ...over,
})

/** What the core gives the page on a PC whose user is Alex. */
const info: SupportInfo = {
  hub: '0.4.0',
  os: 'Windows 11 Home 24H2 (build 26100.2605), x86_64',
  apps: [
    { name: 'PSP-Projector', version: 'v0.2.0' },
    { name: 'PSP-Connect', version: 'v0.1.0' },
  ],
  logs: [
    log({
      id: 'project/PSP-Projector log.txt',
      name: 'PSP-Projector log.txt',
      text: 'Screenshots go to C:\\Users\\Alex\\Pictures\\PSP-Projector\n',
    }),
    log({
      id: 'connect/PSP-Connect.log',
      name: 'PSP-Connect.log',
      app: 'connect',
      text: 'Log: c:\\users\\alex\\AppData\\Local\\PSP-Connect\\PSP-Connect.log\nJoin code: PSPC-ABCDE-FGHJK\nalex is hosting\n',
    }),
  ],
  who: { user: 'Alex', home: 'C:\\Users\\Alex' },
}

test('the redaction cases the core is tested with too', () => {
  assert.ok(cases.length >= 10)
  for (const { who, text, redacted } of cases) {
    assert.equal(redact(text, who), redacted, text)
    assert.equal(redact(redacted, who), redacted, `twice changes nothing: ${redacted}`)
  }
})

test("a user name that is part of the placeholders' words does not break them", () => {
  for (const user of ['home', 'user', 'licence', 'key', 'join', 'code', 'PSPC']) {
    const who = { user, home: `/home/${user}` }
    const once = redact(`/home/${user}/x ${user} 38b1460a-0ffde22e-ae7e5b5a-2f13b0f7 PSPC-AAAAA`, who)
    assert.equal(once, '<home>/x <user> <licence key> PSPC-<join code>', user)
    assert.equal(redact(once, who), once, user)
  }
})

test('a ticket from the form: what was typed, the system, and the ticked logs, without the user', () => {
  const form = { ...newForm('connect'), summary: '  It does not connect\t', details: 'Line one\r\nLine two\u0007\n\n', contact: ' someone on Discord ' }
  const ticket = ticketBody(form, info)
  assert.deepEqual(ticket, {
    app: 'connect',
    kind: 'problem',
    summary: 'It does not connect',
    details: 'Line one\nLine two',
    contact: 'someone on Discord',
    system: {
      hub: '0.4.0',
      os: 'Windows 11 Home 24H2 (build 26100.2605), x86_64',
      apps: [
        { name: 'PSP-Projector', version: 'v0.2.0' },
        { name: 'PSP-Connect', version: 'v0.1.0' },
      ],
    },
    logs: [
      { name: 'PSP-Projector log.txt', text: 'Screenshots go to <home>\\Pictures\\PSP-Projector\n' },
      {
        name: 'PSP-Connect.log',
        text: 'Log: <home>\\AppData\\Local\\PSP-Connect\\PSP-Connect.log\nJoin code: PSPC-<join code>\n<user> is hosting\n',
      },
    ],
  })
  const sent = JSON.stringify(ticket)
  assert.ok(!/alex/i.test(sent.replace('It does not connect', '')), 'no trace of the user')
})

test('logs are ticked until unticked, one by one, and at most nine go', () => {
  const form = newForm()
  assert.deepEqual(included(form, info.logs).map((l) => l.name), ['PSP-Projector log.txt', 'PSP-Connect.log'])
  toggle(form, 'project/PSP-Projector log.txt')
  assert.deepEqual(included(form, info.logs).map((l) => l.name), ['PSP-Connect.log'])
  assert.deepEqual(ticketBody({ ...form, summary: 'x' }, info).logs.map((l) => l.name), ['PSP-Connect.log'])
  toggle(form, 'project/PSP-Projector log.txt')
  assert.equal(included(form, info.logs).length, 2)
  const many = Array.from({ length: 12 }, (_, i) => log({ id: `x/${i}`, name: `log ${i}` }))
  assert.equal(included(form, many).length, LIMITS.logs)
})

test('the form says what keeps it from being sent', () => {
  const form = newForm()
  assert.equal(problem(form), 'Write a line that sums it up.')
  assert.equal(problem({ ...form, summary: '   ' }), 'Write a line that sums it up.')
  assert.equal(problem({ ...form, summary: 'Fine' }), null)
  assert.equal(problem({ ...form, summary: '😀'.repeat(120) }), null, 'emoji count once')
  assert.equal(problem({ ...form, summary: 'x'.repeat(121) }), 'The summary can be at most 120 characters.')
  assert.equal(problem({ ...form, summary: 'x', details: 'd'.repeat(4001) }), 'The details can be at most 4000 characters.')
  assert.equal(problem({ ...form, summary: 'x', contact: 'c'.repeat(201) }), 'How to reach you can be at most 200 characters.')
  const huge = { ...info, logs: [log({ id: 'a', name: 'a', text: 'x'.repeat(LIMITS.request) })] }
  assert.equal(problem({ ...form, summary: 'x' }, huge), 'The ticket is too big to send. Untick a log or two.')
  assert.equal(problem({ ...form, summary: 'x', skipped: ['a'] }, huge), null)
  assert.equal(characters('😀a'), 2)
})

test('a new form: a problem with Raven Suite, or with the app whose page it came from', () => {
  assert.deepEqual(newForm(), { app: 'hub', kind: 'problem', summary: '', details: '', contact: '', skipped: [] })
  assert.equal(newForm('project').app, 'project')
  assert.equal(newForm('read').app, 'read')
  assert.equal(newForm('some-new-app').app, 'other', 'an app Raven does not know yet')
  assert.equal(ticketApp(null), 'hub')
  assert.equal(typedIn(newForm()), false)
  assert.equal(typedIn({ ...newForm(), details: 'x' }), true)
})

test('"What is it about?" offers Raven Suite, the apps and something else', () => {
  const apps = [...all, appView({ id: 'manage', name: 'Manage' }), appView({ id: 'future', name: 'Future' })]
  assert.deepEqual(appChoices(apps), [
    { id: 'hub', label: 'Raven Suite' },
    { id: 'project', label: 'Project' },
    { id: 'read', label: 'Read' },
    { id: 'connect', label: 'Connect' },
    { id: 'manage', label: 'Manage' },
    { id: 'other', label: 'Something else' },
  ])
  assert.deepEqual(KINDS.map((k) => k.id), ['problem', 'question', 'supporter', 'idea'])
})

test('"See what will be sent" shows all of the ticket', () => {
  const ticket = ticketBody({ ...newForm('project'), summary: 'Freezes', details: 'After a minute.' }, info)
  const text = preview(ticket)
  assert.equal(
    text,
    [
      'About: Project',
      'Kind: Something is wrong',
      'Summary: Freezes',
      'How to reach you: (not given)',
      '',
      'Details:',
      'After a minute.',
      '',
      'Raven Suite 0.4.0',
      'System: Windows 11 Home 24H2 (build 26100.2605), x86_64',
      'Apps installed: PSP-Projector v0.2.0, PSP-Connect v0.1.0',
      '',
      '──── PSP-Projector log.txt ────',
      'Screenshots go to <home>\\Pictures\\PSP-Projector',
      '',
      '──── PSP-Connect.log ────',
      'Log: <home>\\AppData\\Local\\PSP-Connect\\PSP-Connect.log',
      'Join code: PSPC-<join code>',
      '<user> is hosting',
    ].join('\n'),
  )
  for (const l of ticket.logs) assert.ok(text.includes(l.text.trimEnd()))
  assert.match(preview({ ...ticket, logs: [] }), /\nNo logs\.$/)
  assert.ok(ticketSize(ticket) > JSON.stringify(ticket).length - 1)
})

test('Get help is found by the words people use for it', () => {
  const top = (q: string) => searchCommands(COMMANDS, q)[0]?.command.id
  for (const word of ['help', 'ticket', 'report', 'bug', 'problem', 'contact', 'discord', 'get help', 'report a bug']) {
    assert.equal(top(word), 'help', word)
  }
  // "support" also means supporting the project: both are offered, Pro first as before.
  const support = searchCommands(COMMANDS, 'support').map((h) => h.command.id)
  assert.deepEqual(support.slice(0, 2), ['pro', 'help'])
})
