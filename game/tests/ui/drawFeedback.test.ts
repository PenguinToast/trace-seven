import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { boardEvents } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import { drawBatches } from '../../ui/table/drawFeedback.ts'
import { zoneMoves } from '../../ui/table/zoneMoves.ts'

const samples = examples('drawFeedback')

const batches = (from: View, to: View) => drawBatches(boardEvents(from, to), from, to)

test('Two redraws and the mandatory draw stay distinct even when both hands arrive in one update', () => {
  const before = samples.frame('two-redraws-and-the-mandatory/before')
  const after = samples.frame('two-redraws-and-the-mandatory/after')
  for (const side of ['corp', 'runner'] as const) {
    const { redraws, draws } = batches(before[side], after[side])
    const own = redraws.find(r => r.side === side)!
    assert.deepEqual(own.returned, before[side][side].hand)
    assert.deepEqual([...own.cards.values()], after[side][side].hand.slice(0, 5))
    assert.deepEqual(redraws.find(r => r.side !== side),
      { side: side === 'corp' ? 'runner' : 'corp', count: 5, returned: [], cards: new Map() })
    assert.deepEqual(draws.flatMap(draw => [...draw.cards.values()]), after[side][side].hand.slice(5))
    const full = batches({ ...before.omni!, side }, { ...after.omni!, side })
    assert.deepEqual(full, { redraws, draws })
    const both = drawBatches(boardEvents(before.omni!, after.omni!), { ...before.omni!, side }, { ...after.omni!, side }, true)
    for (const redraw of both.redraws) {
      assert.deepEqual(redraw.returned, before.omni![redraw.side].hand)
      assert.deepEqual([...redraw.cards.values()], after.omni![redraw.side].hand.slice(0, 5))
    }
    assert.deepEqual(both.draws.flatMap(d => [...d.cards.values()]), after.omni!.corp.hand.slice(5))
    const legacy = boardEvents(before.omni!, after.omni!).map(e => e.kind === 'draw' ? { ...e, uids: undefined } : e)
    assert.deepEqual(drawBatches(legacy, { ...before.omni!, side }, { ...after.omni!, side }), full)
    assert.deepEqual(drawBatches(legacy, { ...before.omni!, side }, { ...after.omni!, side }, true), both)
  }
  const publicView = batches(before.spectator!, after.spectator!)
  assert.deepEqual(publicView.redraws.map(r => [r.count, r.returned.length, r.cards.size]), [[5, 0, 0], [5, 0, 0]])
})

test('Heist keeps the lead and pin even when a returned title appears again in the new grip', () => {
  const before = samples.view('heist-keeps-the-lead-and/before')
  const after = samples.view('heist-keeps-the-lead-and/after')
  const { redraws: [deal], draws } = batches(before, after)
  assert.deepEqual(draws, [])
  assert.deepEqual(deal.returned, before.runner.hand.slice(2))
  assert.deepEqual([...deal.cards.values()], after.runner.hand.slice(2))
  assert.ok(deal.returned.some(f => [...deal.cards.values()].some(c => c.id === f.id && c.uid !== f.uid)))
})

test('Umbrella deals to both seats, only turning up the hand on the mat, even when switching full-info sides', () => {
  const before = samples.frame('umbrella-deals-both-seats-only/before')
  const after = samples.frame('umbrella-deals-both-seats-only/after')
  for (const side of ['corp', 'runner'] as const) {
    const { draws } = batches(before[side], after[side])
    assert.deepEqual(draws.map(d => [d.side, d.count]), [['corp', 1], ['runner', 1]])
    assert.deepEqual(draws.flatMap(d => [...d.cards.values()]), after[side][side].hand.slice(-1))
    assert.deepEqual(batches({ ...before.omni!, side }, { ...after.omni!, side }).draws, draws)
  }
  const visible = batches(before.spectator!, after.spectator!)
  assert.deepEqual(visible.draws.map(d => [d.side, d.count, d.cards.size]), [['corp', 1, 0], ['runner', 1, 0]])
})

test('A damage follow-up only deals surviving draws after the hit, never the same title recovered from the heap', () => {
  const before = samples.frame('damage-follow-only-deals-surviving/before')
  const after = samples.frame('damage-follow-only-deals-surviving/after')
  const [drawn, copy] = after.runner.runner.hand.slice(-2)
  assert.equal(drawn.id, copy.id)
  assert.notEqual(drawn.uid, copy.uid)
  const far = { ...after.omni!, side: 'corp' as const }
  const prior = { ...before.omni!, side: 'corp' as const }
  const events = boardEvents(prior, far)
  assert.deepEqual(drawBatches(events, prior, far, true).draws.flatMap(d => [...d.cards.keys()]), [drawn.uid])
  assert.equal(zoneMoves(events, prior, far, true).transfers.find(e => e.from === 'discard')?.handUid, copy.uid)
  // A display preference alone cannot grant either identity to a private view.
  const privateEvents = boardEvents(before.corp, after.corp)
  assert.equal(drawBatches(privateEvents, before.corp, after.corp, true).draws[0].cards.size, 0)
  assert.equal(zoneMoves(privateEvents, before.corp, after.corp, true).transfers[0].handUid, undefined)
  for (const seat of ['runner', 'omni'] as const) {
    const { draws } = batches({ ...before[seat]!, side: 'runner' }, { ...after[seat]!, side: 'runner' })
    assert.deepEqual(draws.map(d => [d.count, ...d.cards.keys()]), [[1, drawn.uid]])
  }
})
