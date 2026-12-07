import { test } from 'node:test'
import assert from 'node:assert/strict'
import { search } from './search.ts'
import { all } from './fixtures.ts'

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
  assert.equal(top('stories folder'), 'read:stories')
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
