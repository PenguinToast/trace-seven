import assert from 'node:assert/strict'
import test from 'node:test'
import { plans, probe } from './steal_order_probe.ts'

const cases = [...plans()]
const poetri = 'poetri_luxury_brands_all_the_rage', epiphany = 'epiphany_analytica_nations_undivided'

function sample(index: number) {
  const steps = probe(cases[index]).filter(r => r.type === 'step')
  const steal = steps.find(r => r.actions[r.choice].access === 'steal')!
  const choices = steps.slice(steal.step + 1).filter(r => r.phase === 'choice')
  const orders = choices.filter(r => r.actions[0].pickPurpose === 'order')
  for (const r of orders)
    assert.ok(r.actions.every(a => a.trigger === 'steal' && a.triggerSubject === undefined))
  return { steal, choices, orders, last: steps.at(-1)! }
}

test('Manual timing offers Poétri with empty HQ and Send a Message without ice', () => {
  for (const i of [0, 1, 8]) {
    const { steal, orders, choices, last } = sample(i)
    assert.deepEqual(steal.state.corp.hand, [])
    assert.equal(orders.length, i === 8 ? 2 : 1)
    assert.equal(choices.length, orders.length)
    if (i === 8) {
      assert.ok(steal.view.servers.every(s => !s.ice.length))
      assert.deepEqual(orders[0].actions.map(a => a.id), ['send_a_message', poetri, 'perfect_recall'])
      assert.equal(orders[0].actions[0].card, 'runner.scored.0')
    }
    assert.deepEqual(orders.at(-1)!.actions.map(a => a.card), ['corp.identity', 'remote1.root.0'])
    const root = last.view.servers.find(s => s.id === 'remote1')!.root[0]
    assert.ok('counters' in root)
    assert.deepEqual(root.counters, { power: 2 })
  }
})

test('Tao and Hermes resolve before Poétri chooses the newly available ice', () => {
  for (const i of [22, 24]) {
    const { steal, orders, last } = sample(i)
    assert.deepEqual(orders.map(r => r.side), ['runner', 'corp'])
    assert.deepEqual(orders[0].actions.map(a => a.card), ['runner.identity', 'rig.0'])
    assert.deepEqual(steal.state.corp.hand, [])
    assert.deepEqual(orders[1].actions.map(a => a.id), [poetri, 'perfect_recall'])
    const returned = i === 22 ? 'tithe' : 'palisade'
    assert.deepEqual(orders[1].view.corp.hand, [returned])
    assert.deepEqual(last.state.corp.hand, [])
    const hidden = last.view.servers.find(s => s.id === 'hq')!.ice[0]
    const actual = last.state.servers.find(s => s.id === 'hq')!.ice[0]
    assert.ok('id' in actual && actual.id === returned)
    assert.ok('id' in hidden && hidden.id === null)
  }
})

test('Lamplighter remains matched after Tao moves the physical ice away from the breach', () => {
  for (const i of [26, 28]) {
    const { orders, last } = sample(i)
    assert.deepEqual(orders[0].actions.map(a => a.id), ['send_a_message', epiphany, 'lamplighter', 'perfect_recall'])
    assert.equal(orders[0].actions[2].card, i === 28 ? 'hq.ice.0' : 'remote1.ice.0')
    assert.deepEqual(last.state.corp.discard, ['lamplighter'])
    const remaining = last.state.servers.find(s => s.id === (i === 28 ? 'remote1' : 'hq'))!.ice[0]
    assert.ok('id' in remaining && remaining.id === 'flyswatter')
  }
})

test('Vera and Phật finish in the chosen order before the printed tag', () => {
  const { orders, last } = sample(63)
  assert.deepEqual(orders[0].actions.map(a => a.card),
    ['runner.scored.0', 'corp.identity', 'remote2.root.0', 'remote3.root.0'])
  assert.deepEqual(orders.map(r => r.actions[r.choice].id), ['vera_ivanovna_shuyskaya', 'phat_gioan_baotixita', epiphany])
  assert.deepEqual(orders.map(r => r.view.runner.hand.length), [5, 4, 2])
  assert.deepEqual(orders.map(r => r.view.runner.tags), [0, 0, 0])
  assert.equal(last.view.runner.tags, 1)
})

test('Divested Trust moves a pending Basalt Spire trigger from the score area to HQ', () => {
  for (const i of [84, 90]) {
    const { orders: [before, after], last } = sample(i)
    assert.deepEqual(before.actions.map(a => a.card), ['runner.scored.0', 'remote2.root.0', 'corp.scored.0'])
    assert.equal(before.actions[before.choice].id, 'divested_trust')
    assert.deepEqual(after.actions.map(a => a.card), ['corp.hand.4', 'remote2.root.0'])
    assert.equal(after.actions[after.choice].id, 'the_basalt_spire')
    assert.equal(after.view.corp.credits, before.view.corp.credits + 5)
    assert.deepEqual(after.view.corp.other, ['divested_trust'])
    assert.equal(after.view.runner.points, 0)
    assert.deepEqual(last.state.corp.hand.slice(-2), ['the_basalt_spire', 'hedge_fund'])
    assert.deepEqual(last.state.corp.discard, [])
  }
})

test('Tucana retains its rezzed ability after Basalt recovery without pointing into HQ', () => {
  const { orders: [before, after], choices, last } = sample(92)
  assert.deepEqual(before.actions.map(a => a.card), ['runner.scored.0', 'remote1.root.0', 'corp.discard.0'])
  assert.equal(before.actions[before.choice].id, 'the_basalt_spire')
  assert.deepEqual(before.view.corp.discard, ['tucana'])
  assert.deepEqual(after.view.corp.discard, [])
  assert.deepEqual(after.view.corp.hand, [...before.view.corp.hand, 'tucana'])
  assert.deepEqual(after.actions.map(a => a.id), ['perfect_recall', 'tucana'])
  const retained = after.actions[after.choice]
  assert.equal(retained.id, 'tucana')
  assert.equal(retained.card, undefined)
  assert.equal(retained.hand, undefined)
  const offer = choices.find(r => r.step === after.step + 1)!
  const focus = offer.view.focus
  assert.ok(focus && 'id' in focus && focus.id === 'tucana' && 'rezzed' in focus && focus.rezzed === true)
  assert.deepEqual(offer.actions.map(a => a.answer), [true, false])
  const recall = last.view.servers.find(s => s.id === 'remote1')!.root[0]
  assert.ok('counters' in recall)
  assert.deepEqual(recall.counters, { power: 2 })
})
