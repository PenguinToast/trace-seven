import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, play, put, rez, run } from '../rulings/rigCases.ts'
import { decision, window } from './rezPilot.ts'
import { hardPilot } from './pilot.ts'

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
