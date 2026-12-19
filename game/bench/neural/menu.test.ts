import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import type { Action, View } from '../../types.ts'
import { auditObservation, policyObservation, RunHistory, words } from '../rust/tensor.ts'
import { encode as first } from './encode.ts'
import { encode } from './encode2.ts'

const corp = decks['starter-corp'], runner = decks['starter-runner']
const profile = { live_ice: true, subroutines: true, captions: true, run_history: true, access_links: true,
  current_links: true, forced_passes: true }
const opening = () => {
  const game = new Match('semantic-menus', corp, runner)
  return game.project(game.actingSeat)
}
function restyle(v: View): View {
  return { ...v, prompt: 'different question', promptMessage: undefined, log: [], logMessages: undefined,
    actions: v.actions.map((a, i) => ({ ...a, key: 'opaque-' + i, label: 'caption ' + i, playWarning: 'warning',
      message: undefined, labelMessage: undefined, terms: undefined, abilityOrder: 400 - i,
      pickByTitle: !a.pickByTitle, triggerText: 'localized', triggerMessage: undefined })) }
}

test('Presentation cannot affect full or compact menus, prior answers or quick referee packing', () => {
  const game = new Match('semantic-menus', corp, runner, undefined, undefined, true)
  const previous: Partial<Record<View['side'], number[]>> = {}
  const history = new RunHistory(), replay = new RunHistory()
  const seats = new Set<string>()
  for (let i = 0; i < 80 && !game.winner; i++) {
    const v = game.project(game.actingSeat), changed = restyle(v)
    seats.add(v.side)
    const list = v.side === 'runner' ? corp.cards : runner.cards
    const before = previous[v.side]
    assert.deepEqual(first(v, list, {}), first(changed, list, {}))
    assert.deepEqual(encode(v, list, {}, before), encode(changed, list, {}, before))
    const a = policyObservation(v, list, before, profile, history)
    const b = auditObservation(changed, list, before, profile, replay)
    assert.deepEqual(words(a), words(b))
    assert.deepEqual(a.historyActions, b.historyActions)
    const choice = (17*i + 1) % v.actions.length
    previous[v.side] = (a.historyActions ?? a.actions)[choice]
    game.apply(v.side, v.actions[choice].key)
  }
  assert.equal(seats.size, 2)
})

test('Distinct projected modes follow their choices and unnamed alternatives keep a local ordinal', () => {
  const v = opening()
  const other = v.side === 'runner' ? corp.cards : runner.cards
  const option: Action = { kind: 'choice', key: 'ignored', label: 'same', pickPurpose: 'mode' }
  const menu = (actions: Action[]) => encode({ ...v, phase: 'choice', actions }, other, {})
  const actions = ['draw', 'gain', 'decline'].map(mode => ({ ...option, mode }))
  const row = menu(actions)
  assert.equal(new Set(row.actions.map(a => a.join(','))).size, 3)
  assert.deepEqual(menu(actions.reverse()).actions, row.actions.reverse())
  const duplicates = menu([option, option, option])
  assert.equal(new Set(duplicates.actions.map(a => a.join(','))).size, 3)
  const progress = menu([option, { ...option, pickPurpose: 'discard' }])
  assert.notEqual(progress.state[44], duplicates.state[44])
})
