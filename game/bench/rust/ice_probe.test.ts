import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, cardLegality, validate } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { extra, ice, probe } from './ice_probe.ts'
import { TEXT_PROFILE } from './tensor.ts'

type Probe = ReturnType<typeof probe>

function at(p: Probe, index: number) {
  const row = p.rows[index + 1]
  assert.ok(row?.type === 'step' && row.step === index, p.id + ' step ' + index)
  return row
}

function selected(p: Probe, index: number) {
  const row = at(p, index)
  return row.actions[row.choice]
}

function defense(p: Probe, step: number, site = 'archives') {
  return at(p, step).state.servers.find(s => s.id === site)!.ice[0] as {
    id: string; strength: number; counters?: { virus: number }; facedown?: boolean; subs: number[][]
  } | undefined
}

test('Every ICE print has a legal Open facecheck including encounter end and a post-run decision', () => {
  const expected = Object.values(cards).filter(c => c.type === 'ice' && c.side === 'corp')
  assert.deepEqual(ice, expected.map(c => c.id).sort())
  assert.ok(expected.some(c => cardLegality(c, 'standard') === 'banned'))
  for (const id of ice) {
    const p = probe(id), header = p.rows[0], end = p.rows.at(-1)
    assert.equal(p.blocked, '', id)
    assert.equal(p.banned, cardLegality(cards[id], 'standard') === 'banned')
    assert.ok(header.type === 'game' && header.target === id && header.suite === 'facecheck')
    assert.ok(canPair(header.corp, header.runner))
    for (const deck of [header.corp, header.runner]) {
      assert.equal(deck.format, 'open')
      assert.deepEqual(validate(deck), [], id)
    }
    assert.ok(p.install < p.attack && p.attack < p.approach && p.approach < p.rez, id)
    assert.equal(selected(p, p.install).kind, 'play')
    assert.equal(selected(p, p.install).id, id)
    assert.equal(selected(p, p.attack).kind, 'run')
    assert.equal(selected(p, p.rez).kind, 'rez')
    assert.equal(selected(p, p.rez).id, id)
    const before = at(p, p.approach)
    assert.equal(before.side, 'runner')
    assert.equal(before.view.run?.phase, 'approach-ice')
    assert.ok(!before.view.servers.some(s => s.ice.some(c => 'id' in c && c.id === id)), id)
    assert.ok(p.rez < p.encounter && p.encounter < p.finish && p.finish < p.settled, id)
    assert.equal(at(p, p.encounter + 1).state.run?.phase, 'encounter-ice', id)
    assert.equal(p.fired.length > 0, id !== 'konjin', id)
    assert.ok(p.fired.every(step => p.encounter < step && step <= p.finish), id)
    assert.equal(at(p, p.settled).state.run, undefined)
    assert.ok(end?.type === 'end' && end.truncated && end.step === p.settled + 1)
  }
  assert.throws(() => probe('hedge_fund'), /ICE card ID/)
})

test('Konjin has no own subroutine and forces an actual nested encounter on a reproducible compact-5 tape', () => {
  const p = probe('konjin', true)
  assert.ok(p.rows[0].type === 'game' && p.rows[0].tensorProfile === TEXT_PROFILE)
  assert.deepEqual(p.fired, [])
  assert.deepEqual(p.nested, ['tithe'])
  assert.equal(at(p, p.settled).state.runner.hand.length, at(p, p.attack).state.runner.hand.length - 1)
  const replay = probe(p.id)
  for (let step = 0; step < p.steps; step++) {
    const { tensor, ...row } = at(p, step)
    assert.ok(tensor?.length)
    assert.deepEqual(row, at(replay, step))
  }
  assert.deepEqual(p.rows.at(-1), replay.rows.at(-1))
})

test('Rez costs and mid-encounter choices have real targets', () => {
  const bloop = probe('bloop')
  assert.equal(selected(bloop, bloop.rez + 1).id, 'reverb')
  assert.equal(defense(bloop, bloop.settled, 'hq')?.facedown, true)
  assert.equal(at(bloop, bloop.attack).state.rig.length, 2)
  assert.equal(at(bloop, bloop.settled).state.rig.length, 0)
  assert.equal(at(bloop, bloop.settled).state.runner.core, 1)
  const web = probe('mycoweb', false, 'extra')
  assert.ok(at(web, web.attack).state.corp.discard.includes('tithe'))
  const resolved = at(web, web.settled).state
  const hq = resolved.servers.find(s => s.id === 'hq')!
  assert.deepEqual(hq.ice.map(c => 'id' in c && c.id), ['whitespace', 'tithe'])
  assert.equal(web.fired.length, 4)
  assert.equal(at(web, web.attack).state.runner.credits - resolved.runner.credits, 3)
  assert.equal(resolved.runner.discard.length, 1)
  const bumi = probe('bumi_1_0')
  assert.equal(selected(bumi, bumi.rez + 1).id, 'botulus')
  assert.equal(selected(bumi, bumi.fired[0]).id, 'mayfly')
  const traces = probe('winchester')
  assert.equal(traces.fired.length, 3)
  assert.deepEqual(at(traces, traces.settled).state.runner.discard, ['mayfly', 't400_memory_diamond'])
})

test('Repeat facechecks exercise virus thresholds, relocation, threat and full-break responses', () => {
  const fixtures = new Map(extra.filter(id => id !== 'mycoweb').map(id => [id, probe(id, false, 'extra')]))
  for (const [id, p] of fixtures) {
    assert.equal(p.blocked, '', id)
    assert.ok(p.again.length && p.again[0] >= p.settled && p.again[0] < p.boundary, id)
    assert.equal(p.encounters.length, p.again.length + 1)
    assert.equal(p.finishes.length, p.encounters.length)
    assert.equal(at(p, p.boundary).state.run, undefined)
  }
  const search = fixtures.get('knowledge_seeker')!
  assert.deepEqual([...search.again, search.boundary].map(t => defense(search, t)?.counters?.virus), [1, 2, 0])
  assert.equal(defense(search, search.boundary)?.facedown, true)
  const sand = fixtures.get('sandstone')!
  assert.equal(defense(sand, sand.boundary)?.strength, defense(sand, sand.settled)!.strength - 1)
  const move = fixtures.get('tributary')!
  assert.equal(defense(move, move.settled)?.id, move.id)
  assert.equal(defense(move, move.boundary), undefined)
  assert.equal(defense(move, move.boundary, 'rd')?.id, move.id)
  const threat = fixtures.get('starlit_knight')!
  assert.equal(at(threat, threat.attack).state.corp.points, 4)
  assert.deepEqual(threat.encounters.map(t => defense(threat, t + 1)?.subs.length), [3, 5])
  for (const id of ['gold_farmer', 'lethe', 'tatu_bola']) {
    const p = fixtures.get(id)!
    assert.equal(selected(p, p.fullBreak).dynamic, 'auto-pump-and-break')
    assert.ok(p.broken >= p.fullBreak && p.broken < p.boundary)
    assert.ok(p.fired.length && p.fired.every(t => t < p.again[0]))
    const before = at(p, p.again[0]).state, after = at(p, p.boundary).state
    if (id === 'gold_farmer') assert.equal(before.runner.credits - after.runner.credits, 4)
    if (id === 'lethe') assert.equal(after.runner.tags - before.runner.tags, 1)
    if (id === 'tatu_bola') {
      assert.equal(after.corp.credits - before.corp.credits, 4)
      assert.equal(defense(p, p.boundary)?.id, 'palisade')
    }
  }
})
