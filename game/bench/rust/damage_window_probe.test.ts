import assert from 'node:assert/strict'
import test from 'node:test'
import { plans, probe } from './damage_window_probe.ts'

test('The first Tithe receipt orders hardware by rig slot and finishes both subroutines once', () => {
  for (const plan of plans.filter(p => p.opening === 162)) {
    const steps = probe(plan).filter(r => r.type === 'step')
    const order = steps.find(r => r.actions[0].trigger === 'trash')!
    const pick = steps.find(r => r.actions[0].pickPurpose === 'recover')!
    const last = steps.at(-1)!
    assert.deepEqual(order.actions.map(a => a.card), ['rig.0', 'rig.1'])
    assert.deepEqual(order.actions.map(a => a.id), plan.bufferFirst
      ? ['buffer_drive', 'aniccam'] : ['aniccam', 'buffer_drive'])
    assert.equal(pick.state.runner.hand.length, plan.order[0] === 'aniccam' ? 3 : 2)
    assert.deepEqual(pick.actions.map(a => a.id ?? a.mode), ['carpe_diem', 'decline'])
    assert.deepEqual(last.state.runner.discard, plan.recover ? [] : ['carpe_diem'])
    if (plan.recover) {
      const deck = last.state.runner.deck
      assert.ok(Array.isArray(deck))
      assert.equal(deck.at(-1), 'carpe_diem')
    }
    assert.equal(last.state.runner.hand.length, 3)
    assert.equal(last.phase, 'movement')
    assert.equal(last.state.corp.credits, order.state.corp.credits + 1)
  }
})

test('Recovering an unpaid Strike Fund cancels that intrinsic alone and preserves Aniccam', () => {
  for (const plan of plans.filter(p => p.opening === 428)) {
    const steps = probe(plan).filter(r => r.type === 'step')
    const orders = steps.filter(r => r.actions[0].trigger === 'trash')
    assert.deepEqual(orders[0].actions.map(a => a.card), ['runner.discard.0', 'rig.0', 'rig.1'])
    assert.deepEqual(orders.map(r => r.actions[r.choice].id), plan.order)
    const payouts = steps.filter(r => r.view.focus && 'id' in r.view.focus && r.view.focus.id === 'strike_fund')
    assert.equal(payouts.length, Number(plan.payout !== undefined))
    const last = steps.at(-1)!
    assert.equal(last.state.runner.credits, plan.payout ? 2 : 0)
    assert.equal(last.state.runner.hand.length, 3)
    assert.deepEqual(last.state.runner.discard, plan.recover ? [] : ['strike_fund'])
    assert.equal(last.phase, 'movement')
  }
})
