import assert from 'node:assert/strict'
import test from 'node:test'
import { plans, probe } from './turn_end_probe.ts'

const lat = 'lat_ethical_freelancer', hoshiko = 'hoshiko_shiro_untold_protagonist', act = 'the_class_act'
type Plan = Parameters<typeof probe>[0]
function sample(name: Plan['name'], select: (p: Plan) => boolean) {
  const plan = [...plans()].find(p => p.name === name && select(p))!
  const rows = probe(plan)
  const steps = rows.filter(r => r.type === 'step')
  const choices = steps.slice(steps.findIndex(r => r.view.turn === plan.turn && r.actions[0].trigger === 'turnEnd'))
    .filter(r => r.phase === 'choice')
  const orders = choices.filter(r => r.actions[0].trigger === 'turnEnd')
  const focused = choices.map(r => r.view.focus && 'id' in r.view.focus ? r.view.focus.id : undefined)
  const end = rows.at(-1)!
  assert.equal(end.type, 'end')
  return { choices, orders, focused, last: steps.at(-1)!, end }
}

test('Lat joins the order while unequal and checks grip only when resolved', () => {
  const early = sample('unequal', p => p.order[0] === 0)
  const late = sample('unequal', p => !!p.accept?.includes(lat))
  assert.deepEqual(early.orders[0].tensor, late.orders[0].tensor)
  assert.deepEqual(early.orders[0].actions.map(a => a.card), ['runner.identity', 'rig.2'])
  assert.deepEqual(early.focused, [undefined, act])
  assert.deepEqual(late.focused, [undefined, act, lat])
  assert.deepEqual(late.choices.map(r => r.view.runner.hand.length), [1, 1, 5])
  assert.equal(late.choices[2].view.corp.hand.length, 5)
  assert.equal(early.last.view.runner.hand.length, 5)
  assert.equal(late.last.view.runner.hand.length, 6)
})

test('Resolving Lat first can use the only Class Act bottom selection', () => {
  const accept = sample('equal', p => !!p.accept?.includes(lat))
  const skip = sample('equal', p => p.order[0] === 1)
  assert.deepEqual(accept.focused, [undefined, lat, act])
  assert.deepEqual(skip.focused, [undefined, act])
  assert.equal(accept.choices.at(-1)!.actions.length, 2)
  assert.equal(skip.choices.at(-1)!.actions.length, 5)
  assert.equal(accept.last.view.runner.hand.length, 9)
  assert.equal(skip.last.view.runner.hand.length, 8)
})

test('Hoshiko can enable Supercorridor, but Taka cannot add Amanuensis to a captured order', () => {
  const flip = sample('income', p => p.order[0] === 0)
  const wait = sample('income', p => p.order[0] === 1)
  assert.deepEqual(flip.orders[0].actions.map(a => a.id), [hoshiko, 'supercorridor'])
  assert.deepEqual(flip.choices.map(r => r.view.runner.credits), [3, 5])
  assert.equal(flip.last.view.runner.credits, 7)
  assert.equal(wait.last.view.runner.credits, 5)
  const fresh = sample('tagged', p => p.turn === 4 && p.order[0] === 1)
  const later = sample('tagged', p => p.turn === 5 && p.order[0] === 2)
  assert.equal(fresh.last.view.runner.tags, 1)
  assert.deepEqual(fresh.orders[0].actions.map(a => a.id), [hoshiko, 'trickster_taka'])
  assert.deepEqual(later.orders[0].actions.map(a => a.id), [hoshiko, 'amanuensis', 'trickster_taka'])
  assert.equal('counters' in fresh.last.view.rig[0] && !!fresh.last.view.rig[0].counters, false)
  assert.deepEqual('counters' in later.last.view.rig[0] && later.last.view.rig[0].counters, { power: 1 })
})

test('Poemu removes the trashed listener and remaining sources follow their installations', () => {
  const removed = sample('upkeep', p => p.trash === act)
  const kept = sample('upkeep', p => p.trash === 'fencer_fueno')
  assert.deepEqual(removed.orders[1].actions.map(a => a.id), [hoshiko, 'fencer_fueno', 'trickster_taka'])
  assert.equal(removed.last.view.runner.hand.length, 1)
  assert.equal(kept.orders[0].actions.find(a => a.id === act)!.card, 'rig.3')
  assert.equal(kept.orders[1].actions.find(a => a.id === act)!.card, 'rig.2')
  assert.equal(kept.last.view.runner.hand.length, 5)
})

test('Poemu can trash Bling before or after its hosted event expires', () => {
  const trash = sample('bling', p => p.order[0] === 1)
  const expire = sample('bling', p => p.order[0] === 2)
  assert.deepEqual(trash.orders[0].tensor, expire.orders[0].tensor)
  assert.deepEqual(trash.orders[0].actions.map(a => a.id), [hoshiko, 'paladin_poemu', 'bling'])
  assert.deepEqual(trash.focused, [undefined, 'paladin_poemu'])
  assert.deepEqual(expire.focused, [undefined, undefined, 'paladin_poemu'])
  assert.deepEqual(trash.last.state.runner.discard, ['bling', 'steelskin_scarring'])
  assert.deepEqual(expire.last.state.runner.discard, ['steelskin_scarring', 'bling'])
})

test('Steelskin interrupts Maemi, then the earlier Class Act trigger still draws four', () => {
  const { choices, orders, focused, last } = sample('scarring', p => !!p.accept?.includes('steelskin_scarring'))
  assert.deepEqual(focused, [undefined, 'mystic_maemi', 'steelskin_scarring', act, undefined, undefined])
  assert.equal(choices[3].actions.length, 3)
  assert.deepEqual(orders[1].actions.map(a => a.id), [hoshiko, 'bling', act])
  assert.equal(orders[1].view.runner.hand.length, 3)
  assert.equal(last.view.runner.hand.length, 7)
})

test('The Corp resolves Reality Plus before returning to the Runner order', () => {
  for (const reward of ['gain', 'draw']) {
    const { choices, orders } = sample('upkeep', p => p.reward === reward)
    assert.deepEqual(choices.slice(0, 4).map(r => r.side), ['runner', 'runner', 'corp', 'runner'])
    assert.equal(choices[2].actions[choices[2].choice].mode, reward)
    assert.equal(orders[1].view.runner.tags, 1)
    assert.equal(orders[1].view.corp.hand.length, reward === 'draw' ? 7 : 5)
    assert.equal(orders[1].view.corp.credits, reward === 'gain' ? 19 : 17)
  }
})

test('The third Jeitinho ends the game immediately with another trigger still pending', () => {
  const { choices, end } = sample('win', p => p.order[0] === 1)
  assert.deepEqual(choices[0].actions.map(a => a.id), [hoshiko, 'jeitinho'])
  assert.equal(end.winner, 'runner')
  assert.equal(end.winCondition, 'jeitinho')
  assert.equal(end.step, choices[1].step + 1)
  assert.equal(end.state.runner.scored.filter(id => id === 'jeitinho').length, 3)
})
