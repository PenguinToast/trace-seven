import assert from 'node:assert/strict'
import test from 'node:test'
import { plans, probe } from './forced_probe.ts'

type Plan = typeof plans[number]
function sample(plan: Plan, trash = false) {
  const steps = probe(plan, trash).filter(r => r.type === 'step')
  const order = steps.find(r => r.actions[0].pickPurpose === 'order')!
  assert.deepEqual(order.actions.map(a => [a.trigger, a.card]), [
    ['encounter', 'remote1.ice.0'], ['encounter', 'remote1.root.0'],
  ])
  assert.equal(order.actions[order.choice].id, 'konjin')
  const nested = steps[order.step + 3]
  assert.equal(nested.actions[nested.choice].card, 'archives.ice.0')
  const offers = steps.filter(r => r.phase === 'choice' && r.view.focus &&
    'id' in r.view.focus && r.view.focus.id === 'zato_city_grid')
  assert.equal(offers.length, 2)
  const [select, confirm] = offers
  assert.equal(select.actions[0].pickPurpose, 'fireSub')
  assert.equal(select.actions.length, 1)
  assert.equal(confirm.step, select.step + 1)
  assert.equal(confirm.actions[confirm.choice].answer, trash)
  assert.equal(select.view.run?.server, 'remote1')
  assert.equal(select.view.run?.position, 1)
  const next = steps[confirm.step + 1]
  assert.equal(next.side, 'runner')
  assert.equal(next.phase, trash ? 'movement' : 'encounter-ice')
  assert.equal(steps.at(-2)!.view.accessing?.id, 'zato_city_grid')
  assert.equal(steps.at(-1)!.phase, 'response')
  return { steps, nested, select, confirm, next }
}

test('Chisel and its host leave play before the outer Zato choice resumes', () => {
  const { nested, select } = sample('chisel')
  assert.equal(select.step, nested.step + 1)
  assert.deepEqual(select.state.corp.discard, ['whitespace'])
  assert.deepEqual(select.state.runner.discard, ['chisel'])
})

test('Capybara interrupts the inner bypass without closing the outer encounter', () => {
  for (const plan of ['bypass', 'derez'] as const) {
    const { steps, nested, select } = sample(plan)
    const inner = steps.slice(nested.step + 1, select.step)
    assert.deepEqual(inner.map(r => r.view.focus && 'id' in r.view.focus && r.view.focus.id),
      ['physarum_entangler', 'capybara'])
    assert.equal(inner[0].state.runner.credits - inner[1].state.runner.credits, 2)
    const ice = select.state.servers.find(s => s.id === 'archives')!.ice[0]
    assert.ok('id' in ice && ice.id === 'whitespace')
    assert.equal('rezzed' in ice && ice.rezzed === true, plan === 'bypass')
    assert.equal(select.state.rig.some(p => 'id' in p && p.id === 'capybara'), plan === 'bypass')
  }
})

test('Zato can trash Konjin and fire the restored Stick and Poke row exactly once', () => {
  for (const plan of plans) {
    const { confirm, next } = sample(plan, true)
    assert.deepEqual(next.state.corp.discard, [...confirm.state.corp.discard, 'konjin'])
    assert.equal(next.state.runner.discard.length, confirm.state.runner.discard.length + 1)
    assert.equal(next.state.runner.hand.length, confirm.state.runner.hand.length)
    assert.equal(next.view.run?.server, 'remote1')
  }
})
