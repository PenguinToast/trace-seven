import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, play, put, rez, run } from '../rulings/rigCases.ts'
import { decision, window } from './rezPilot.ts'
import { decide } from '../../ai.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('Let Them Dream removes a winning agenda from the exposed pile or finds the final score', () => {
  for (const zone of ['hand', 'discard', 'deck'] as const) {
    const g = fixture()
    g.active = 'corp'
    g.runner.extraPoints = 4
    g.corp.clicks = 0
    const dream = put(g, 'let_them_dream', 'new')
    dream.counters.advancement = 4
    const target = add(g, 'send_a_message', zone)
    if (zone === 'hand') add(g, 'let_them_dream')
    play(g.score(dream), hardPilot(g, 'corp', { jailbreak: 1 }))
    assert.equal(g.corp.deck.at(-1), target)
  }
  const g = fixture()
  g.active = 'corp'
  g.corp.extraPoints = 3
  g.corp.clicks = 3
  const dream = put(g, 'let_them_dream', 'new')
  dream.counters.advancement = 4
  const winning = add(g, 'hybrid_release', 'deck')
  add(g, 'send_a_message', 'deck')
  play(g.score(dream), hardPilot(g, 'corp', { jailbreak: 1 }))
  assert.equal(winning.zone, 'hand')
})

test('A forced shuffle keeps one target when only R&D is open and hides both when HQ is open', () => {
  for (const protectedHQ of [true, false]) {
    const g = fixture()
    g.active = 'corp'
    if (protectedHQ) rez(g, 'palisade', 'hq')
    const agendas = [add(g, 'send_a_message'), add(g, 'send_a_message')]
    play(g.play(add(g, 'sprint')), hardPilot(g, 'corp', { jailbreak: 1 }))
    assert.equal(agendas.filter(f => f.zone === 'hand').length, Number(protectedHQ))
  }
})

test('Let Them Dream can pass the winning point through open HQ if there is time to protect it', () => {
  for (const clicks of [0, 1]) {
    const g = fixture()
    g.active = 'corp'
    g.corp.extraPoints = g.goal - 3
    g.runner.extraPoints = g.goal - 1
    g.corp.clicks = clicks
    const room = rez(g, 'tatu_bola', 'new').server!
    const dream = put(g, 'let_them_dream', room)
    dream.counters.advancement = 4
    const point = add(g, 'hybrid_release', 'deck')
    const pilot = hardPilot(g, 'corp', { sure_gamble: 8 })
    play(g.score(dream), pilot)
    if (clicks) {
      play(g['actionPhase']('corp', g.corp), pilot)
      assert.equal(point.server, room)
    } else assert.equal(g.corp.deck.at(-1), point)
  }
})

test('An open HQ can bury its only long agenda while keeping the chance of a faster score', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 1
  const dream = put(g, 'let_them_dream', 'new')
  dream.counters.advancement = 4
  const exposed = add(g, 'send_a_message')
  add(g, 'hedge_fund')
  add(g, 'architect_deployment_test', 'deck')
  play(g.score(dream), hardPilot(g, 'corp', { sure_gamble: 8 }))
  assert.equal(g.corp.deck.at(-1), exposed)
})

test('Hard uses a stolen Next Big Thing to clear surplus agendas and keep a scoring target', () => {
  for (const depth of [3, 4, 8]) {
    const g = fixture()
    const stolen = add(g, 'next_big_thing')
    play(g.access(stolen))
    g.active = 'corp'
    g.corp.clicks = 1
    g.corp.deck.length = depth
    const target = add(g, 'offworld_office')
    const surplus = add(g, 'send_a_message')
    play(g['actionPhase']('corp', g.corp), hardPilot(g, 'corp', { docklands_pass: 2 }))
    assert.equal(stolen.counters.agenda ?? 0, depth < 4 ? 1 : 0)
    if (depth < 4) continue
    assert.equal(target.zone, 'hand')
    assert.equal(surplus.zone, 'deck')
    assert.equal(g.corp.hand.length, 5)
  }
})

test('Next Big Thing can hide even the last agenda if HQ gives up the game and R&D is closed', () => {
  const g = fixture()
  const stolen = add(g, 'next_big_thing')
  play(g.access(stolen))
  g.active = 'corp'
  g.runner.extraPoints = g.goal - 2 - g.runner.points
  g.check()
  rez(g, 'palisade', 'rd')
  const target = add(g, 'offworld_office')
  for (let i = 0; i < 3; i++) add(g, 'hedge_fund')
  g.corp.clicks = 1
  play(g['actionPhase']('corp', g.corp), d => {
    const v = decisionView(g, d)
    v.decklist = { next_big_thing: 1, palisade: 1, hedge_fund: 11, offworld_office: 1 }
    return v.actions.indexOf(decide(v, 'hard', {}, { sure_gamble: 8 }).action)
  })
  assert.equal(target.zone, 'deck')
})

test('Spin Doctor lets a flooded HQ discard surplus agendas and protects them on an Archives run', () => {
  for (const waiting of [0, 1, 2]) {
    const g = fixture()
    g.active = 'corp'
    rez(g, 'spin_doctor', 'new')
    for (let i = 0; i < waiting; i++) add(g, 'offworld_office', 'discard')
    const keep = add(g, 'false_lead')
    const long = [add(g, 'send_a_message'), add(g, 'send_a_message')]
    for (let i = 0; i < 3; i++) add(g, 'hedge_fund')
    play(g['endTurn']('corp', g.corp), d => decision(g, d))
    assert.equal(keep.zone, 'hand')
    assert.equal(long.filter(t => t.zone !== 'hand').length, 2 - waiting)
    g.active = 'runner'
    run(g, undefined, 'archives')
    window(g, 'approach-server')
    assert.equal(long.filter(t => t.zone === 'deck').length, 2 - waiting)
    assert.ok(!g.corp.discard.some(t => t.card.type === 'agenda'))
  }
})

test('Spin Doctor draws through an agenda flood while leaving room for the next mandatory draw', () => {
  for (const shallow of [false, true]) {
    const g = fixture()
    g.active = 'corp'
    const doctor = put(g, 'spin_doctor', 'new')
    for (let i = 0; i < 4; i++) add(g, 'send_a_message')
    if (shallow) g.corp.deck.length = 3
    window(g, 'response')
    assert.equal(doctor.rezzed, !shallow)
  }
})

test('A recycler in the only scoring remote cannot strand an agenda or force a losing draw', () => {
  for (const depth of [1, 2, 8]) {
    const g = fixture('earth_station_sea_headquarters')
    g.active = 'corp'
    g.corp.clicks = 3
    const site = rez(g, 'pharos', 'new').server!
    const doctor = put(g, 'spin_doctor', site)
    const agenda = add(g, 'send_a_message')
    for (let i = 0; i < 4; i++) add(g, 'hedge_fund')
    for (let i = 0; i < 2; i++) add(g, 'hedge_fund', 'discard')
    g.corp.deck.length = depth
    play(g['actionPhase']('corp', g.corp), hardPilot(g, 'corp', { sure_gamble: 8 }))
    assert.equal(doctor.zone, depth < 2 ? 'discard' : 'other')
    assert.equal(g.corp.deck.length, depth)
    assert.equal(agenda.server, site)
    assert.equal(agenda.counters.advancement, 2)
    assert.ok(!g.winner)
  }
})

test('Moon Pool hides only the agenda needed to prevent a winning HQ access', () => {
  for (const threatened of [false, true]) {
    const g = fixture()
    const pool = put(g, 'moon_pool', 'new')
    const spare = put(g, 'moon_pool', 'new')
    if (threatened) g.addToScore(add(g, 'send_a_message'), 'runner')
    g.check()
    const prize = add(g, 'send_a_message')
    const next = add(g, 'false_lead')
    run(g, undefined, 'hq')
    window(g, 'approach-server')
    assert.equal(prize.zone, threatened ? 'deck' : 'hand')
    assert.equal(next.zone, 'hand')
    assert.equal([pool, spare].filter(p => p.zone === 'installed' && !p.rezzed).length, threatened ? 1 : 2)
  }
})

test('Moon Pool counts extra HQ accesses and leaves enough room to recover a facedown agenda', () => {
  const g = fixture()
  put(g, 'moon_pool', 'new')
  put(g, 'docklands_pass')
  g.addToScore(add(g, 'send_a_message'), 'runner')
  g.check()
  const waiting = add(g, 'offworld_office', 'discard')
  const prize = add(g, 'offworld_office')
  const next = add(g, 'false_lead')
  run(g, undefined, 'hq')
  window(g, 'approach-server')
  assert.equal(waiting.zone, 'deck')
  assert.equal(prize.zone, 'deck')
  assert.equal(next.zone, 'hand')
})

test('Spin Doctor keeps a winning Moon Pool target over a shorter one-point agenda', () => {
  const g = fixture()
  g.active = 'corp'
  for (let i = 0; i < 2; i++) g.addToScore(add(g, 'offworld_office'), 'corp')
  g.check()
  rez(g, 'spin_doctor', 'new')
  rez(g, 'moon_pool', 'new')
  g.corp.credits = 2
  const win = add(g, 'offworld_office')
  const short = add(g, 'false_lead')
  const long = add(g, 'send_a_message')
  // Together with the Doctor's two draws, this leaves two mandatory discards.
  for (let i = 0; i < 2; i++) add(g, 'hedge_fund')
  play(g['endTurn']('corp', g.corp), d => decision(g, d))
  assert.equal(win.zone, 'hand')
  assert.equal(short.zone, 'discard')
  assert.equal(long.zone, 'discard')
  g.active = 'corp'
  g.corp.clicks = 3
  assert.throws(() => play(g['actionPhase']('corp', g.corp), d => decision(g, d)), () => g.winner === 'corp')
  assert.equal(win.zone, 'scored')
})

test('Regenesis seeds a facedown prize at turn end only with protection for Archives', () => {
  for (const protectedByDoctor of [false, true]) {
    const g = fixture()
    g.active = 'corp'
    put(g, 'regenesis', 'new')
    if (protectedByDoctor) rez(g, 'spin_doctor', 'new')
    const prize = add(g, 'send_a_message')
    while (g.corp.hand.length < 6) add(g, 'hedge_fund')
    play(g['endTurn']('corp', g.corp), d => decision(g, d))
    assert.equal(prize.zone, protectedByDoctor ? 'discard' : 'hand')
    if (!protectedByDoctor) continue
    assert.ok(!prize.faceup)
    g.active = 'runner'
    run(g, undefined, 'archives')
    window(g, 'approach-server')
    assert.equal(prize.zone, 'deck')
  }
})

test('Moon Pool protects Archives without also recycling the only scoring target in HQ', () => {
  const g = fixture()
  put(g, 'moon_pool', 'new')
  const prize = add(g, 'send_a_message', 'discard')
  const next = add(g, 'longevity_serum')
  run(g, undefined, 'archives')
  window(g, 'approach-server')
  assert.equal(prize.zone, 'deck')
  assert.equal(next.zone, 'hand')
})

test('Moon Pool uses a facedown agenda for the last counter and keeps the next agenda in HQ', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 0
  put(g, 'moon_pool', 'new')
  const target = put(g, 'false_lead', 'new')
  target.counters.advancement = 2
  const spare = add(g, 'send_a_message', 'discard')
  const next = add(g, 'longevity_serum')
  window(g, 'response')
  assert.equal(spare.zone, 'deck')
  assert.equal(target.zone, 'scored')
  assert.equal(next.zone, 'hand')
})

test('Sprint trades HQ safety for a winning score only when it can keep the whole line', () => {
  for (const winning of [false, true]) {
    const g = fixture()
    g.active = 'corp'
    if (winning) {
      for (let i = 0; i < 2; i++) g.addToScore(add(g, 'offworld_office'), 'corp')
      g.addToScore(add(g, 'false_lead'), 'corp')
      g.check()
    }
    const agenda = add(g, 'false_lead')
    const tool = add(g, 'nanomanagement')
    play(g.play(add(g, 'sprint')), d => decision(g, d))
    assert.equal(agenda.zone, winning ? 'hand' : 'deck')
    if (winning) assert.equal(tool.zone, 'hand')
    assert.equal(g.corp.hand.length, 3)
  }
})

// Smart timing may skip this window unless another ability opens it.
// Exercise the actual choice between shuffling now and waiting.
function offerDoctor(g: ReturnType<typeof fixture>, uid: string) {
  g.applyTiming({ side: 'corp', settings: { stops: { 'end-window': 'able' } } })
  let offered = false
  play(g.window('end-window'), d => {
    if (d.side === 'corp' && d.options.some(a => a.kind === 'ability' && a.card === uid)) offered = true
    return decision(g, d)
  })
  assert.ok(offered)
}

test('Spin Doctor keeps a Kakurenbo target in Archives only when it can be scored immediately', () => {
  for (const short of [false, true]) {
    const g = fixture()
    g.active = 'corp'
    const doctor = rez(g, 'spin_doctor', 'new')
    add(g, 'kakurenbo')
    const prize = add(g, short ? 'elivagar_bifurcation' : 'send_a_message', 'discard')
    prize.faceup = true
    g.corp.clicks = 0
    offerDoctor(g, doctor.uid)
    assert.equal(prize.zone, short ? 'discard' : 'deck')
  }
})

test('Spin Doctor leaves usable advancement fuel in Archives until the Runner attacks it', () => {
  const g = fixture()
  g.active = 'corp'
  const doctor = rez(g, 'spin_doctor', 'new')
  put(g, 'moon_pool', 'new')
  add(g, 'false_lead')
  const spare = add(g, 'send_a_message', 'discard')
  g.corp.clicks = 0
  offerDoctor(g, doctor.uid)
  assert.equal(spare.zone, 'discard')
  assert.equal(doctor.zone, 'installed')
  g.active = 'runner'
  run(g, undefined, 'archives')
  window(g, 'approach-server')
  assert.equal(spare.zone, 'deck')
})

test('Hansei keeps the only accelerator for a score, even without an Archives rescue', () => {
  const g = fixture()
  g.active = 'corp'
  const pool = add(g, 'moon_pool')
  const spare = add(g, 'hedge_fund')
  const agenda = add(g, 'false_lead')
  for (let i = 0; i < 2; i++) add(g, 'fujii_asset_retrieval')
  play(g.play(add(g, 'hansei_review')), d => decision(g, d))
  assert.equal(spare.zone, 'discard')
  assert.equal(pool.zone, 'hand')
  g.corp.clicks = 3
  play(g['actionPhase']('corp', g.corp), d => decision(g, d))
  assert.equal(agenda.zone, 'scored')
})

test('A hand filter can set aside a delayed install missing its ice or long agenda', () => {
  for (const missing of ['ice', 'agenda', 'neither']) {
    const g = fixture()
    g.active = 'corp'
    const operation = add(g, 'mitosis')
    const asset = add(g, 'phat_gioan_baotixita')
    if (missing !== 'ice') add(g, 'palisade')
    if (missing !== 'agenda') add(g, 'send_a_message')
    play(g.play(add(g, 'mindscaping')), d => decision(g, d))
    assert.equal(operation.zone, missing === 'neither' ? 'hand' : 'deck')
    assert.equal(asset.zone, missing === 'neither' ? 'deck' : 'hand')
  }
})
