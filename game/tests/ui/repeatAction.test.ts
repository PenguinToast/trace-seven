import assert from 'node:assert/strict'
import test from 'node:test'
import type { Snapshot } from '../../protocol.ts'
import { canBuffer, nextRepeat } from '../../ui/table/repeatAction.ts'
import { fixture, install, live, start } from '../rulings/corpRulingsHelpers.ts'

test('rapid payouts follow the same copy through changed move keys and stop when it empties', () => {
  const g = fixture()
  const mine = live(g, 'regolith_mining_license')
  mine.counters.credit = 6
  const other = live(g, 'regolith_mining_license')
  install(g, 'regolith_mining_license', 'new')
  start(g)
  const snap = (revision: number): Snapshot => ({
    brief: { id: 'table', revision, title: '', side: 'corp', branch: 0, at: 1, shared: false, share: false, rematch: false },
    view: g.project('corp'), undo: true, step: revision, lastDecisionBy: 'corp',
  })
  const first = snap(1)
  const { view } = first
  const payout = view.actions.find(a => a.card === mine.uid)!
  assert.ok(canBuffer(view, payout))
  assert.ok(canBuffer(view, view.actions.find(a => a.kind === 'credit')!))
  for (const kind of ['rez', 'draw'])
    assert.ok(!canBuffer(view, view.actions.find(a => a.kind === kind)!))
  g.apply('corp', payout.key)
  const second = snap(2)
  const next = nextRepeat(first, payout, second)!
  assert.equal(next.card, mine.uid)
  assert.notEqual(next.key, payout.key)
  for (const changed of [
    { ...second, brief: { ...second.brief, branch: 1 } },
    { ...second, undo: false },
    { ...second, view: { ...second.view, phase: 'choice' } },
    { ...second, view: { ...second.view, actions: [{ ...next, creditCost: 1 }] } },
    { ...second, view: { ...second.view, actions: [next, { ...next, key: 'another', secondary: true as const }] } },
  ]) assert.equal(nextRepeat(first, payout, changed), undefined)
  g.apply('corp', next.key)
  const third = snap(3)
  assert.ok(third.view.actions.some(a => a.card === other.uid))
  assert.equal(nextRepeat(second, next, third), undefined)
})
