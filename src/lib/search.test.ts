import { test } from 'node:test'
import assert from 'node:assert/strict'
import { search, searchAll, searchCommands, suggestions } from './search.ts'
import { COMMANDS } from './commands.ts'
import { all, connect, project, read } from './fixtures.ts'

const top = (q: string) => {
  const h = search(all, q)[0]
  return h ? `${h.app.id}${h.action ? `:${h.action.id}` : ''}` : null
}

test('names, products and keywords find apps', () => {
  assert.equal(top('proj'), 'project')
  assert.equal(top('PSP-Proj'), 'project')
  assert.equal(top('ao3'), 'read')
  assert.equal(top('fanfic'), 'read')
  assert.equal(top('multiplayer'), 'connect')
  assert.equal(top('Connect'), 'connect')
})

test('action words find actions, with or without the app name', () => {
  assert.equal(top('demo'), 'project:demo')
  assert.equal(top('project demo'), 'project:demo')
  assert.equal(top('project log'), 'project:log')
  assert.equal(top('screenshot'), 'project:screenshots')
  assert.equal(top('settings folder'), 'read:data')
})

test('naming an app does not list all its actions above it', () => {
  const hits = search(all, 'project')
  assert.equal(hits[0].action, undefined)
  assert.equal(hits[0].app.id, 'project')
  assert.equal(hits.length, 1)
})

test('every word has to match; empty finds nothing', () => {
  assert.deepEqual(search(all, 'project fanfic'), [])
  assert.deepEqual(search(all, 'zzz'), [])
  assert.deepEqual(search(all, '   '), [])
})

test('accents and case are ignored', () => {
  assert.equal(top('RÉAD'), 'read')
})

test('hub commands are found by their names and keywords', () => {
  const top = (q: string) => searchCommands(COMMANDS, q)[0]?.command.id
  assert.equal(top('set'), 'settings')
  assert.equal(top('hotkey'), 'settings')
  assert.equal(top('update'), 'check')
  assert.equal(top('upscaling'), 'pro')
  assert.equal(top('support'), 'pro')
  assert.equal(top('donate'), 'pro')
  assert.equal(top('check updates'), 'check')
  assert.equal(top('start menu'), 'settings')
  assert.equal(top('theme'), 'settings')
  assert.equal(top('font'), 'settings')
  // Discord is where tickets go and where the game on the PSP shows: both are found.
  assert.deepEqual(searchCommands(COMMANDS, 'discord').map((h) => h.command.id).sort(), ['help', 'settings'])
  assert.equal(top('rich presence'), 'settings')
  assert.equal(top('settings zebra'), undefined)
  assert.equal(top('zebra'), undefined)
  assert.deepEqual(searchCommands(COMMANDS, '  '), [])
})

test('apps and commands rank together', () => {
  const results = searchAll(all, COMMANDS, 'pro')
  assert.ok(results[0].kind === 'app' && results[0].app.id === 'project')
  assert.ok(results.some((r) => r.kind === 'command' && r.command.id === 'pro'))
  const settings = searchAll(all, COMMANDS, 'settings')
  assert.ok(settings[0].kind === 'command' && settings[0].command.id === 'settings')
})

test('before typing: running apps, installed apps, the rest, then the commands', () => {
  const apps = [project, { ...read, installState: 'installed' as const, running: true }, connect]
  const offered = suggestions(apps, COMMANDS)
  const ids = offered.map((r) => (r.kind === 'app' ? r.app.id : r.command.id))
  assert.deepEqual(ids, ['read', 'project', 'connect', 'home', 'check', 'pro', 'help', 'settings'])
})
