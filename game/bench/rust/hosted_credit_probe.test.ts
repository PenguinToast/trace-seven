import assert from 'node:assert/strict'
import test from 'node:test'
import { validate } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { probe } from './hosted_credit_probe.ts'

function play(name: string, branch: 'use' | 'pass', tensors = false) {
  const { rows, funding } = probe(name, branch, tensors)
  const header = rows[0], end = rows.at(-1)!
  assert.ok(header.type === 'game' && canPair(header.corp, header.runner))
  for (const deck of [header.corp, header.runner]) assert.deepEqual(validate(deck), [])
  const steps = rows.filter(row => row.type === 'step')
  assert.ok(end.type === 'end' && end.truncated && end.step === steps.length)
  assert.ok(!tensors || steps.every(row => row.tensor?.length))
  const last = steps.at(-1)!
  const rig = last.view.rig as { id: string; counters?: { power?: number; credit?: number } }[]
  return { steps, funding, last, rig }
}

test('Companions pay only for the matching costs and retain unused credits', () => {
  for (const [name, source, cost, amount] of [
    ['fencer', 'fencer_fueno', 3, 2],
    ['taka', 'trickster_taka', 1, 1],
    ['poemu', 'paladin_poemu', 1, 1],
    ['maemi', 'mystic_maemi', 5, 1],
  ] as const) {
    const use = play(name, 'use'), pass = play(name, 'pass')
    assert.deepEqual(use.funding.map(f => [f.source, f.cost, f.pick]), [[source, cost, amount]])
    assert.equal(use.rig[0].counters?.credit, 0)
    assert.equal(pass.rig[0].counters?.credit, amount)
    assert.equal(use.last.view.runner.credits - pass.last.view.runner.credits, amount)
    if (name === 'fencer') {
      const payment = use.steps[use.funding[0].step]
      assert.equal(payment.view.run?.phase, 'breach')
      assert.ok(payment.view.runner.scored.includes('superconducting_hub'))
      // One stolen-agenda credit plus a start credit, unavailable on the approach.
      assert.ok(use.steps.some(s => s.phase === 'encounter-ice' && s.view.run?.server === 'rd'))
    }
    if (name === 'poemu') assert.deepEqual(use.rig.slice(1).map(f => f.id), ['rent_rioters', 'fermenter'])
  }
})

test('Penumbral Toolkit discounts after HQ and trashes on the last credit during an automatic break', () => {
  const normal = play('discount', 'pass'), cheaper = play('discount', 'use')
  assert.equal(cheaper.last.view.runner.credits - normal.last.view.runner.credits, 2)
  assert.equal(cheaper.rig[0].counters?.credit, 4)
  const use = play('penumbral', 'use'), pass = play('penumbral', 'pass')
  assert.deepEqual(use.funding.map(f => [f.cost, f.pick]), [[1, 1], [1, 1], [1, 1], [2, 1]])
  assert.equal(use.last.phase, 'movement')
  assert.deepEqual(use.rig.map(p => p.id), ['marjanah'])
  assert.deepEqual(use.last.view.runner.discard, ['penumbral_toolkit'])
  assert.equal(pass.rig[0].counters?.credit, 4)
  assert.equal(use.last.view.runner.credits - pass.last.view.runner.credits, 4)
})

test('Keiko and The Twinning react once between payments, and Touchstone powers The Back only when spent', () => {
  const use = play('keiko', 'use', true), pass = play('keiko', 'pass')
  const orders = use.steps.filter(s => s.actions[0].trigger === 'spendInstalled')
  assert.equal(orders.length, 1)
  assert.deepEqual(orders[0].actions.map(a => a.id), ['keiko', 'the_twinning'])
  assert.ok(use.funding[0].step < orders[0].step && orders[0].step < use.funding[1].step)
  assert.equal(use.rig[3].counters?.power, 1)
  assert.equal(use.last.view.runner.credits - pass.last.view.runner.credits, 4)
  assert.ok(pass.steps.every(s => s.actions[0].trigger !== 'spendInstalled'))
  assert.equal(pass.rig[1].counters?.credit, 3)
  const hardware = play('hardware', 'use'), saved = play('hardware', 'pass')
  assert.equal(hardware.rig[1].counters?.power, 1)
  assert.equal(saved.rig[1].counters?.power ?? 0, 0)
  assert.equal(saved.rig[0].counters?.credit, 1)
})

test('Shackleton can ask again after a decline, while accepting causes exactly four sampled hits', () => {
  const use = play('shackleton', 'use'), pass = play('shackleton', 'pass')
  const offers = (r: typeof use) => r.steps.filter(s =>
    s.view.focus && 'id' in s.view.focus && s.view.focus.id === 'shackleton_grid')
  assert.equal(offers(use).length, 1)
  assert.equal(offers(pass).length, 2)
  assert.deepEqual(use.steps[offers(use)[0].step + 1].chance.map(([n]) => n), [4, 3, 2, 1])
  assert.equal(use.last.view.runner.discard.length, 4)
  assert.equal(pass.last.view.runner.discard.length, 0)
})

test('Each companion has its own turn-end cost at three credits', () => {
  for (const name of ['fencer', 'taka', 'poemu', 'maemi']) {
    const use = play(name + '-upkeep', 'use'), pass = play(name + '-upkeep', 'pass')
    assert.equal(use.rig[0].counters?.credit, 3)
    assert.ok(pass.last.view.runner.discard.includes(use.rig[0].id))
    if (name === 'fencer') assert.equal(use.last.view.runner.credits, pass.last.view.runner.credits - 1)
    if (name === 'taka') assert.equal(use.last.view.runner.tags, 1)
    if (name === 'poemu') assert.deepEqual(use.last.view.runner.discard, ['the_twinning'])
    if (name === 'maemi') assert.deepEqual(use.last.chance.map(([n]) => n), [4])
  }
})

test('Steal and turn triggers are ordered, and trashing a pending companion cancels its upkeep', () => {
  const use = play('paired-upkeep', 'use'), pass = play('paired-upkeep', 'pass')
  const order = use.steps.filter(s => s.actions[0].pickPurpose === 'order')
  assert.deepEqual(order.map(s => s.actions[0].trigger), ['steal', 'turnStart', 'turnStart', 'turnEnd'])
  assert.equal(order[0].view.accessing?.id, 'superconducting_hub')
  assert.deepEqual(use.rig.map(p => p.id), ['paladin_poemu'])
  assert.deepEqual(use.last.view.runner.discard, ['trickster_taka'])
  assert.deepEqual(pass.last.view.runner.discard, ['paladin_poemu', 'trickster_taka'])
})

test('Random grip trash offers the trashed event before ending the turn', () => {
  for (const name of ['strike-upkeep', 'steelskin-upkeep']) {
    const use = play(name, 'use'), pass = play(name, 'pass')
    const offer = use.steps.at(-2)!
    assert.deepEqual(offer.chance.map(([n]) => n), [4])
    assert.deepEqual(offer.actions.map(a => a.answer), [true, false])
    assert.deepEqual(use.last.view.runner.discard, pass.last.view.runner.discard)
    assert.ok(offer.view.focus && 'id' in offer.view.focus)
    assert.equal(offer.view.focus.id, use.last.view.runner.discard[0])
    if (name === 'strike-upkeep') assert.equal(use.last.view.runner.credits - pass.last.view.runner.credits, 2)
    else {
      const before = pass.last.state.runner.deck, after = use.last.state.runner.deck
      assert.ok(Array.isArray(before) && Array.isArray(after))
      assert.equal(before.length - after.length, 2)
    }
  }
})

test('Hardware spending and empty-credit trash wait for the manual reaction order', () => {
  for (const name of ['hardware-order', 'empty-order']) {
    const hardware = name === 'hardware-order'
    const use = play(name, 'use', true), pass = play(name, 'pass')
    const order = use.steps.at(-2)!
    assert.deepEqual(order.actions.map(a => [a.id, a.trigger]), hardware
      ? [['the_back', 'usedHardware'], ['the_twinning', 'spendInstalled']]
      : [['the_twinning', 'spendInstalled'], ['penumbral_toolkit', 'empty']])
    assert.equal(order.view.focus, undefined)
    assert.equal(order.view.accessing?.id, hardware ? 'regolith_mining_license' : 'ubiquitous_vig')
    const rig = order.view.rig as typeof use.rig
    assert.equal(rig[hardware ? 1 : 0].counters?.credit, 0)
    assert.ok(rig.every(p => !p.counters?.power))
    assert.deepEqual([order.choice, pass.steps.at(-2)?.choice], [0, 1])
    assert.deepEqual(use.last.state, pass.last.state)
    assert.equal(use.rig.at(-1)?.counters?.power, 1)
    if (hardware) assert.equal(use.rig[0].counters?.power, 1)
    else assert.deepEqual(use.last.view.runner.discard, ['penumbral_toolkit'])
  }
})
