import assert from 'node:assert/strict'
import test from 'node:test'
import { plans, probe } from './run_start_probe.ts'
import { orderCoverage } from './reaction_check.ts'

type Plan = Parameters<typeof probe>[0]
const cases = [...plans()]
function sample(name: Plan['name'], pick: (p: Plan) => boolean) {
  const plan = cases.find(p => p.name === name && pick(p))!
  const rows = probe(plan).filter(r => r.type === 'step')
  const last = rows.at(-1)!
  const choices = rows.filter(r => r.phase === 'choice' && r.view.turn === last.view.turn)
  const orders = choices.filter(r => r.actions[0].trigger === 'runStart')
  return { choices, orders, last }
}
const tier = 'tiered_subscription', front = 'front_company', sync = 'sync_rerouting'
const loop = 'prognostic_q_loop', hustle = 'side_hustle'

test('An untested order replays the original menu and changes only its first selection', () => {
  const coverage = orderCoverage(true)
  const original = probe(cases.find(p => p.name === 'cash' && p.runner![0] === 0)!)
  coverage.onMatch(original)
  const pair = loop + '+' + hustle
  const alternatives = coverage.alternatives().filter(p => p.event === 'runStart')
  assert.deepEqual(alternatives.map(p => [p.pair, p.first]), [[pair, loop]])
  const { step, replay } = alternatives[0]
  const branch = replay()
  assert.deepEqual(branch.slice(0, step + 1), original.slice(0, step + 1))
  const before = original[step + 1], after = branch[step + 1]
  assert.ok(before.type === 'step' && after.type === 'step')
  assert.equal(before.actions[before.choice].id, hustle)
  assert.equal(after.actions[after.choice].id, loop)
  assert.deepEqual({ ...before, choice: after.choice }, after)
  assert.ok(branch.length > step + 3)
  coverage.onMatch(branch)
  assert.ok(coverage.summary().runStart.both.includes(pair))
  assert.ok(!coverage.alternatives().some(p => p.event === 'runStart' && p.pair === pair))
})

test('Side Hustle first draw interrupts the chosen run-start order before either Corp payout', () => {
  const coverage = orderCoverage()
  for (const first of [0, 1]) {
    const { choices, orders, last } = sample('cash', p => p.runner![0] === first)
    coverage.onMatch(choices)
    assert.deepEqual(orders.map(r => r.actions.map(a => a.id)), [[hustle, loop], [tier, tier]])
    const prompts = choices.filter(r => r.step > orders[0].step && r.step < orders[1].step)
    assert.deepEqual(prompts.map(r => r.view.focus && 'id' in r.view.focus && r.view.focus.id),
      first ? [loop, 'the_class_act'] : ['the_class_act', loop])
    const draw = prompts[first], preview = prompts[1 - first]
    assert.equal(draw.view.runner.credits, 6)
    assert.equal(orders[1].view.runner.hand.length, draw.view.runner.hand.length + 1)
    assert.equal(last.view.corp.credits, orders[1].view.corp.credits + 2)
    const stack = preview.state.runner.deck
    assert.ok(Array.isArray(stack))
    assert.deepEqual(stack.slice(0, 2), first ? ['red_team', 'masterwork_v37'] : ['marjanah', 'carmen'])
  }
  assert.deepEqual(coverage.pairs('runStart'), [loop + '+' + hustle, tier + '+' + tier])
  assert.deepEqual(coverage.summary().runStart, {
    pairs: 2, both: [loop + '+' + hustle], missing: [], duplicates: [tier + '+' + tier],
  })
})

test('Runner trash resolves before the Corp and makes the SYNC payment affordable', () => {
  for (const remove of [false, true]) {
    const { choices, orders, last } = sample('remove', p => !p.runner![0] && !!p.trash === remove && !!p.pay)
    assert.deepEqual(orders.map(r => r.side), ['runner', 'corp', 'corp'])
    assert.deepEqual(orders[1].actions.map(a => a.id), [front, tier, sync])
    assert.equal(orders[1].view.runner.credits, remove ? 4 : 2)
    assert.equal(choices.some(r => r.actions.some(a => a.answer !== undefined)), remove)
    assert.equal(last.view.runner.tags, remove ? 0 : 1)
    assert.equal(last.view.runner.credits, remove ? 0 : 2)
    assert.equal(last.view.rig.length, remove ? 1 : 2)
  }
})

test('A pending Q-Loop follows its physical copy while duplicate Tiered payouts stay distinct', () => {
  for (const trash of [loop, hustle]) {
    const { orders, choices, last } = sample('copies', p => p.trash === trash && !!p.preview)
    assert.deepEqual(orders[0].actions.map(a => a.card), ['rig.0', 'rig.1', 'rig.2'])
    assert.deepEqual(orders[1].actions.map(a => a.id), [tier, tier, sync])
    assert.deepEqual(orders[1].actions.map(a => a.card), ['remote1.root.0', 'remote2.root.0', 'corp.other.0'])
    assert.deepEqual(orders[2].actions.map(a => a.card), ['remote2.root.0', 'corp.other.0'])
    assert.equal(last.view.corp.credits, orders[1].view.corp.credits + 2)
    const preview = choices.find(r => r.view.focus && 'id' in r.view.focus && r.view.focus.id === loop)
    assert.equal(!!preview, trash === hustle)
    if (preview) {
      assert.equal(preview.step + 1, orders[1].step)
      assert.ok(last.actions.some(a => a.id === loop && a.card === 'rig.1'))
    }
  }
})

test('New Q-Loop installed by Masterwork misses this run-start snapshot', () => {
  const { choices, last } = sample('install', p => !!p.install)
  assert.equal(choices[0].actions[choices[0].choice].id, loop)
  assert.deepEqual(choices.slice(1).map(r => r.side), ['corp', 'corp'])
  assert.ok(last.actions.some(a => a.id === loop && a.card === 'rig.1'))
})

test('A nested draw returns to the Corp order before SYNC suspends the last payout', () => {
  const { choices, last } = sample('damage', p => p.corp[0] === 0 && !!p.draw)
  assert.deepEqual(choices.map(r => r.side), ['corp', 'runner', 'corp', 'runner'])
  assert.deepEqual(choices.map(r => r.view.runner.hand.length), [5, 3, 5, 5])
  assert.deepEqual(choices[2].actions.map(a => a.id), [tier, sync])
  assert.equal(choices[2].actions[choices[2].choice].id, sync)
  assert.equal(choices[3].view.corp.credits, choices[0].view.corp.credits)
  assert.equal(last.view.corp.credits, choices[3].view.corp.credits + 1)
  assert.equal(last.view.runner.tags, 1)
})

test('Front Company checks for protecting ice when its matched trigger resolves', () => {
  const move = (i: number) => sample('move', p => !!p.move && p.corp[0] === i && p.corp[1] === 0)
  const first = move(0), second = move(1)
  assert.deepEqual(first.orders[0].tensor, second.orders[0].tensor)
  assert.deepEqual(first.orders[0].actions.map(a => a.id), ['tributary', front, tier, sync])
  assert.equal(first.orders[1].actions[0].id, front)
  for (const { last } of [first, second]) {
    const ice = last.view.servers.find(s => s.id === 'archives')!.ice[0]
    assert.ok('id' in ice && ice.id === 'tributary')
  }
  assert.equal(first.last.view.runner.hand.length, 3)
  assert.equal(second.last.view.runner.hand.length, 5)
})

test('Window of Opportunity derezzes Tributary before the Corp receives its order menu', () => {
  const { orders, choices } = sample('derez', p => p.runner![0] === 1)
  assert.deepEqual(orders[0].actions.map(a => a.card), ['rig.0', 'runner.other.0'])
  const derez = choices.find(r => r.actions[0].pickPurpose === 'derez')!
  assert.equal(derez.actions[derez.choice].id, 'tributary')
  assert.equal(derez.step + 1, orders[1].step)
  assert.deepEqual(orders[1].actions.map(a => a.id), [tier, sync])
})
