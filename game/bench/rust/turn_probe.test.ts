import assert from 'node:assert/strict'
import test from 'node:test'
import { probe } from './turn_probe.ts'

type Plan = Parameters<typeof probe>[0]
function sample(name: Plan['name'], order: number[], variant?: Plan['variant']) {
  const rows = probe({ name, order, variant }).filter(r => r.type === 'step')
  const orders = rows.filter(r => r.actions[0].pickPurpose === 'order')
  return {
    rows, last: rows.at(-1)!, orders, windows: orders.map(r => r.actions[0].trigger),
    paths: orders.map(r => r.actions.map(a => a.card)),
  }
}
const phys = 'physarum_entangler', heli = 'heliamphora'
const hosts = ['hq.ice.0.hosted.0', 'rig.1']
type Pieces = { id?: string, counters?: { virus?: number, power?: number } }[]
function viruses(rig: Pieces, card: string) {
  return rig.find(p => p.id === card)?.counters?.virus
}

test('Alarm Clock pauses the start window, including during a successful-run order', () => {
  for (const i of [0, 1]) {
    const { last, paths, windows } = sample('nested', [1, i, i])
    assert.deepEqual(windows, ['turnStart', 'success', 'turnStart'])
    assert.deepEqual(paths, [
      ['runner.identity', 'rig.0', 'rig.1'],
      ['rig.2', 'hq.ice.0.hosted.0'],
      ['runner.identity', 'rig.1'],
    ])
    assert.equal(viruses(last.state.rig, 'leech'), 1)
    assert.equal(last.state.runner.credits, 3)
    assert.equal(last.state.runner.clicks, 2)
  }
  const fight = sample('alarm', [1, 1], 'fight')
  assert.equal(fight.last.state.runner.clicks, 4)
  assert.equal(viruses(fight.last.state.rig, 'leech'), undefined)
})

test('Flyswatter clears viruses before its purge order and rebases surviving start triggers', () => {
  for (const i of [0, 1]) {
    const { orders, paths, windows, last } = sample('inside', [1, i, i])
    assert.deepEqual(windows, ['turnStart', 'purge', 'turnStart'])
    assert.deepEqual(paths, [['runner.identity', 'rig.0', 'rig.2'], hosts, ['runner.identity', 'rig.1']])
    assert.equal(viruses(orders[1].state.rig, 'fermenter'), 0)
    assert.deepEqual(last.state.runner.discard, i ? [heli, phys] : [phys, heli])
    assert.equal(viruses(last.state.rig, 'fermenter'), 1)
    const basic = sample('purge', [i])
    assert.equal(basic.last.phase, 'response')
    assert.deepEqual(basic.paths, [['hq.ice.0.hosted.0', 'rig.0']])
    assert.deepEqual(basic.last.state.runner.discard, last.state.runner.discard)
  }
  const before = sample('inside', [2, 1, 0])
  const skip = sample('inside', [1, 0], 'skip')
  assert.equal(viruses(before.last.state.rig, 'fermenter'), 0)
  assert.equal(viruses(skip.last.state.rig, 'fermenter'), 2)
})

test('Mavirus waits for both purge listeners before damage, access and the interrupted turn', () => {
  for (const i of [0, 1]) {
    const { rows, windows, orders, last } = sample('mavirus', [1, i, i, 0], 'bypass')
    assert.deepEqual(windows, ['turnStart', 'encounter', 'purge', 'turnStart'])
    const purge = orders[2]
    assert.deepEqual(purge.state.runner.discard, [])
    assert.equal(rows[purge.step - 1].side, 'corp')
    assert.equal(rows[purge.step + 1].phase, 'access')
    assert.deepEqual(rows[purge.step + 1].state.runner.discard, [...(i ? [heli, phys] : [phys, heli]), 'carpe_diem'])
    assert.equal(viruses(last.state.rig, 'fermenter'), 1)
    assert.equal(last.state.runner.clicks, 2)
  }
  const skip = sample('mavirus', [1, 0], 'decline')
  assert.deepEqual(skip.windows, ['turnStart', 'turnStart'])
  assert.deepEqual(skip.last.state.runner.discard, ['carpe_diem'])
})

test('Two Underdome copies resolve before discards and trash themselves if no ice was rezzed', () => {
  const draw = sample('action', [1])
  assert.deepEqual(draw.windows, ['actionEnd'])
  assert.deepEqual(draw.paths, [['rig.0', 'rig.1']])
  const discard = draw.rows.filter(r => r.actions[0].pickPurpose === 'discard')
  assert.deepEqual(discard.map(r => r.state.runner.hand.length), [7, 7])
  assert.equal(draw.last.state.runner.hand.length, 5)
  assert.equal(sample('action', [0], 'remove').last.state.runner.hand.length, 3)
  const noRez = sample('action', [0], 'noRez')
  assert.deepEqual(noRez.last.state.runner.discard, ['underdome_irregulars', 'underdome_irregulars'])
  assert.equal(noRez.last.state.rig.length, 0)
})

test('Mercia installs and moves before or after the Nebula payout', () => {
  for (const i of [0, 1]) {
    const { rows, paths, last } = sample('mercia', [i], 'move')
    assert.deepEqual(paths, [['corp.identity', 'rd.root.0']])
    const install = rows.find(r => r.actions[0].pickPurpose === 'install')!
    assert.equal(install.view.corp.credits, i ? 8 : 9)
    const hq = last.state.servers.find(s => s.id === 'hq')!
    assert.equal(hq.ice.length, 1)
    assert.equal(hq.root.length, 1)
    assert.equal(last.state.corp.credits, 9)
  }
})

test('Steelskin interrupts Clearinghouse before the Corp can select its next turn-start ability', () => {
  const { paths, rows, orders, last } = sample('start', [1, 0])
  assert.deepEqual(paths, [
    ['corp.identity', 'remote1.root.0', 'remote2.root.0'],
    ['corp.identity', 'remote2.root.0'],
  ])
  const steel = rows[orders[1].step - 1]
  assert.equal(steel.side, 'runner')
  assert.deepEqual(steel.state.runner.discard, ['steelskin_scarring'])
  assert.equal(orders[1].state.runner.hand.length, 6)
  assert.equal(last.state.corp.hand.length, 6)
})

test('Corp turn-end movement preserves the other sources and Nihilo resolves a tag reaction', () => {
  const moved = sample('end', [1, 0], 'move')
  assert.deepEqual(moved.windows, ['turnEnd', 'turnEnd'])
  assert.deepEqual(moved.paths, [
    ['corp.identity', 'rd.root.0', 'remote1.root.0'], ['corp.identity', 'remote1.root.0'],
  ])
  const root: Pieces = moved.last.state.servers.find(s => s.id === 'remote1')!.root
  assert.deepEqual(root.map(p => p.id), ['phat_gioan_baotixita', 'adrian_seis'])
  assert.equal(root[0].counters?.power, 1)
  const draw = sample('tag', [0], 'draw'), gain = sample('tag', [1])
  assert.equal(draw.last.state.runner.tags, 1)
  assert.equal(draw.last.state.corp.badPub, 1)
  assert.equal(draw.last.state.corp.hand.length, gain.last.state.corp.hand.length + 2)
  assert.equal(gain.last.state.corp.credits, draw.last.state.corp.credits + 2)
})
