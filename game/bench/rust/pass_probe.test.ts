import assert from 'node:assert/strict'
import test from 'node:test'
import { plans, probe } from './pass_probe.ts'

type Ice = { id?: string, hosted?: { id?: string }[] }
function sample(plan: Parameters<typeof probe>[0]) {
  const rows = probe(plan).filter(r => r.type === 'step')
  const prompts = rows.filter(r => r.phase === 'choice' && r.view.run?.phase === 'movement')
  const orders = prompts.filter(r => r.actions[0].trigger === 'passIce')
  const effects = prompts.filter(r => r.view.focus && 'id' in r.view.focus)
  const names = effects.map(r => r.view.focus && 'id' in r.view.focus && r.view.focus.id)
  const encounters = rows.filter(r => r.phase === 'encounter-ice' && r.side === 'runner')
  const access = rows.find(r => r.phase === 'access')!
  const last = rows.at(-1)!.state
  const ice = (server: string, state = last) => state.servers.find(s => s.id === server)!.ice[0] as Ice
  assert.ok(rows.every(row => row.tensor?.length))
  assert.equal(rows.at(-1)!.phase, 'response')
  return { orders, effects, names, encounters, access, last, ice }
}

test('Pichação resolves before the pass credit or tag, even on an unrezzed pass', () => {
  for (const unrezzed of [false, true]) {
    const { effects, encounters, last } = sample({ name: 'credit', unrezzed })
    assert.equal(encounters.length, Number(!unrezzed))
    assert.equal(effects[0].side, 'runner')
    assert.equal(effects[0].state.runner.clicks + 1, last.runner.clicks)
    assert.equal(effects[0].state.corp.credits + Number(!unrezzed), last.corp.credits)
  }
  const tag = sample({ name: 'tag' })
  assert.equal(tag.effects[0].state.runner.tags, 0)
  assert.equal(tag.last.runner.tags, 1)
})

test('Two hosted copies can be ordered independently and only the second click returns a copy', () => {
  for (const last of [false, true]) {
    const s = sample({ name: 'copies', last })
    const order = s.orders[0]
    assert.deepEqual(order.actions.map(a => a.card), ['hq.ice.0.hosted.0', 'hq.ice.0.hosted.1'])
    assert.equal(order.choice, Number(last))
    assert.deepEqual(s.effects.map(r => r.view.runner.clicks), [1, 2])
    assert.equal(s.last.runner.clicks, 3)
    assert.equal(s.ice('hq').hosted?.length, 1)
    assert.equal(s.last.runner.hand.filter(id => id === 'pichacao').length, 1)
  }
})

test('Vertigo checks the remaining clicks after Pichação resolves', () => {
  for (const decline of [false, true]) {
    const { effects, access, last } = sample({ name: 'lock', decline })
    assert.equal(effects[0].view.runner.clicks, 0)
    assert.equal(access.actions[access.choice].access, decline ? 'leave' : 'steal')
    assert.equal(last.runner.points, decline ? 0 : 2)
  }
})

test('Tatu-Bola follows the installation moved by Sipa, including its hosted listener', () => {
  for (const last of [false, true]) {
    const s = sample({ name: 'hosted', last })
    assert.deepEqual(s.orders[0].actions.map(a => a.card), ['rig.0', 'hq.ice.0.hosted.0'])
    assert.deepEqual(s.names, last ? ['pichacao', 'sipa', 'tatu_bola'] : ['sipa', 'pichacao', 'tatu_bola'])
    const swap = s.effects[2]
    assert.equal(swap.side, 'corp')
    assert.equal(s.ice('rd', swap.state).id, 'tatu_bola')
    assert.equal(s.ice('rd', swap.state).hosted?.[0].id, 'pichacao')
    assert.equal(s.ice('rd').id, 'vertigo')
    assert.equal(s.ice('hq').id, 'whitespace')
    assert.equal(s.access.view.run?.server, 'hq')
    assert.equal(s.last.corp.credits, swap.state.corp.credits + 4)
    assert.deepEqual(s.last.runner.discard, ['pichacao'])
  }
})

test('Unavailable Sipa remains orderable but neither swap prompts without a target', () => {
  const one = sample({ name: 'noOther' })
  assert.deepEqual(one.orders[0].actions.map(a => a.id), ['sipa', 'pichacao'])
  assert.deepEqual(one.names, ['pichacao', 'tatu_bola'])
  const none = sample({ name: 'empty' })
  assert.deepEqual(none.names, [])
  assert.equal(none.ice('hq').id, 'tatu_bola')
  assert.equal(none.last.corp.credits, 5)
})

test('Sisyphus repeats an encounter without repeating a pass, then resumes pending rewards', () => {
  for (const last of [false, true]) {
    const s = sample({ name: 'repeat', last, cost: last ? 'trash' : 'pay' })
    assert.deepEqual(s.names, ['pichacao', 'sisyphus_protocol'])
    assert.deepEqual(s.orders[0].actions.map(a => a.card), ['hq.ice.0', 'corp.scored.0'])
    assert.equal(s.effects[1].view.corp.credits, s.effects[0].view.corp.credits + Number(!last))
    assert.equal(s.encounters.length, 2)
    assert.equal(s.last.corp.credits, s.effects[0].view.corp.credits + (last ? 3 : 2))
  }
  const two = sample({ name: 'twice', last: true })
  assert.deepEqual(two.orders.map(r => r.actions.map(a => a.card)), [
    ['hq.ice.0', 'corp.scored.0', 'corp.scored.1'], ['hq.ice.0', 'corp.scored.0'],
  ])
  assert.equal(two.encounters.length, 3)
  assert.ok(two.orders[0].step < two.encounters[1].step && two.encounters[1].step < two.orders[1].step)
  assert.equal(two.last.corp.credits, two.orders[0].state.corp.credits + 3)
})

test('Phonêutria still matches alongside Sisyphus when the grip is too short for a tag', () => {
  const { orders, last } = sample({ name: 'short', cost: 'decline' })
  assert.deepEqual(orders[0].actions.map(a => a.id), ['phoneutria', 'sisyphus_protocol'])
  assert.equal(orders[0].state.runner.hand.length, 3)
  assert.equal(last.runner.tags, 0)
})

test('Ending a run inside a repeated encounter preserves the other matched pass ability', () => {
  const cases = plans.filter(p => p.name === 'forcedEnd')
  assert.equal(cases.length, 4)
  for (const plan of cases) {
    const rows = probe(plan).filter(r => r.type === 'step')
    const [order] = rows.filter(r => r.actions[0].trigger === 'passIce')
    assert.deepEqual(order.actions.map(a => a.card), ['corp.scored.0', 'corp.scored.1'])
    assert.equal(order.choice, Number(!!plan.last))
    const offers = rows.filter(r => r.actions[0].pickPurpose === 'mode')
    assert.equal(offers.length, 2)
    for (const row of offers) {
      assert.equal(row.view.run?.phase, 'movement')
      assert.equal(row.side, 'corp')
      const ice = row.view.servers.find(s => s.id === 'hq')!.ice[0]
      assert.deepEqual('subs' in ice && ice.subs, [[0, 1], [0, 1]])
      assert.deepEqual(row.actions.map(a => a.mode), ['decline', 'pay', 'trash'])
    }
    assert.deepEqual(offers.map(r => r.actions[r.choice].mode), [plan.declineFirst ? 'decline' : 'pay', plan.cost])
    assert.deepEqual(offers.map(r => r.view.runner.credits), plan.declineFirst ? [7, 7] : [7, 4])
    const encounters = rows.filter(r => r.phase === 'encounter-ice' && r.side === 'runner')
    assert.deepEqual(encounters.map(r => r.view.runner.credits), [10, 7])
    assert.equal(offers[1].step > encounters[1].step, !plan.declineFirst)
    assert.ok(!rows.some(r => r.phase === 'movement' || r.phase === 'access'))
    const last = rows.at(-1)!
    assert.equal(last.phase, 'response')
    assert.equal(last.side, 'runner')
    assert.ok(!last.view.run)
    assert.equal(last.state.runner.credits, 4)
    assert.equal(last.state.corp.credits, order.state.corp.credits - 1 - Number(!plan.declineFirst && plan.cost === 'pay'))
    assert.equal(last.state.corp.discard.length, order.state.corp.discard.length + Number(plan.cost === 'trash'))
  }
})
