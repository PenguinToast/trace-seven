import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { pinSpare, runnerFor } from '../../heist/kits.ts'
import { planHeist } from '../../heist/model.ts'
import { heistDeal } from '../../heist/setup.ts'
import { sparring } from '../../lists.ts'
import { boardEvents } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import { drawBatches } from '../../ui/table/drawFeedback.ts'

function redraw(g: Match) {
  const side = g.actingSeat
  g.apply(side, g.project(side).actions.find(a => a.kind === 'mulligan')!.key)
}

const batches = (from: View, to: View) => drawBatches(boardEvents(from, to), from, to)

test('Two redraws and the mandatory draw stay distinct even when both hands arrive in one update', () => {
  const g = new Match('opening', sparring['spar-hb'], sparring['adv-shaper'], undefined, undefined, true)
  const before = g.frame()
  redraw(g)
  redraw(g)
  const after = g.frame()
  for (const side of ['corp', 'runner'] as const) {
    const { redraws, draw } = batches(before[side], after[side])
    const own = redraws.find(r => r.side === side)!
    assert.deepEqual(own.returned, before[side][side].hand)
    assert.deepEqual([...own.cards.values()], after[side][side].hand.slice(0, 5))
    assert.deepEqual(redraws.find(r => r.side !== side),
      { side: side === 'corp' ? 'runner' : 'corp', count: 5, returned: [], cards: new Map() })
    assert.deepEqual(draw ? [...draw.cards.values()] : [], after[side][side].hand.slice(5))
    const full = batches({ ...before.omni!, side }, { ...after.omni!, side })
    assert.deepEqual(full, { redraws, draw })
  }
  const publicView = batches(before.spectator!, after.spectator!)
  assert.deepEqual(publicView.redraws.map(r => [r.count, r.returned.length, r.cards.size]), [[5, 0, 0], [5, 0, 0]])
})

test('Heist keeps the lead and pin even when a returned title appears again in the new grip', () => {
  const heist = planHeist('docklands_pass', 1, 1)
  heist.sideboard = pinSpare(heist, runnerFor(heist).breakers[0])
  const seed = 'heist-redraw9'
  const { corp, runner, setup } = heistDeal(heist, seed)
  const g = new Match(seed, corp, runner, { heist, setup })
  const before = g.project('runner')
  redraw(g)
  const after = g.project('runner')
  const { redraws: [deal], draw } = batches(before, after)
  assert.equal(draw, undefined)
  assert.deepEqual(deal.returned, before.runner.hand.slice(2))
  assert.deepEqual([...deal.cards.values()], after.runner.hand.slice(2))
  assert.ok(deal.returned.some(f => [...deal.cards.values()].some(c => c.id === f.id && c.uid !== f.uid)))
})
