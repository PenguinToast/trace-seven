import assert from 'node:assert/strict'
import test from 'node:test'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Puzzle } from '../../puzzles/types.ts'
import { archiveStep } from '../../server/boardStorage.ts'
import type { Match } from '../../server/model.ts'
import { deal, restoreGame } from '../../server/recording.ts'
import { proposal, verifyHead } from './verifyPosition.ts'

function encounter(pool: 8 | 9) {
  const base = findPuzzle('pressure-test')!
  const puzzle: Puzzle & { replay: true } = {
    ...base, replay: true, solutionPool: pool, solutionVersion: 10, clicks: 4,
    runner: { ...base.runner, credits: 2 },
    rig: [{ id: 'revolver', counters: { power: 3 } }, { id: 'ghost_runner', counters: { credit: 1 } }],
    servers: [{ id: 'hq', ice: ['rototurret'], root: [{ id: 'midway_station_grid', rezzed: true }] }],
  }
  const decks = puzzleDecks(puzzle)
  const m: Match = {
    id: 'fixture', title: 'Test', seed: 'fixture', version: 'old', at: 0, puzzle: puzzle.id, cardPoolVersion: pool,
    head: 2, revision: 2, branch: 0, shares: [], votes: [], memory: {},
    seats: {
      corp: { owner: 'c', name: 'Corp', ready: true, deck: decks.corp },
      runner: { owner: 'r', name: 'Runner', ready: true, deck: decks.runner },
    },
  }
  const game = deal(m, puzzle)
  const record = () => ({ frame: game.frame(), menu: game.menu(), build: m.version })
  const opening = archiveStep(record(), { kind: 'opening' }, 0, undefined, game)
  if (pool === 9) game.apply('runner', 'stop/payment/always')
  game.apply('runner', game.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const quote = (g: typeof game) => g.project('runner').actions.find(a => a.dynamic === 'auto-pump-and-break')!
  const line = () => [
    { rev: 0, parent: -1, side: null!, frame: opening.bytes }, // SQL openings have no actor.
    { rev: 2, parent: 0, side: 'runner' as const,
      frame: archiveStep(record(), { kind: 'private', actor: 'runner' }, 2, opening.base, game).bytes },
  ]
  return { m, game, line, quote }
}

test('only the head changes and the old unpaid break gets the same new quote as ordinary resume', () => {
  const { m, game, line, quote } = encounter(8)
  const rows = line()
  const old = quote(game)
  const expected = quote(restoreGame(m, rows).game)
  const { candidates, timing } = verifyHead(m, rows)
  assert.deepEqual(timing, { before: 10, after: 11, upgraded: true })
  assert.equal(candidates[0], rows[0])
  assert.equal(verifyHead(m, candidates).changed, 0)
  const row = proposal(JSON.stringify(m), rows)!.split('|')
  assert.equal(row[10], Buffer.from(candidates[1].frame).toString('hex'))
  assert.deepEqual(row.slice(11), ['10', '11'])
  assert.equal(proposal(JSON.stringify(m), candidates), undefined)
  assert.throws(() => proposal(JSON.stringify(m), [{ ...rows[0], parent: 2 }, rows[1]]), /invalid-chain/)
  const live = restoreGame(m, candidates).game
  assert.equal(old.creditCost, 0)
  assert.equal(expected.creditCost, 2)
  assert.deepEqual(quote(live), expected)
  assert.throws(() => live.apply('runner', old.key))
})

test('a partially funded break keeps its original image and finishes without another pool debit', () => {
  const { m, game, line, quote } = encounter(9)
  const pay = (g: typeof game, mode: number) => g.apply('runner', g.project('runner').actions.find(a => a.mode === mode)!.key)
  game.apply('runner', quote(game).key)
  pay(game, 0)
  const rows = line()
  const result = verifyHead(m, rows)
  assert.equal(result.changed, 0)
  assert.equal(proposal(JSON.stringify(m), rows), undefined)
  assert.equal(result.candidates[1], rows[1])
  const live = restoreGame(m, result.candidates).game
  assert.equal(live.runner.credits, 1)
  pay(live, 1)
  assert.equal(live.runner.credits, 1)
  assert.ok(live.runner.discard.some(p => p.id === 'ghost_runner'))
  assert.ok(live.run!.subs.every(s => s.broken))
})
