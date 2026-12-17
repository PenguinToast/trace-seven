import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { cardAbilities, clickWindow } from '../../engine/actions.ts'
import { decisionView } from '../../tests/ai/pilot.ts'
import { advance, create, fixture, installed, pile, play } from '../../tests/rulings/actionCases.ts'
import type { View } from '../../types.ts'
import { encode } from '../neural/encode2.ts'
import { RunHistory, observation } from './tensor.ts'

const other = decks['starter-runner'].cards
const compact = (v: View, corpText: boolean, previous?: number[]) =>
  observation(v, other, previous, true, true, true, new RunHistory(), corpText)

function check(v: View) {
  const full = encode(v, other, {})
  const before = compact(v, false), after = compact(v, true)
  assert.notDeepEqual(after, before)
  before.state.splice(44, 2, ...full.state.slice(44, 46))
  before.actions.forEach((a, i) => a.splice(22, 2, ...full.actions[i].slice(22, 24)))
  assert.deepEqual(after, before)
  // Only the projected source and mode matter, even for the second effect.
  const changed = structuredClone(v)
  changed.prompt = 'changed'
  changed.promptMessage = undefined
  changed.actions.forEach((a, i) => { a.label = 'changed'; a.key = 'other' + i })
  assert.deepEqual(compact(changed, true), after)
  const previous = compact(v, true, after.actions[0]).board.find(row => row[1] === 22)!
  assert.deepEqual(previous.slice(15, 17), full.actions[0].slice(22, 24))
}

test('Wall to Wall respects the single-effect limit and later steps after returning to HQ', () => {
  for (const single of [false, true]) {
    const g = fixture('corp')
    installed(g, 'wall_to_wall', 'new')
    installed(g, 'palisade', 'hq')
    if (single) installed(g, 'regolith_mining_license', 'new')
    let count = 0
    advance(g.emit('turnStart'), d => {
      check(decisionView(g, d))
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
    check(decisionView(g, d))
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
        check(v)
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
  check(v)
  const { actions } = compact(v, true)
  assert.notDeepEqual(actions[0].slice(22, 24), actions[1].slice(22, 24))
  assert.throws(() => observation(v, other, undefined, true, true, true, undefined, true), /requires run history/)
})
