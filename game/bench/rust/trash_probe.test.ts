import assert from 'node:assert/strict'
import test from 'node:test'
import { plans, probe } from './trash_probe.ts'

const epiphany = 'epiphany_analytica_nations_undivided', hostile = 'hostile_architecture'
const fixtures = [...plans()].map(plan => {
  const steps = probe(plan).filter(r => r.type === 'step')
  const orders = steps.filter(r => r.actions[r.choice].pickPurpose === 'order')
  const after = steps.at(-1)!
  return { plan, steps, orders, after }
})

for (const asset of ['nanoetching_matrix', 'calvin_b4l3y', 'vaporframe_fabricator']) {
  test(`All six orders preserve the remaining trash choices with ${asset}`, () => {
    const selected = new Set<string>()
    for (const { plan, steps, orders, after } of fixtures) {
      if (plan.asset !== asset || plan.trashHostile || plan.install || plan.rez === false) continue
      assert.equal(orders.length, 2)
      const [first, second] = orders
      for (const row of orders) {
        assert.equal(row.side, 'corp')
        assert.ok(row.actions.every(a => a.pickPurpose === 'order' && a.trigger === 'trash'))
      }
      assert.deepEqual(first.actions.map(a => a.id), [asset, epiphany, hostile])
      assert.deepEqual(first.actions.map(a => a.card), ['corp.discard.1', 'corp.identity', 'remote1.root.0'])
      assert.deepEqual(second.actions.map(a => a.id), first.actions.filter((_, i) => i !== first.choice).map(a => a.id))
      const start = first.actions[first.choice].id
      selected.add(start + '/' + second.actions[second.choice].id)
      // No ordering prompt for the last remaining source. Any interactive
      // effect selected first must finish before the two-way order appears.
      assert.equal(second.step - first.step, start === asset ? 2 : 1)
      assert.equal(second.state.runner.hand.length, start === hostile ? 3 : 5)
      const offer = steps.filter(r => r.phase === 'choice' && r.actions[0].pickPurpose !== 'order')
      assert.equal(offer.length, 1)
      const a = offer[0].actions[offer[0].choice]
      if (asset === 'vaporframe_fabricator') assert.equal(a.mode, 'decline')
      else assert.equal(a.answer, !plan.decline)
      assert.equal(after.state.runner.hand.length, 3)
      assert.equal(after.state.runner.discard.length, 2)
      const credit = asset === 'nanoetching_matrix' && !plan.decline ? 2 : 0
      const draw = asset === 'calvin_b4l3y' && !plan.decline ? 2 : 0
      assert.equal(after.state.corp.credits, first.state.corp.credits + credit)
      assert.equal(after.state.corp.hand.length, first.state.corp.hand.length + draw)
    }
    assert.equal(selected.size, 6)
  })
}

test('Unrezzed Matrix is ordered but never grants a payout', () => {
  const { steps, orders, after } = fixtures.find(f => f.plan.rez === false && !f.plan.trashHostile)!
  assert.deepEqual(orders[0].actions.map(a => a.id), ['nanoetching_matrix', epiphany, hostile])
  assert.equal(steps.filter(r => r.phase === 'choice').length, 2)
  assert.equal(after.state.corp.credits, orders[0].state.corp.credits)
  assert.equal(after.state.runner.hand.length, 3)
})

test('Hostile Architecture sees its own trash from Archives after the identity', () => {
  for (const { orders, after } of fixtures.filter(f => f.plan.trashHostile)) {
    assert.equal(orders.length, 1)
    const [order] = orders
    assert.deepEqual(order.actions.map(a => a.id), [epiphany, hostile])
    assert.deepEqual(order.actions.map(a => a.card), ['corp.identity', 'corp.discard.1'])
    assert.deepEqual(after.state.corp.discard, ['hedge_fund', hostile])
    assert.equal(after.state.runner.hand.length, 3)
  }
})

test('Replacing Hostile during Vaporframe cancels damage while a new remote preserves it', () => {
  const replace = fixtures.find(f => f.plan.install === 'remote1')!
  const fresh = fixtures.find(f => f.plan.install === 'new')!
  const i = replace.steps.findIndex(r => r.actions[r.choice].server === 'remote1' && r.phase === 'choice')
  assert.ok(i > 0)
  assert.deepEqual(replace.steps.slice(0, i), fresh.steps.slice(0, i))
  assert.deepEqual(replace.steps[i].tensor, fresh.steps[i].tensor)
  assert.deepEqual(replace.steps[i].actions.map(a => a.server), ['remote1', 'new'])
  assert.equal(replace.orders.length, 1)
  assert.equal(replace.after.step, i + 1)
  assert.equal(replace.after.state.corp.discard.at(-1), hostile)
  assert.equal(replace.after.state.runner.hand.length, 5)
  assert.equal(fresh.orders.length, 2)
  assert.deepEqual(fresh.orders[1].actions.map(a => a.id), [epiphany, hostile])
  assert.equal(fresh.after.state.runner.hand.length, 3)
  for (const [branch, server] of [[replace, 'remote1'], [fresh, 'remote3']] as const) {
    const face = branch.after.view.servers.find(s => s.id === server)!.root[0]
    assert.equal(branch.after.side, 'runner')
    assert.ok('id' in face && face.id === null)
  }
})
