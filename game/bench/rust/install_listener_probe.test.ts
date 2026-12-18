import assert from 'node:assert/strict'
import test from 'node:test'
import { probe } from './install_listener_probe.ts'

function game(name: Parameters<typeof probe>[0]['name'], reverse = false) {
  const rows = probe({ name, reverse }).filter(r => r.type === 'step')
  const orders = rows.filter(r => r.actions[0].trigger === 'install')
  const last = rows.at(-1)!
  assert.equal(last.phase, 'response')
  return { rows, orders, state: last.state }
}

test('A delayed heap listener orders with hardware and program installs without displacing the intrinsic trigger', () => {
  for (const reverse of [false, true]) {
    const { orders, state } = game('groove', reverse)
    const triples = orders.filter(r => r.actions.length === 3)
    assert.deepEqual(triples.map(r => r.actions.map(a => a.card)), [
      ['runner.identity', 'rig.0', 'runner.discard.0'],
      ['rig.2', 'rig.0', 'runner.discard.0'],
    ])
    assert.deepEqual(triples.map(r => r.choice), reverse ? [2, 2] : [0, 0])
    assert.deepEqual(state.rig.map(p => (p as { counters?: { power?: number } }).counters?.power), [2, undefined, 4])
    assert.deepEqual([state.runner.credits, state.runner.hand.length], reverse ? [0, 4] : [3, 1])
  }
})

test('The first virus opens one sabotage choice on the Corp side, while Cookbook sees both installs', () => {
  for (const reverse of [false, true]) {
    const { rows, orders, state } = game('sabotage', reverse)
    assert.deepEqual(orders.map(r => r.actions.map(a => a.id)), [
      ['avgustina_ivanovskaya', 'cookbook'], ['fermenter', 'cookbook'],
    ])
    const trashChoices = rows.filter(r => r.actions[0].pickPurpose === 'trash')
    assert.equal(trashChoices.length, 1)
    const [trash] = trashChoices
    assert.equal(trash.side, 'corp')
    assert.equal(trash.step - orders[0].step, reverse ? 2 : 1)
    assert.equal(state.corp.hand.length, reverse ? 5 : 4)
    assert.equal(state.corp.discard.length, 2)
    const viruses = state.rig.slice(2) as { counters?: { virus?: number } }[]
    assert.deepEqual(viruses.map(p => p.counters?.virus ?? 0), reverse ? [0, 1] : [1, 2])
  }
})

test('Topan makes a paid program eligible for Bling and deals damage in the chosen order', () => {
  for (const reverse of [false, true]) {
    const { rows, orders, state } = game('host', reverse)
    assert.deepEqual(orders[0].actions.map(a => a.card), ['runner.identity', 'rig.0'])
    const offer = rows[orders[0].step + 1]
    assert.equal((offer.view.focus as { id: string }).id, 'bling')
    assert.equal(offer.state.runner.discard.length, reverse ? 0 : 1)
    assert.equal(state.runner.discard.length, 1)
    assert.equal((state.rig[0] as { hosted?: unknown[] }).hosted?.length ?? 0, reverse ? 0 : 1)
  }
})

test('First-install flags advance before later installs on the same turn', () => {
  const { rows, state } = game('discount')
  const plays = rows.map(r => r.actions[r.choice]).filter(a => a.kind === 'play')
  assert.deepEqual(plays.map(a => [a.id, a.creditCost]), [
    ['cybertrooper_talut', 1], ['cezve', 2], ['revolver', 2],
  ])
  assert.equal((state.rig[2] as { strength: number }).strength, 3)
  // Keiko itself qualifies as the first companion. Fencer grants no second credit.
  const companion = game('companion')
  const afterInstall = companion.rows.filter(r => r.phase === 'response' && r.side === 'runner' && r.state.rig.length)
  assert.deepEqual(afterInstall.map(r => r.state.runner.credits), [3, 3])
})
