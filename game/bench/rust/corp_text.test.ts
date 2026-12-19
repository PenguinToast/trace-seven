import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { cardAbilities, clickWindow } from '../../engine/actions.ts'
import { decisionView } from '../../tests/ai/pilot.ts'
import { advance, create, fixture, installed, pile, play } from '../../tests/rulings/actionCases.ts'
import type { View } from '../../types.ts'
import { RunHistory, observation } from './tensor.ts'

const other = decks['starter-runner'].cards
const compact = (v: View, corpText: boolean, previous?: number[]) =>
  observation(v, other, previous, true, true, true, new RunHistory(), corpText)

// Reference coordinates from ab359510. Do not derive the expected answer
// from today's prompt, card labels or the current full encoder.
function check(v: View, [prompt, ...actions]: number[][]) {
  const before = compact(v, false), after = compact(v, true)
  assert.notDeepEqual(after, before)
  assert.equal(actions.length, after.actions.length)
  before.state.splice(44, 2, ...prompt)
  before.actions.forEach((a, i) => a.splice(22, 2, ...actions[i]))
  assert.deepEqual(after, before)
  // Only the projected source and mode matter, even for the second effect.
  const changed = structuredClone(v)
  changed.prompt = 'changed'
  changed.promptMessage = undefined
  changed.actions.forEach((a, i) => { a.label = 'changed'; a.key = 'other' + i })
  assert.deepEqual(compact(changed, true), after)
  const previous = compact(v, true, after.actions[0]).board.find(row => row[1] === 22)!
  assert.deepEqual(previous.slice(15, 17), actions[0])
}

test('Wall to Wall respects the single-effect limit and later steps after returning to HQ', () => {
  for (const single of [false, true]) {
    const g = fixture('corp')
    installed(g, 'wall_to_wall', 'new')
    installed(g, 'palisade', 'hq')
    if (single) installed(g, 'regolith_mining_license', 'new')
    let count = 0
    advance(g.emit('turnStart'), d => {
      check(decisionView(g, d), single ? [[-9, 1], [-5, 31], [17, -6], [18, -9], [23, -21]] : [
        [[-11, 6], [-5, 31], [17, -6], [18, -9], [23, -21], [0, -2]],
        [[-16, -2], [-5, 31], [17, -6], [18, -9], [2, -2]],
        [[-16, -2], [-5, 31], [18, -9], [2, -2]],
      ][count])
      const mode = ['return', 'gain', 'done'][count++]
      return d.options.findIndex(a => a.mode === mode)
    })
    assert.equal(count, single ? 1 : 3)
  }
})

test('Key Performance Indicators preserves the different draw, install, advancement and credit modes', () => {
  const g = fixture('corp')
  let count = 0
  play(g, 'key_performance_indicators', d => {
    check(decisionView(g, d), count ? [[-16, -2], [1, 29], [-2, -18], [24, -17]]
      : [[-2, 12], [1, 29], [-2, -18], [24, -17], [-16, -5]])
    const mode = count++ ? 'place-1-advancement-counter' : 'gain-2-credits'
    return d.options.findIndex(a => a.mode === mode)
  })
  assert.equal(count, 2)
})

test('Mavirus uses its access prompt and answers only on its own purge question', () => {
  for (const live of [false, true]) {
    const g = fixture('runner')
    installed(g, 'leech').counters.virus = 1
    pile(g, 'sure_gamble', 2, 'hand')
    const p = live ? installed(g, 'mavirus', 'new') : create(g, 'mavirus', 'discard')
    let seen = false
    advance(g.access(p), d => {
      if (d.side === 'corp' && d.options[0]?.pickPurpose === 'purge') {
        const v = decisionView(g, d)
        check(v, [live ? [11, -14] : [0, 1], [-21, -30], [-10, 11]])
        v.focus = { ...v.focus!, id: 'cyberdex_sandbox' }
        assert.deepEqual(compact(v, true), compact(v, false))
        seen = true
        return 1
      }
    })
    assert.ok(seen)
  }
})

test('Regolith reflects the available credits on each copy, capped at three', () => {
  const g = fixture('corp')
  installed(g, 'regolith_mining_license', 'new').counters.credit = 2
  installed(g, 'regolith_mining_license', 'new')
  const v = decisionView(g, { side: 'corp', phase: 'action', options: cardAbilities(g, 'corp', clickWindow) })
  assert.equal(v.actions.length, 2)
  check(v, [[-16, -16], [-7, -29], [-6, 8]])
  const { actions } = compact(v, true)
  assert.notDeepEqual(actions[0].slice(22, 24), actions[1].slice(22, 24))
  assert.throws(() => observation(v, other, undefined, true, true, true, undefined, true), /requires run history/)
})
