// The "Get help" page's logic: the form, the ticket it becomes, and keeping the user's name and
// home folder out of it. HelpPage.svelte shows it; the core collects the logs and sends the
// ticket (src-tauri/src/support.rs), and Raven posts it for the team (raven-bot/).

import type { AppView, LogFile, SupportInfo, Ticket, Who } from './types.ts'

export type TicketApp = Ticket['app']
export type TicketKind = Ticket['kind']

/** The most each field may hold, in characters, and the most logs a ticket carries: what Raven
 *  takes (raven-bot/src/ticket.js). */
export const LIMITS = { summary: 120, details: 4000, contact: 200, logs: 9, request: 6 * 1024 * 1024 }

export const KINDS: { id: TicketKind; label: string; placeholder: string }[] = [
  {
    id: 'problem',
    label: 'Something is wrong',
    placeholder: 'What happened, and what did you expect? What were you doing just before?',
  },
  { id: 'question', label: 'A question', placeholder: 'Ask away. The more we know, the better the answer.' },
  {
    id: 'supporter',
    label: 'Raven Suite Pro',
    placeholder: 'What is it about Pro? Your licence key is never sent, so you do not need to give it.',
  },
  { id: 'idea', label: 'An idea', placeholder: 'What would you like Raven Suite or an app to do?' },
]

/** The apps a ticket can be about, as Raven knows them. */
const KNOWN: TicketApp[] = ['project', 'read', 'connect', 'manage', 'calibrate', 'control']

/** The ticket's app for an app of the catalog: one Raven knows, or "something else". No app:
 *  Raven Suite itself. */
export function ticketApp(id?: string | null): TicketApp {
  if (!id) return 'hub'
  return (KNOWN as string[]).includes(id) ? (id as TicketApp) : 'other'
}

/** The choices for "What is it about?": Raven Suite, the apps of the catalog, something else. */
export function appChoices(apps: AppView[]): { id: TicketApp; label: string }[] {
  const known = apps.filter((a) => ticketApp(a.id) !== 'other').map((a) => ({ id: ticketApp(a.id), label: a.name }))
  return [{ id: 'hub', label: 'Raven Suite' }, ...known, { id: 'other', label: 'Something else' }]
}

/** What the form holds. `skipped`: the logs the user unticked. */
export interface HelpForm {
  app: TicketApp
  kind: TicketKind
  summary: string
  details: string
  contact: string
  skipped: string[]
}

export function newForm(app?: string | null): HelpForm {
  return { app: ticketApp(app), kind: 'problem', summary: '', details: '', contact: '', skipped: [] }
}

/** Whether anything has been typed. */
export const typedIn = (form: HelpForm) => !!(form.summary.trim() || form.details.trim() || form.contact.trim())

/** Characters as Raven counts them: emoji count once. */
export const characters = (text: string) => [...text].length

/** One line: no line breaks, tabs or other control characters. */
const oneLine = (text: string) => text.replace(/[\u0000-\u001f\u007f\u2028\u2029]+/g, ' ').trim()
/** Several lines: no control characters but line breaks and tabs. */
const lines = (text: string) => text.replace(/\r\n?/g, '\n').replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/g, '').trim()

/** What stops the form from being sent, in words, or null. */
export function problem(form: HelpForm, info?: SupportInfo | null): string | null {
  if (!oneLine(form.summary)) return 'Write a line that sums it up.'
  if (characters(oneLine(form.summary)) > LIMITS.summary) return `The summary can be at most ${LIMITS.summary} characters.`
  if (characters(lines(form.details)) > LIMITS.details) return `The details can be at most ${LIMITS.details} characters.`
  if (characters(oneLine(form.contact)) > LIMITS.contact) return `How to reach you can be at most ${LIMITS.contact} characters.`
  if (info && ticketSize(ticketBody(form, info)) > LIMITS.request) return 'The ticket is too big to send. Untick a log or two.'
  return null
}

/** The logs that go with the ticket: those not unticked, at most LIMITS.logs. */
export function included(form: HelpForm, logs: LogFile[]): LogFile[] {
  return logs.filter((log) => !form.skipped.includes(log.id)).slice(0, LIMITS.logs)
}

/** Ticks or unticks one log. */
export function toggle(form: HelpForm, id: string) {
  form.skipped = form.skipped.includes(id) ? form.skipped.filter((s) => s !== id) : [...form.skipped, id]
}

/** The ticket as it is sent: what was typed, and the system and logs with the user's name and
 *  home folder replaced. */
export function ticketBody(form: HelpForm, info: SupportInfo): Ticket {
  const who = info.who
  return {
    app: form.app,
    kind: form.kind,
    summary: oneLine(form.summary),
    details: lines(form.details),
    contact: oneLine(form.contact),
    system: {
      hub: info.hub,
      os: redact(info.os, who),
      apps: info.apps.map((a) => ({ name: redact(a.name, who), version: redact(a.version, who) })),
    },
    logs: included(form, info.logs).map((log) => ({ name: redact(log.name, who), text: redact(log.text, who) })),
  }
}

/** The ticket's size as sent, in bytes. */
export const ticketSize = (ticket: Ticket) => new TextEncoder().encode(JSON.stringify(ticket)).length

const APP_LABELS: Record<TicketApp, string> = {
  hub: 'Raven Suite',
  project: 'Project',
  read: 'Read',
  connect: 'Connect',
  manage: 'Manage',
  calibrate: 'Recalibrate',
  control: 'Control',
  other: 'Something else',
}

/** Everything a ticket says, as text to read: what "See what will be sent" shows. */
export function preview(ticket: Ticket): string {
  const kind = KINDS.find((k) => k.id === ticket.kind)?.label ?? ticket.kind
  const apps = ticket.system.apps.map((a) => `${a.name} ${a.version}`.trim()).join(', ')
  const out = [
    `About: ${APP_LABELS[ticket.app]}`,
    `Kind: ${kind}`,
    `Summary: ${ticket.summary}`,
    `How to reach you: ${ticket.contact || '(not given)'}`,
    '',
    'Details:',
    ticket.details || '(none)',
    '',
    `Raven Suite ${ticket.system.hub}`,
    `System: ${ticket.system.os}`,
    `Apps installed: ${apps || 'none'}`,
  ]
  if (ticket.logs.length === 0) out.push('', 'No logs.')
  for (const log of ticket.logs) out.push('', `──── ${log.name} ────`, log.text.replace(/\n$/, ''))
  return out.join('\n')
}

// ---- keeping the user's name out ----------------------------------------------------------------

/** What the replacements put in, which later passes leave alone. */
const MARKS = /(PSPC-<join code>|<licence key>|<home>|<user>)/
const outsideMarks = (text: string, change: (part: string) => string) =>
  text
    .split(MARKS)
    .map((part, i) => (i % 2 ? part : change(part)))
    .join('')
const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
const NOT_BEFORE_WORD = '(?<![\\p{L}\\p{N}])'
const NOT_AFTER_WORD = '(?![\\p{L}\\p{N}])'

/**
 * Text with the user's home folder replaced by `<home>` and their user name by `<user>`, and
 * with any licence key (`<licence key>`) and PSP-Connect join code (`PSPC-<join code>`, which
 * lets anyone into the room) taken out. Case does not matter; the home folder counts with
 * either slash and with doubled backslashes (as JSON writes it); the user name counts as a
 * whole word only, and not at all if it is a single character. Doing it twice changes nothing.
 * The core does the same again before it sends (src-tauri/src/support.rs); both are tested
 * with redaction-cases.json.
 */
export function redact(text: string, who: Who): string {
  // Join codes and keys first: a user name could be part of them.
  let out = outsideMarks(text, (part) => part.replace(/PSPC-[0-9a-z]+(?:-[0-9a-z]+)*/gi, 'PSPC-<join code>'))
  const key = new RegExp(`${NOT_BEFORE_WORD}[0-9a-f]{8}(?:-[0-9a-f]{8}){3}${NOT_AFTER_WORD}`, 'giu')
  out = outsideMarks(out, (part) => part.replace(key, '<licence key>'))
  const home = who.home?.replace(/[\\/]+$/, '')
  if (home && characters(home) > 1) {
    const forms = [...new Set([home, home.replaceAll('\\', '/'), home.replaceAll('/', '\\'), home.replaceAll('\\', '\\\\')])]
    forms.sort((a, b) => b.length - a.length || (a < b ? -1 : a > b ? 1 : 0))
    for (const form of forms) {
      const pattern = new RegExp(escape(form) + NOT_AFTER_WORD, 'giu')
      out = outsideMarks(out, (part) => part.replace(pattern, '<home>'))
    }
  }
  const user = who.user?.trim()
  if (user && characters(user) > 1) {
    const pattern = new RegExp(NOT_BEFORE_WORD + escape(user) + NOT_AFTER_WORD, 'giu')
    out = outsideMarks(out, (part) => part.replace(pattern, '<user>'))
  }
  return out
}
