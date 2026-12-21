import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { validateBoundary } from '../../engine/restore/obligations.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Puzzle } from '../../puzzles/types.ts'
import { reopen } from './restore.ts'

const start = findPuzzle('pressure-test')!
function position(p: Puzzle) {
  const { corp, runner } = puzzleDecks(p)
  return new Match('nested-trigger', corp, runner, undefined, p)
}
function take(g: Match, answer: string | boolean, kind?: string) {
  const action = g.project(g.active).actions.find(a =>
    (typeof answer === 'boolean' ? a.answer === answer : a.id === answer) && (!kind || a.kind === kind))
  if (!action) throw Error('Missing answer ' + answer)
  g.apply(g.active, action.key)
}

test('Bifrost and 24/7 can resume the chosen agenda without scoring it again', () => {
  const g = position({
    ...start, side: 'corp', active: 'corp', clicks: 3, rig: [],
    servers: [
      { id: 'hq', ice: [{ id: 'next_bronze', rezzed: true }] },
      { id: 'remote1', root: [{ id: 'bifrost_array', counters: { advancement: 4 } }] },
    ],
    corp: { identity: start.corp.identity, credits: 10, hand: ['24_7_news_cycle'], scored: ['next_wave_2'] },
    runner: { identity: start.runner.identity, credits: 10, hand: ['sure_gamble', 'sure_gamble'] },
  })
  take(g, 'bifrost_array', 'score')
  take(g, 'next_wave_2')
  for (const answer of [true, false]) {
    const afterScore = reopen(g)
    take(afterScore, answer)
    assert.equal(afterScore.runner.core, Number(answer))
    assert.equal(afterScore.corp.scored.length, 2)
    take(afterScore, '24_7_news_cycle')
    take(afterScore, 'bifrost_array') // Forfeit Bifrost. NEXT Wave is the only choice.
    const afterForfeit = reopen(afterScore)
    take(afterForfeit, answer)
    assert.equal(afterForfeit.runner.core, 2 * Number(answer))
    assert.deepEqual(afterForfeit.corp.scored.map(p => p.id), ['next_wave_2'])
    assert.equal(afterForfeit.corp.discard[0].id, '24_7_news_cycle')
  }
})

test('Bazaar resumes each hardware install separately when Replicator finds a fresh copy', () => {
  const chip = 'akamatsu_mem_chip'
  let g = position({
    ...start, rig: ['bazaar', 'replicator'],
    runner: { identity: start.runner.identity, credits: 10, hand: [chip], deck: [chip, chip] },
  })
  take(g, chip)
  for (let copies = 1; copies <= 2; copies++) {
    take(g, 'replicator')
    take(g, true)
    take(g, chip)
    g = reopen(g)
    if (copies === 2) {
      const d = g.decisionState()
      assert.throws(() => validateBoundary(g, { ...d, active: [d.active[0], ...d.active] }), /Invalid trigger/)
      const skipped = reopen(g)
      skipped.apply('runner', skipped.project('runner').actions.find(a => a.kind === 'choice')!.key)
      assert.equal(skipped.rig.filter(p => p.id === chip).length, 2)
      assert.equal(skipped.runner.hand[0].id, chip)
      assert.equal(skipped.runner.credits, 8)
    }
    take(g, chip)
    g = reopen(g)
  }
  take(g, 'replicator')
  g = reopen(g)
  take(g, false)
  assert.equal(g.rig.filter(p => p.id === chip).length, 3)
  assert.equal(g.runner.credits, 7)
})
