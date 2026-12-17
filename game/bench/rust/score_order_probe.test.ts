import assert from 'node:assert/strict'
import test from 'node:test'
import { plans, probe } from './score_order_probe.ts'

type Plan = Parameters<typeof probe>[0]
const precision = 'haas_bioroid_precision_design', lamp = 'lamplighter', office = 'offworld_office'
const word = 'word_on_the_street', azef = 'azef_protocol', big = 'big_deal'

function sample(name: Plan['name'], select: (p: Plan) => boolean = () => true) {
  const rows = probe([...plans()].find(p => p.name === name && select(p))!)
  const steps = rows.filter(r => r.type === 'step')
  const last = steps.at(-1)!, end = rows.at(-1)!
  assert.equal(end.type, 'end')
  const choices = steps.filter(r => r.view.turn === last.view.turn && r.phase === 'choice')
  const orders = choices.filter(r => r.actions[0].trigger === 'score')
  const focus = (id: string) => choices.find(r => r.view.focus && 'id' in r.view.focus && r.view.focus.id === id)
  return { choices, orders, focus, last, end }
}

test('Lamplighter can make an initially empty Precision Design recovery available', () => {
  const trash = sample('lamp', p => p.corp![0] === 2)
  const skip = sample('lamp', p => p.corp![0] === 1)
  assert.deepEqual(trash.orders[0].tensor, skip.orders[0].tensor)
  assert.deepEqual(trash.orders[0].view.corp.discard, [])
  assert.deepEqual(trash.orders[0].actions.map(a => a.card),
    ['corp.scored.0', 'corp.identity', 'remote1.ice.0', 'remote1.root.0'])
  assert.deepEqual(trash.orders.map(o => o.side), ['corp', 'corp', 'corp', 'runner'])
  assert.equal(trash.focus(precision)!.actions[0].id, lamp)
  assert.equal(skip.focus(precision), undefined)
  assert.ok(trash.last.view.corp.hand.includes(lamp))
  assert.deepEqual(skip.last.view.corp.discard, [lamp])
  for (const { last } of [trash, skip]) {
    const grid = last.view.servers.find(s => s.id === 'remote1')!.root[0]
    assert.deepEqual('counters' in grid && grid.counters, { power: 2 })
  }
})

test('Runner replacement cancels the pending Nanuq listener before its slot is reused', () => {
  const { orders, last } = sample('runner', p => p.runner![0] === 1)
  assert.deepEqual(orders.map(o => o.side), ['corp', 'runner'])
  assert.deepEqual(orders[1].actions.map(a => a.id), ['tao_salonga_telepresence_magician', 'pantograph', 'nanuq'])
  assert.deepEqual(last.view.runner.other, ['nanuq'])
  assert.ok('id' in last.view.rig[1] && last.view.rig[1].id === 'propeller')
})

test('Poétri joins at zero cards, but only installing before the Hub draw exhausts two-card R&D', () => {
  const poetri = 'poetri_luxury_brands_all_the_rage'
  const empty = sample('tiny', p => p.rd === 0 && p.corp![0] === 1)
  assert.deepEqual(empty.orders[0].actions.map(a => a.id), ['superconducting_hub', poetri])
  assert.equal(empty.focus(poetri), undefined)
  const hub = sample('tiny', p => p.rd === 2 && p.corp![0] === 0)
  const install = sample('tiny', p => p.rd === 2 && p.corp![0] === 1)
  assert.deepEqual(hub.orders[0].tensor, install.orders[0].tensor)
  assert.equal(hub.last.view.corp.deck, 0)
  assert.equal(hub.focus(poetri), undefined)
  assert.equal(hub.end.winner, null)
  assert.equal(install.focus('superconducting_hub')!.view.corp.deck, 1)
  assert.equal(install.end.winCondition, 'exhaustion')
  assert.equal(install.end.winner, 'runner')
})

test('Big Deal waits for both sides before ending the action phase', () => {
  for (const thule of [false, true]) {
    const { orders, focus, last } = sample('message', p => !!p.thule === thule && !!p.rez)
    assert.deepEqual(orders.map(o => o.side), thule ? ['runner'] : ['corp', 'runner'])
    for (const id of ['send_a_message', 'pantograph']) {
      const prompt = focus(id)!
      assert.deepEqual(prompt.state.corp.other, [big])
      assert.equal(prompt.view.corp.clicks, 1)
    }
    assert.equal(last.phase, 'end-window')
    assert.equal(last.view.corp.clicks, 0)
  }
})

test('A winning score interrupts Big Deal before the score menu and click loss', () => {
  const { orders, last, end } = sample('victory')
  assert.equal(orders.length, 0)
  assert.equal(last.actions[last.choice].answer, true)
  assert.equal(end.winner, 'corp')
  assert.equal(end.state.corp.clicks, 1)
  assert.deepEqual(end.state.corp.scored, [office, office, 'send_a_message'])
})

test('Word is a cost before Azef trash on a fresh install, a reaction after damage on an older one', () => {
  for (const lethal of [false, true]) {
    const fresh = sample('sameTurn', p => p.lethal === lethal)
    const older = sample('priorTurn', p => p.lethal === lethal)
    assert.deepEqual(fresh.focus(azef)!.view.corp.scored, [word])
    assert.equal(fresh.focus(azef)!.view.corp.points, -1)
    assert.deepEqual(fresh.end.state.corp.scored, [word, azef])
    assert.equal(fresh.end.state.corp.points, 1)
    assert.deepEqual(older.focus(azef)!.view.corp.scored, [])
    assert.deepEqual(older.end.state.corp.scored, [azef])
    for (const result of [fresh, older]) assert.equal(result.end.winCondition, lethal ? 'flatline' : null)
    assert.equal(older.end.state.runner.credits - older.focus(azef)!.view.runner.credits, lethal ? 0 : 4)
    if (!lethal) {
      assert.equal(fresh.end.state.runner.hand.length, 0)
      assert.equal(older.end.state.runner.hand.length, 1)
    }
  }
})
