import assert from 'node:assert/strict'
import test from 'node:test'
import { cardAbilities } from '../../engine/actions.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { add, fixture, fire, next, play, put, rez, run, use } from './rigCases.ts'
import { pick } from './corpRulingsHelpers.ts'

test('NRDB 12 18 1109 · a tied strength-five trace still gives exactly one zodiac effect', () => {
  for (const id of ['sagittarius', 'taurus', 'virgo']) {
    const g = fixture(), ice = rez(g, id)
    const targets = (id === 'taurus' ? ['docklands_pass', 'cyberfeeder'] : ['mimic', 'corroder']).map(id => put(g, id))
    run(g, ice)
    fire(g, ice, 0, d => d.options.length >= 6 ? (d.side === 'corp' ? 3 : 5) : next(d))
    assert.equal(g.runner.tags, id === 'virgo' ? 1 : 0)
    assert.equal(targets.filter(t => t.zone === 'discard').length, id === 'virgo' ? 0 : 1)
  }
})

test('NRDB 39 · Hippo removes Kakugo during the encounter before it can cause pass damage', () => {
  const g = fixture(), ice = rez(g, 'kakugo')
  add(g, 'sure_gamble')
  put(g, 'hippo'); put(g, 'corroder')
  play(g.makeRun('hq'), d => d.options.some(o => o.kind === 'dynamic-ability')
    ? d.options.findIndex(o => o.kind === 'dynamic-ability') : next(d))
  assert.equal(ice.zone, 'discard')
  assert.equal(g.runner.hand.length, 1)
})

test('NRDB 48 · Seidr Adaptive Barrier counts itself and unrezzed ice at its own server', () => {
  const g = fixture(), ice = rez(g, 'seidr_adaptive_barrier')
  assert.equal(g.strength(ice), ice.card.strength! + 1)
  put(g, 'ice_wall', 'hq'); put(g, 'ice_wall', 'rd')
  assert.equal(g.strength(ice), ice.card.strength! + 2)
})

test('NRDB 60 82 · Fairchild forces a payable alternative and never takes a partial payment', () => {
  for (const n of [1, 2]) {
    const g = fixture(), ice = rez(g, n === 1 ? 'fairchild_1_0' : 'fairchild_2_0')
    run(g, ice)
    g.runner.credits = n
    fire(g, ice)
    assert.equal(g.runner.credits, 0)
    const p = put(g, 'corroder')
    g.runner.credits = n - 1
    fire(g, ice)
    assert.equal(p.zone, 'discard')
    fire(g, ice)
    assert.equal(g.runner.credits, n - 1)
  }
})

test('NRDB 61 · Political Operative pays the printed trash cost of rezzed Chrysalis', () => {
  const g = fixture(), ice = rez(g, 'chrysalis')
  g.flags['success:hq'] = 1
  const p = put(g, 'political_operative'), credits = g.runner.credits
  use(g, p)
  assert.equal(g.runner.credits, credits - ice.card.trash!)
  assert.equal(ice.zone, 'discard')
})

test('NRDB 74 · Nfr gains power before The Twins repeats the encounter and gains it again', () => {
  const g = fixture(), ice = rez(g, 'ice_wall')
  const p = put(g, 'nfr'), spare = add(g, ice.id)
  rez(g, 'the_twins')
  play(g.makeRun('hq'), d => {
    if (d.options.some(o => o.card === spare.uid)) {
      assert.equal(p.counters.power, 1)
      return pick(d, spare)
    }
    const i = d.options.findIndex(o => o.card === p.uid && (o.kind === 'dynamic-ability' || o.breakCount))
    return i >= 0 ? i : next(d)
  })
  assert.equal(spare.zone, 'discard')
  assert.equal(p.counters.power, 2)
})

test('NRDB 76 · the Runner can fully break an empty Troll but Golden cannot derez it', () => {
  const g = fixture(), ice = rez(g, 'troll'), p = put(g, 'golden')
  const r = run(g, ice)
  play(g.encounterIce(ice), d => {
    if (d.phase === 'encounter-ice') assert.ok(!d.options.some(o => o.card === p.uid && /derez/i.test(o.label)))
    return next(d)
  })
  assert.ok(r.flags.lastFullyBroken)
  assert.ok(ice.rezzed)
})

test('NRDB 143 · Mongoose can break the same sentry twice, but cannot switch copies during the run', () => {
  const g = fixture(), a = rez(g, 'tithe'), b = rez(g, 'tithe'), p = put(g, 'mongoose')
  const r = run(g, a); r.phase = 'encounter-ice'
  for (const ice of [a, a, b]) {
    r.ice = ice; r.subs = g.subs(ice).map(s => new EncounterRow(s))
    const use = cardAbilities(g, 'runner', { phase: r.phase }).find(o => o.card === p.uid && o.breakCount)
    if (ice === b) assert.ok(!use)
    else { assert.ok(use); play(use.exec!()); assert.ok(r.subs.some(s => s.broken)) }
  }
})

test('NRDB 171 · Bailiff pays for each arrow when Breach breaks Sub Boost and its printed arrow together', () => {
  const g = fixture(), ice = rez(g, 'bailiff'), p = put(g, 'breach')
  play(g.play(add(g, 'sub_boost')))
  const r = run(g, ice); r.phase = 'encounter-ice'
  assert.equal(r.subs.length, 2)
  g.boost(p, 4)
  const n = g.corp.credits, use = cardAbilities(g, 'runner', { phase: r.phase }).find(o => o.card === p.uid && o.breakCount)
  play(use!.exec!())
  assert.ok(r.subs.every(s => s.broken))
  assert.equal(g.corp.credits, n + 2)
})

test('NRDB 177 · Upayoga can copy its own psi arrow and take the last credit in the pool', () => {
  const g = fixture(), ice = rez(g, 'upayoga'), ghost = put(g, 'ghost_runner')
  run(g, ice)
  g.runner.credits = 1
  const n = ghost.counters.credit
  fire(g, ice, 1, d => d.side === 'corp' && d.options.length === 3 ? 1 : next(d))
  assert.equal(g.runner.credits, 0)
  // Current comprehensive rules supersede the old UFAQ on credit loss.
  assert.equal(ghost.counters.credit, n)
})

test('NRDB 188 · Waiver counts X-cost cards as zero when the trace succeeds by one', () => {
  const g = fixture(), ice = rez(g, 'waiver')
  const x = add(g, 'angel_arena'), keep = add(g, 'sure_gamble')
  fire(g, ice, 0, d => d.side === 'runner' ? 4 : 0)
  assert.equal(x.zone, 'discard')
  assert.equal(keep.zone, 'hand')
})

test('NRDB 191 · the active side resolves Ankusa or Paper Wall first', () => {
  for (const side of ['runner', 'corp'] as const) {
    const g = fixture(), ice = rez(g, 'paper_wall'), p = put(g, 'ankusa')
    g.active = side
    run(g, ice).phase = 'encounter-ice'
    play(g.breakSubs(p, 1))
    assert.equal(ice.zone, side === 'runner' ? 'hand' : 'discard')
  }
})

test('NRDB 207 · Savant breaks a lone code gate subroutine for the batch price', () => {
  const g = fixture(), ice = rez(g, 'pop_up_window'), p = put(g, 'savant')
  const r = run(g, ice); r.phase = 'encounter-ice'
  const credits = g.runner.credits
  play(cardAbilities(g, 'runner', { phase: r.phase }).find(o => o.card === p.uid && o.breakCount)!.exec!())
  assert.equal(r.subs[0].broken, true)
  assert.equal(g.runner.credits, credits - 2)
})

test('NRDB 216 · only a successful Executive Functioning trace does core damage', () => {
  const g = fixture(), ice = rez(g, 'executive_functioning')
  add(g, 'sure_gamble')
  fire(g, ice, 0, d => d.side === 'runner' ? 10 : 0)
  assert.equal(g.runner.core, 0)
  fire(g, ice)
  assert.equal(g.runner.core, 1)
})

test('NRDB 281 · Nightdancer grants the Corp clicks even when the Runner has none left', () => {
  const g = fixture(), ice = rez(g, 'nightdancer')
  g.runner.clicks = 0
  fire(g, ice); fire(g, ice, 1)
  assert.equal(g.runner.clicks, 0)
  assert.equal(g.flags.nextClicks, 2)
})

test('NRDB 469 · four advancements offset the full Asteroid Belt price under Tread Lightly', () => {
  const g = fixture(), ice = put(g, 'asteroid_belt', 'hq')
  ice.counters.advancement = 4
  g.corp.credits = 0
  play(g.play(add(g, 'tread_lightly')), d => {
    const rez = d.options.findIndex(o => o.kind === 'rez')
    return rez >= 0 ? rez : next(d)
  })
  assert.ok(ice.rezzed)
  assert.equal(g.corp.credits, 0)
})

test('NRDB 573 · a mandatory loop between otherwise empty Ravana copies resolves without effect', () => {
  const g = fixture(), ice = rez(g, 'ravana_1_0')
  rez(g, 'ravana_1_0', 'rd')
  const r = run(g, ice)
  fire(g, ice)
  assert.ok(!r.ended)
})

test('NRDB 1118 · Overmind counts its own memory when installed by Iain Stirling', () => {
  const g = fixture(undefined, 'iain_stirling_retired_spook')
  assert.equal(put(g, 'overmind').counters.power, 3)
})

test('NRDB 1256 · RSVP permits trashing Byte! for zero and bidding zero in a psi game', () => {
  const g = fixture(), ice = rez(g, 'rsvp'), psi = rez(g, 'upayoga'), byte = add(g, 'byte')
  run(g, ice); fire(g, ice)
  const credits = g.runner.credits
  fire(g, psi, 0, d => {
    if (d.side === 'runner') assert.equal(d.options.length, 1)
    return 0
  })
  g.corp.credits = 0
  play(g.access(byte), d => pick(d, /Trash/))
  assert.equal(byte.zone, 'discard')
  assert.equal(g.runner.credits, credits)
})

test('NRDB 334 · Mind’s Eye allows eXer to extend its breach but skips R&D root upgrades', () => {
  const g = fixture(), eye = put(g, 'minds_eye')
  const root = put(g, 'manegarm_skunkworks', 'rd')
  put(g, 'exer'); eye.counters.power = 3
  add(g, 'offworld_office', 'deck'); add(g, 'offworld_office', 'deck')
  use(g, eye, 'action', d => {
    assert.notEqual(d.focus, root)
    return next(d)
  })
  assert.equal(g.runner.scored.length, 2)
  assert.equal(eye.counters.power, 0)
  assert.ok(!g.flags.success)
})

test('NRDB 335 · trashing a previously accessed card with Political Operative does not charge Mâché', () => {
  const g = fixture(), pad = rez(g, 'pad_campaign', 'new'), m = put(g, 'mache')
  g.flags['success:hq'] = 1
  const op = put(g, 'political_operative')
  play(g.access(pad), d => pick(d, /Leave/))
  use(g, op)
  assert.equal(pad.zone, 'discard')
  assert.ok(!m.counters.power)
  const second = add(g, 'pad_campaign')
  play(g.access(second), d => d.options.some(o => /Trash/.test(o.label)) ? pick(d, /Trash/) : next(d))
  assert.equal(m.counters.power, second.card.trash)
})

test('NRDB 337 · Psych Mike pays for central R&D accesses only, even with a root upgrade', () => {
  const g = fixture()
  put(g, 'psych_mike'); put(g, 'exer'); put(g, 'manegarm_skunkworks', 'rd')
  const credits = g.runner.credits
  play(g.makeRun('rd'))
  assert.equal(g.runner.credits, credits + 2)
  play(g.makeRun('rd'))
  assert.equal(g.runner.credits, credits + 2)
})

test('NRDB 488 · Pantograph installing eXer after a steal cannot extend that breach', () => {
  const g = fixture()
  put(g, 'pantograph')
  const p = add(g, 'exer')
  add(g, 'offworld_office', 'deck'); add(g, 'offworld_office', 'deck')
  play(g.makeRun('rd'), d => d.options.some(o => o.card === p.uid) ? pick(d, p) : next(d))
  assert.equal(p.zone, 'installed')
  assert.equal(g.runner.scored.length, 1)
})

test('IQ charges for HQ and NEXT Diamond discounts other rezzed NEXT ice at payment', () => {
  const g = fixture()
  const iq = put(g, 'iq', 'hq')
  add(g, 'hedge_fund'); add(g, 'hedge_fund')
  let balance = g.corp.credits
  play(g.rez(iq))
  assert.equal(g.corp.credits, balance - 2)
  rez(g, 'next_gold', 'rd')
  put(g, 'next_silver', 'rd')
  const diamond = put(g, 'next_diamond', 'archives')
  balance = g.corp.credits
  play(g.rez(diamond))
  assert.equal(g.corp.credits, balance - diamond.card.cost! + 1)
})

test('NRDB 191 · resolving Ankusa first consumes Knifed without trashing the ice from HQ', () => {
  const g = fixture(), inner = rez(g, 'ice_wall'), outer = rez(g, 'ice_wall')
  const p = put(g, 'ankusa'), b = put(g, 'corroder'), op = add(g, 'knifed')
  play(g.play(op), d => {
    const t = g.run?.ice === outer ? p : b
    const i = d.options.findIndex(o => o.card === t.uid && (o.kind === 'dynamic-ability' || o.breakCount))
    if (i >= 0) return i
    if (d.options.some(o => o.label === 'Ankusa')) return pick(d, 'Ankusa')
    return next(d)
  })
  assert.equal(outer.zone, 'hand')
  assert.equal(inner.zone, 'installed')
})
