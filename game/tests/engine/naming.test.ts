import test from 'node:test'
import assert from 'node:assert/strict'
import { packBoard } from '../../engine/playback.ts'
import { priorityTitles } from '../../ui/table/naming.ts'
import { add, fixture, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

test('a revealed grip title can be prioritized without narrowing the offer or disclosing hidden cards', () => {
  const g = fixture(true)
  const op = add(g, 'salems_hospitality')
  start(g)
  const known = add(g, 'diesel'), secret = add(g, 'corroder')
  g.revealCards('runner', [known])
  step(g, 'play', op)
  const view = g.project('corp')
  const { naming, ...earlier } = view
  assert.equal(naming, 'runner')
  assert.equal(g.project('runner').naming, undefined)
  assert.equal(g.project('spectator').naming, undefined)
  assert.deepEqual(priorityTitles(view), new Set([known.id]))
  assert.ok(view.actions.some(a => a.id === 'hedge_fund'))
  assert.deepEqual(packBoard(view), packBoard(earlier))
  const back = reopen(g)
  assert.equal(back.project('corp').naming, naming)
  const { key } = view.actions.find(a => a.id === secret.id)!
  back.apply('corp', key)
  assert.ok(back.runner.discard.some(c => c.id === secret.id))
})

test('discard effects prioritize only eligible titles in the relevant pile, not the follow-up copy pick', () => {
  for (const id of ['ark_lockdown', 'reclamation_order']) {
    const g = fixture()
    const op = add(g, id)
    add(g, 'sure_gamble', 'discard').faceup = true
    add(g, 'hedge_fund', 'discard')
    add(g, 'hedge_fund', 'discard')
    add(g, 'reclamation_order', 'discard')
    start(g)
    step(g, 'play', op)
    const view = g.project('corp')
    const title = id === 'ark_lockdown' ? 'sure_gamble' : 'hedge_fund'
    assert.deepEqual(priorityTitles(view), new Set([title]))
    assert.ok(view.actions.some(a => a.id === 'corroder'))
    g.apply('corp', view.actions.find(a => a.id === title)!.key)
    assert.equal(g.project('corp').naming, undefined)
  }
})
