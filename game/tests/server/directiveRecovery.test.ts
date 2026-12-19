import test from 'node:test'
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { archiveStep } from '../../server/boardStorage.ts'
import type { Match } from '../../server/model.ts'
import { deal, restorePosition } from '../../server/recording.ts'

test('Adam can resume a directive decision before the scenario places ice and a root card', () => {
  const table: Match = {
    id: 'opening',
    title: 'Directives',
    seed: 'adam',
    version: 'test',
    at: 0,
    head: 0,
    revision: 0,
    branch: 0,
    shares: [],
    votes: [],
    memory: {},
    seats: {
      corp: {
        owner: 'c',
        name: 'Corp',
        ready: true,
        deck: { ...decks['starter-corp'], cards: { eli_1_0: 20, red_herrings: 1 } },
      },
      runner: {
        owner: 'r',
        name: 'Runner',
        ready: true,
        deck: { ...decks['starter-runner'], identity: 'adam_compulsive_hacker' },
      },
    },
    setup: { servers: [{ id: 'hq', ice: ['eli_1_0'], root: ['red_herrings'] }] },
  }
  const game = deal(table)
  const { base } = archiveStep({ frame: game.frame(false), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const restored = restorePosition(base, table)
  for (const g of [game, restored]) {
    const action = g.project('runner').actions.find(a => a.id === 'find_the_truth')!
    g.apply('runner', action.key)
    const hq = g.servers.find(site => site.id === 'hq')!
    assert.deepEqual(
      hq.ice.map(p => p.id),
      ['eli_1_0'],
    )
    assert.deepEqual(
      hq.root.map(p => p.id),
      ['red_herrings'],
    )
  }
  assert.deepEqual(game.project('runner'), restored.project('runner'))
})
