import assert from 'node:assert/strict'
import test from 'node:test'
import { probe } from './steal_listener_probe.ts'

function game(plan: Parameters<typeof probe>[0]) {
  const steps = probe(plan).filter(r => r.type === 'step')
  const state = steps.at(-1)!.state
  const rig = state.rig as { id: string; counters?: { credit?: number; power?: number } }[]
  const orders = steps.filter(r => r.actions[0].trigger === 'steal')
  return { state, rig, orders }
}

test('Only the first steal gives Cacophony power, but Daeg can charge on either steal', () => {
  for (const reverse of [false, true]) {
    const { state, rig, orders } = game({ name: 'first', reverse })
    assert.deepEqual(state.runner.scored, ['offworld_office', 'superconducting_hub'])
    assert.equal(orders.length, 1)
    assert.deepEqual(orders[0].actions.map(a => a.id), ['cacophony', 'daeg_first_net_cat'])
    assert.equal(rig[0].counters?.power, reverse ? 2 : 3)
  }
})

test('Nanuq leaving before a companion resolves changes the rig slot, preserving the recipient', () => {
  for (const reverse of [false, true]) {
    const { state, rig, orders } = game({ name: 'remove', reverse })
    assert.deepEqual(orders[1].actions.map(a => a.card), ['rig.0', 'rig.1'])
    assert.equal(orders[1].actions[0].id, reverse ? 'nanuq' : 'fencer_fueno')
    assert.deepEqual(state.runner.other, ['nanuq'])
    assert.deepEqual(rig.map(p => [p.id, p.counters?.credit]), [
      ['fencer_fueno', 1], ['daeg_first_net_cat', undefined],
    ])
    assert.deepEqual(game({ name: 'income', reverse }).rig.map(p => p.counters?.credit), [1, 1, 1])
  }
})

test('Pantograph can supply a new charge target without adding another steal listener', () => {
  for (const reverse of [false, true]) {
    const { rig } = game({ name: 'install', reverse, target: 'propeller' })
    assert.equal(rig[2].counters?.power, reverse ? 4 : 5)
  }
  const { state, rig, orders } = game({ name: 'install', reverse: false, target: 'nanuq' })
  assert.equal(orders.length, 1)
  assert.equal(rig[2].id, 'nanuq')
  assert.equal(state.runner.credits, 0)
  assert.deepEqual(state.runner.other, [])
})
