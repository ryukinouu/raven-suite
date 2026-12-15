import { test } from 'node:test'
import assert from 'node:assert/strict'
import { NO_GAME, gameChoice, presenceLine } from './presence.ts'
import type { PresenceView } from './types.ts'

const view = (over: Partial<PresenceView> = {}): PresenceView => ({
  enabled: true,
  discord: 'connected',
  playing: true,
  found: null,
  chosen: null,
  games: [],
  ...over,
})

const harbor = { id: 'ULUS10391', title: 'Harbor Lights' }
const paper = { id: 'ULES01213', title: 'Paper Kingdoms' }

test('the line says which game Discord shows and where it came from', () => {
  assert.equal(
    presenceLine(view({ found: { ...harbor, app: 'project' } })),
    'Showing Harbor Lights, which Project found on the PSP.',
  )
  assert.equal(
    presenceLine(view({ found: { ...harbor, app: 'connect' }, chosen: paper })),
    'Showing Harbor Lights, which Connect found on the PSP.',
  )
  assert.equal(presenceLine(view({ chosen: paper })), 'Showing Paper Kingdoms, which you chose.')
  // A game found without a name leaves it to the one chosen by hand, as the core does.
  assert.equal(
    presenceLine(view({ found: { id: 'ULUS10391', title: null, app: 'project' }, chosen: paper })),
    'Showing Paper Kingdoms, which you chose.',
  )
  assert.equal(presenceLine(view()), 'Showing “Playing on the PSP”: no game was found.')
})

test('the line says why Discord shows nothing', () => {
  assert.equal(presenceLine(view({ enabled: false, chosen: paper })), 'Off: Discord is told nothing.')
  assert.equal(
    presenceLine(view({ playing: false, discord: 'unknown' })),
    'Nothing is shown now: neither Project nor Connect is open.',
  )
  assert.equal(
    presenceLine(view({ discord: 'not-found', chosen: paper })),
    'Discord was not found on this PC. It is told once it is running.',
  )
  // Not found matters only while there is something to tell.
  assert.equal(
    presenceLine(view({ discord: 'not-found', playing: false })),
    'Nothing is shown now: neither Project nor Connect is open.',
  )
})

test('the picker shows the chosen game, or no game', () => {
  assert.equal(gameChoice(view()), NO_GAME)
  assert.equal(gameChoice(view({ chosen: paper, games: [harbor, paper] })), 'ULES01213')
})
