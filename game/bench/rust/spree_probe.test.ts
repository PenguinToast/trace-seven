import assert from 'node:assert/strict'
import test from 'node:test'
import { probe, scenarios } from './spree_probe.ts'
import { TEXT_PROFILE } from './tensor.ts'

type Probe = ReturnType<typeof probe>
function at(p: Probe, step: number) {
  const row = p.rows[step + 1]
  assert.ok(row.type === 'step' && row.step === step)
  return row
}
function chosen(p: Probe, step: number) {
  const row = at(p, step)
  return row.actions[row.choice]
}
function active(p: Probe, step: number) {
  return at(p, step).actions.some(a => a.kind === 'ability' && a.id === 'spree')
}

test('Spree remains playable without ice, but its ability needs a host on the attacked server', () => {
  for (const plan of scenarios) {
    const p = probe(plan.name, true), { play, server, boundary } = p.stats
    const h = p.rows[0], end = p.rows.at(-1)
    assert.ok(h.type === 'game' && h.tensorProfile === TEXT_PROFILE)
    assert.equal(h.corp.format, 'standard')
    assert.equal(h.runner.format, 'standard')
    assert.equal(chosen(p, play).id, 'spree')
    assert.equal(chosen(p, server).mode, plan.name === 'empty' ? 'remote2' : 'remote1')
    assert.equal(active(p, server + 1), plan.name !== 'empty')
    if (plan.name === 'empty') {
      for (let i = server; i < boundary; i++) assert.equal(active(p, i), false)
    }
    const settled = at(p, boundary)
    assert.equal(settled.side, 'runner')
    assert.equal(settled.phase, 'action')
    assert.equal(settled.view.run, undefined)
    assert.ok(settled.state.runner.discard.includes('spree'))
    assert.deepEqual(settled.view.runner.other, [])
    assert.ok(end?.type === 'end' && end.truncated && end.step === boundary + 1)
  }
})

test('Spree spends three counters on distinct moves, updates the host address and keeps unrezzed ice hidden', () => {
  const p = probe('triple'), { activations, hosts } = p.stats
  assert.equal(activations.length, 3)
  assert.deepEqual(activations.map(i => chosen(p, i + 1).card),
    ['hq.ice.0.hosted.0', 'remote1.ice.1.hosted.0', 'remote1.ice.0.hosted.0'])
  assert.deepEqual(hosts.map(i => chosen(p, i).card), ['remote1.ice.1', 'remote1.ice.0', 'remote1.ice.1'])
  for (const [i, step] of activations.entries()) {
    assert.equal(chosen(p, step).card, 'runner.other.0')
    assert.equal(hosts[i], step + 2)
    assert.deepEqual(at(p, hosts[i]).actions.map(a => [a.pickPurpose, a.card, a.id]),
      [['hostOnIce', 'remote1.ice.0', undefined], ['hostOnIce', 'remote1.ice.1', undefined]])
    assert.equal(active(p, hosts[i] + 1), i < 2)
  }
  const duplicate = probe('duplicate'), pick = duplicate.stats.activations[0] + 1
  assert.deepEqual(at(duplicate, pick).actions.map(a => a.card), ['hq.ice.0.hosted.0', 'hq.ice.0.hosted.1'])
  assert.equal(chosen(duplicate, pick).card, 'hq.ice.0.hosted.1')
})

test('Physarum can bypass only if moved before the encounter, and charging it remains optional', () => {
  for (const timing of ['initiation', 'movement', 'rezzed', 'decline', 'encounter']) {
    const p = probe(timing), { activations, hosts, bypass, rez, boundary } = p.stats
    const early = timing === 'initiation' || timing === 'movement'
    assert.equal(activations[0] < rez, early)
    assert.equal(chosen(p, hosts[0]).id, early ? undefined : 'whitespace')
    const pay = timing !== 'decline' && timing !== 'encounter'
    if (timing === 'encounter') {
      assert.equal(at(p, activations[0]).view.run?.phase, 'encounter-ice')
      assert.equal(bypass, -1)
    } else {
      assert.ok(bypass > hosts[0])
      assert.equal(chosen(p, bypass).answer, pay)
    }
    // Paying 2 bypasses Whitespace. Otherwise its first subroutine takes 3.
    assert.equal(at(p, boundary).state.runner.credits, pay ? 3 : 2)
  }
})
