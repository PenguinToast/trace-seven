import assert from 'node:assert/strict'
import test from 'node:test'
import { validate } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { TEXT_PROFILE } from './tensor.ts'
import { probe, scenarios } from './teia_probe.ts'

type Probe = ReturnType<typeof probe>

function at(p: Probe, step: number) {
  const row = p.rows[step + 1]
  assert.ok(row?.type === 'step' && row.step === step)
  return row
}
function move(p: Probe, step: number) {
  const row = at(p, step)
  return row.actions[row.choice]
}
function ids(list: object[]) {
  return list.map(f => 'id' in f ? f.id : undefined)
}

test('A Teia offers the other remote only after the swap, without showing hidden ice to the Runner', () => {
  for (const plan of scenarios) {
    const p = probe(plan), h = p.rows[0], end = p.rows.at(-1)
    const { run, swaps, offer, replace, boundary } = p.stats
    assert.ok(h.type === 'game' && canPair(h.corp, h.runner))
    assert.equal(h.corp.identity, 'a_teia_ip_recovery')
    assert.deepEqual([...validate(h.corp), ...validate(h.runner)], [])
    assert.equal(move(p, run).server, 'remote1')
    assert.equal(move(p, swaps[0]).id, 'palisade')
    assert.equal(offer, swaps[0] + 1)
    const row = at(p, offer), focus = row.view.focus, chosen = move(p, offer)
    assert.ok(focus && 'id' in focus && focus.id === h.corp.identity)
    assert.equal(row.side, 'corp')
    assert.deepEqual(ids(row.state.servers[3].ice), ['palisade'])
    assert.equal(row.state.run?.phase, plan.card === 'project_yagi_uda' ? 'encounter-ice' :
      plan.card === 'tatu_bola' ? 'movement' : 'approach-ice')
    const final = at(p, boundary)
    assert.equal(final.side, 'runner')
    assert.equal(final.phase, 'action')
    assert.equal(final.state.run, undefined)
    assert.deepEqual(ids(final.view.servers[3].ice), [null])
    assert.ok(end?.type === 'end' && end.truncated && end.step === boundary + 1)
    const other = final.state.servers[4]
    if (plan.variant === 'decline' || plan.variant === 'double') {
      assert.equal(chosen.mode, 'decline')
      assert.deepEqual(ids(other.ice), ['flyswatter'])
      continue
    }
    assert.equal(chosen.installCost, 0)
    assert.equal(chosen.fixedServer, ['new', 'archive'].includes(plan.variant) ? 'new' : 'remote2')
    assert.equal(chosen.id, plan.variant === 'archive' ? 'flyswatter' : plan.variant === 'agenda' ?
      (plan.card === 'tatu_bola' ? 'send_a_message' : 'superconducting_hub') : plan.card === 'tatu_bola' ? 'tatu_bola' : 'tithe')
    const stacked = ['stack', 'replace', 'jack'].includes(plan.variant)
    assert.equal(replace >= 0, stacked)
    if (stacked) assert.equal(move(p, replace).mode === 'decline', plan.variant !== 'replace')
    if (plan.variant === 'replace') assert.ok(final.state.corp.discard.includes('flyswatter'))
    if (plan.variant === 'agenda') assert.deepEqual(ids(other.root), [chosen.id])
    else assert.deepEqual(ids(other.ice), stacked && plan.variant !== 'replace' ? ['flyswatter', chosen.id] : [chosen.id])
  }
})

test('The A Teia install finishes before the Yagi jack-out, and declining expends the trigger for this turn', () => {
  const card = 'project_yagi_uda'
  const take = probe({ card, variant: 'jack' }, true), stay = probe({ card, variant: 'stack' })
  const { replace, jack } = take.stats
  assert.equal(jack[0], replace + 1)
  assert.deepEqual(at(take, jack[0]).state, at(stay, jack[0]).state)
  assert.equal(move(take, jack[0]).answer, true)
  assert.equal(move(stay, jack[0]).answer, false)
  assert.equal(at(take, jack[0] + 1).state.run, undefined)
  assert.equal(at(stay, jack[0] + 1).state.run?.phase, 'movement')
  const h = take.rows[0]
  assert.ok(h.type === 'game' && h.tensorProfile === TEXT_PROFILE)
  assert.ok(take.rows.every(row => row.type !== 'step' || row.tensor?.length))
  const twice = probe({ card, variant: 'double' })
  assert.equal(twice.stats.swaps.length, 2)
  assert.equal(move(twice, twice.stats.offer).mode, 'decline')
  assert.equal(twice.stats.jack[1], twice.stats.swaps[1] + 1)
  assert.equal(move(twice, twice.stats.swaps[1]).id, 'tithe')
})

test('Tatu-Bola pays after installing and Mitra pays before swapping from Archives', () => {
  const p = probe({ card: 'tatu_bola', variant: 'stack' })
  const { swaps, replace, boundary } = p.stats
  const before = at(p, swaps[0]).state.corp.credits
  assert.equal(at(p, replace).state.corp.credits, before)
  assert.equal(at(p, replace + 1).state.corp.credits, before + 4)
  assert.ok(at(p, boundary).state.runner.discard.includes('mayfly'))
  const other = probe({ card: 'mitra_aman', variant: 'archive' }), swap = other.stats.swaps[0]
  assert.equal(move(other, swap).card, 'corp.discard.0')
  assert.equal(at(other, swap).state.corp.credits, at(other, swap - 1).state.corp.credits + 3)
  const offer = at(other, other.stats.offer)
  assert.deepEqual(offer.state.corp.discard, ['mitra_aman', 'tithe'])
  assert.ok(!offer.actions.some(a => a.id === 'tithe'))
})
