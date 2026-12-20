import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import type { Match } from '../../engine.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { add, fixture, play, put, rez, run } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

function turn(m: Match, clicks = 3) {
  m.active = 'corp'
  m.corp.clicks = clicks
  play(m['actionPhase']('corp', m.corp), hardPilot(m, 'corp', { sure_gamble: 3 }))
}

test('Commit six advances over two full turns behind a funded stop, concealing the first install', () => {
  const m = fixture()
  const site = put(m, 'lotus_field', 'new').server
  const agenda = add(m, 'vanity_project')
  m.corp.credits = 6
  turn(m, 1)
  assert.ok(m.corp.hand.includes(agenda))
  m.corp.credits = 12
  turn(m, 1)
  assert.equal(agenda.server, site)
  assert.equal(agenda.counters.advancement ?? 0, 0)
  m.turn++
  turn(m)
  assert.equal(agenda.counters.advancement, 3)
  m.turn++
  turn(m)
  assert.ok(m.corp.scored.includes(agenda))
})

test('A prolonged Hades stalemate recovers points and contests a score even without a hard stop', () => {
  const m = fixture()
  m.active = 'corp'
  m.turn = 31
  m.corp.credits = 40
  m.addToScore(add(m, 'hades_fragment'), 'corp')
  m.move(add(m, 'hedge_fund'), 'discard')
  const prize = add(m, 'mandatory_upgrades')
  m.move(prize, 'discard')
  play(m.emit('turnStart'), hardPilot(m, 'corp'))
  assert.equal(m.corp.deck.at(-1), prize)
  m.move(prize, 'hand')
  for (let i = 0; i < 3; i++) add(m, 'punitive_counterstrike')
  turn(m, 1)
  assert.ok(prize.server)
  m.turn++
  turn(m)
  m.turn++
  turn(m)
  assert.ok(m.corp.scored.includes(prize))
})

test('Break a Marilyn recycling stalemate by concealing a lethal Philotic in another remote', () => {
  const m = fixture('jinteki_potential_unleashed')
  m.turn = 35
  m.corp.credits = 40
  m.corp.deck.length = 2
  for (const id of ['house_of_knives', 'nisei_mk_ii', 'nisei_mk_ii'])
    m.addToScore(add(m, id), 'runner')
  add(m, 'diesel')
  const campaign = rez(m, 'marilyn_campaign', 'new')
  add(m, 'paper_trail')
  const prize = add(m, 'philotic_entanglement')
  add(m, 'marilyn_campaign')
  turn(m)
  assert.ok(prize.server && campaign.server && prize.server !== campaign.server)
  assert.equal(prize.counters.advancement ?? 0, 0)
  m.turn++
  assert.throws(() => turn(m), () => m.winner === 'corp' && m.corp.scored.includes(prize))
})

test('The Corp chains AstroScript scores with Biotic Labor and then the agenda counter', () => {
  const m = fixture()
  m.corp.credits = 9
  add(m, 'biotic_labor')
  const astro = add(m, 'astroscript_pilot_program')
  turn(m)
  assert.ok(m.corp.scored.includes(astro))
  assert.equal(astro.counters.agenda, 1)
  const next = add(m, 'project_beale')
  turn(m)
  assert.ok(m.corp.scored.includes(next))
  assert.equal(astro.counters.agenda, 0)
})

test('The Corp uses SanSan at its actual server and counts the discount once', () => {
  for (const active of [false, true]) {
    const m = fixture()
    const grid = (active ? rez : put)(m, 'sansan_city_grid', 'new')
    m.corp.credits = active ? 2 : 8
    const agenda = add(m, 'project_atlas')
    turn(m)
    assert.ok(grid.rezzed)
    assert.ok(m.corp.scored.includes(agenda))
    assert.equal(m.corp.credits, 0)
  }
})

test('Trick of Light funds a score from stored counters and Psychographics can overadvance Beale', () => {
  const m = fixture()
  const wall = put(m, 'ice_wall', 'rd')
  wall.counters.advancement = 2
  add(m, 'trick_of_light')
  const atlas = add(m, 'project_atlas')
  turn(m)
  assert.ok(m.corp.scored.includes(atlas))
  assert.equal(wall.counters.advancement ?? 0, 0)

  const n = fixture()
  n.runner.tags = 5
  add(n, 'psychographics')
  const beale = add(n, 'project_beale')
  turn(n, 2)
  assert.ok(n.corp.scored.includes(beale))
  assert.equal(beale.counters.agenda, 1)
})

test('Jackson rescues agendas from Archives without drawing from a short R&D', () => {
  const m = fixture()
  const jackson = put(m, 'jackson_howard', 'new')
  for (let i = 0; i < 3; i++) add(m, 'hedge_fund', 'discard')
  const agenda = add(m, 'priority_requisition', 'discard')
  m.corp.deck.splice(2)
  turn(m, 0)
  assert.ok(m.corp.deck.includes(agenda))
  assert.notEqual(jackson.zone, 'installed')
})

test('A visible Clot stops the fast score until the Corp purges with Cyberdex', () => {
  const m = fixture()
  const clot = put(m, 'clot')
  put(m, 'cyberdex_virus_suite', 'archives')
  add(m, 'biotic_labor')
  const agenda = add(m, 'project_vitruvius')
  turn(m)
  assert.equal(clot.zone, 'discard')
  assert.ok(m.corp.scored.includes(agenda))
})

test('Mushin hides an ambush and leaves The Future Perfect protected in HQ', () => {
  for (const bait of [true, false]) {
    const m = fixture()
    const agenda = add(m, 'the_future_perfect')
    const mushin = add(m, 'mushin_no_shin')
    const trap = bait && add(m, 'project_junebug')
    turn(m, 2)
    assert.equal(agenda.zone, 'hand')
    if (trap) assert.equal(trap.counters.advancement, 3)
    else assert.equal(mushin.zone, 'hand')
  }
})

test('Melange stays hidden until three clicks can buy a payout', () => {
  const m = fixture()
  const melange = put(m, 'melange_mining_corp', 'new')
  m.corp.credits = 2
  turn(m, 2)
  assert.equal(melange.rezzed, false)
  const bank = m.corp.credits
  turn(m)
  assert.equal(melange.rezzed, true)
  assert.equal(m.corp.credits, bank + 6)
})

test('Steal costs defend an agenda but stay hidden when a remote contains only the upgrade', () => {
  for (const id of ['red_herrings', 'strongbox']) for (const agenda of [false, true]) {
    const m = fixture()
    const upgrade = put(m, id, 'new')
    if (agenda) put(m, 'project_atlas', upgrade.server)
    run(m, undefined, upgrade.server)
    play(m.window('approach-server'), hardPilot(m, 'corp'))
    assert.equal(upgrade.rezzed, agenda)
  }
})

test('Posted Bounty keeps the point unless the tag buys a funded damage finish', () => {
  for (const cash of [2, 3]) {
    const g = fixture()
    g.active = 'corp'
    const bounty = put(g, 'posted_bounty', 'new')
    bounty.counters.advancement = 3
    add(g, 'scorched_earth')
    add(g, 'diesel')
    g.corp.clicks = 1
    g.corp.credits = cash
    play(g.score(bounty), hardPilot(g, 'corp'))
    assert.equal(g.corp.scored.includes(bounty), cash === 2)
    assert.equal(g.runner.tags, cash === 3 ? 1 : 0)
  }
})

test('Hangeki targets a loaded ambush, and a Runner facing that list concedes a point to survive', () => {
  const g = fixture()
  g.active = 'corp'
  g.flags.lastTrash = 1
  put(g, 'pad_campaign', 'new')
  const ambush = put(g, 'project_junebug', 'new')
  ambush.counters.advancement = 2
  add(g, 'diesel')
  const attack = add(g, 'hangeki')
  const corp = hardPilot(g, 'corp')
  const runner = hardPilot(g, 'runner', { project_junebug: 1, pad_campaign: 1, hangeki: 1 })
  play(g.play(attack), d => d.side === 'corp' ? corp(d) : runner(d))
  assert.ok(g.runner.scored.includes(attack))
  assert.equal(g.runner.hand.length, 1)
})

test('Shi.Kyū spends just enough to threaten a flatline and the Runner takes the negative point', () => {
  const g = fixture()
  g.corp.credits = 8
  const ambush = add(g, 'shi_kyu')
  add(g, 'diesel')
  add(g, 'sure_gamble')
  run(g).successful = true
  const corp = hardPilot(g, 'corp')
  const runner = hardPilot(g, 'runner')
  play(g.access(ambush), d => d.side === 'corp' ? corp(d) : runner(d))
  assert.equal(g.corp.credits, 5)
  assert.equal(g.runner.hand.length, 2)
  assert.equal(g.runner.points, -1)
})

test('Sakai transfers counters to a lethal ambush and the Runner refuses the unknown replacement', () => {
  const g = fixture()
  const sakai = put(g, 'toshiyuki_sakai', 'new')
  sakai.counters.advancement = 2
  const trap = add(g, 'project_junebug')
  add(g, 'pad_campaign')
  add(g, 'toshiyuki_sakai')
  add(g, 'priority_requisition')
  add(g, 'diesel')
  turn(g, 0)
  assert.equal(sakai.rezzed, false)
  g.active = 'runner'
  run(g, undefined, sakai.server!).successful = true
  const corp = hardPilot(g, 'corp')
  const runner = hardPilot(g, 'runner', { project_junebug: 1, toshiyuki_sakai: 2, priority_requisition: 1, pad_campaign: 1 })
  play(g.breach(sakai.server!), d => d.side === 'corp' ? corp(d) : runner(d))
  assert.equal(trap.zone, 'installed')
  assert.equal(trap.counters.advancement, 2)
  assert.equal(g.runner.hand.length, 1)
})

test('Either seat can stop an opponent repeatedly exchanging two copies of Sakai', () => {
  for (const side of ['corp', 'runner'] as const) {
    const g = fixture()
    const sakai = put(g, 'toshiyuki_sakai', 'new')
    add(g, 'toshiyuki_sakai')
    add(g, 'priority_requisition')
    run(g, undefined, sakai.server!).successful = true
    const pilot = hardPilot(g, side, { toshiyuki_sakai: 2, priority_requisition: 1 })
    let swaps = 0
    play(g.breach(sakai.server!), d => {
      if (d.side === 'corp') {
        assert.ok(++swaps <= 2)
        if (side === 'runner') return d.options.findIndex(o => o.id === 'toshiyuki_sakai')
      }
      return pilot(d)
    })
    assert.equal(swaps, side === 'corp' ? 1 : 2)
    assert.equal(g.runner.scored.length, 0)
  }
})

test('The Corp takes an exit from mutually copying Wormholes on both ice and row menus', () => {
  const g = fixture()
  const first = rez(g, 'wormhole', 'rd')
  rez(g, 'wormhole', 'hq')
  rez(g, 'orion', 'archives')
  const r = run(g, first)
  r.phase = 'encounter-ice'
  play(g.fireSub(first, g.subs(first)[0]), hardPilot(g, 'corp'))
  assert.ok(r.ended)
})

test('A closed Wormhole loop finishes and a granted stop reopens the choice', () => {
  const g = fixture()
  const first = rez(g, 'wormhole', 'rd')
  const other = rez(g, 'wormhole', 'hq')
  const r = run(g, first)
  r.phase = 'encounter-ice'
  const fire = () => g.fireSub(first, g.subs(first)[0])
  play(fire(), () => assert.fail('Only recursive copies are available'))
  assert.equal(r.ended, false)
  const stop = g.subs(put(g, 'ice_wall', 'archives'))[0]
  r.gainedSubs = { [other.uid]: [stop] }
  play(fire(), hardPilot(g, 'corp'))
  assert.ok(r.ended)
})

test('The Corp skips doubled copy subroutines granted to another ice even without their captions', () => {
  const g = fixture()
  const wall = rez(g, 'ice_wall', 'rd')
  const source = rez(g, 'wormhole', 'hq')
  rez(g, 'wormhole', 'archives')
  const copy = g.subs(source)[0]
  const r = run(g, wall)
  r.phase = 'encounter-ice'
  r.beforeSubs = [copy]
  r.boosts.double = 1
  r.subs = g.subs(wall).map(s => new EncounterRow(s))
  let prompts = 0
  play(g.fireSub(source, copy), d => {
    assert.ok(++prompts <= 2)
    const v = decisionView(g, d)
    for (const ice of [v.focus, ...v.servers.flatMap(s => s.ice)]) for (const row of ice?.subs ?? []) {
      row.label = ''
      delete row.labelMessage
    }
    const { action } = decide(v, 'hard', {})
    if (action.pickPurpose === 'fireSub') {
      assert.deepEqual(v.focus?.subs?.map(row => !!row.subEffect?.copySub), [true, true, false, false])
      assert.ok(action.mode === 2 || action.mode === 3)
    }
    return v.actions.indexOf(action)
  })
  assert.ok(r.ended)
})

test('An earlier pool keeps its mandatory Wormhole targets for existing action histories', () => {
  const g = fixture()
  Object.assign(g, { cardPoolVersion: 6 })
  const first = rez(g, 'wormhole', 'rd')
  const other = rez(g, 'wormhole', 'hq')
  run(g, first).phase = 'encounter-ice'
  const decision = g.fireSub(first, g.subs(first)[0]).next()
  assert.ok(!decision.done)
  assert.equal(decision.value.options[0].card, other.uid)
})

test('Ravana can leave an otherwise recursive Wormhole pair', () => {
  const g = fixture()
  const first = rez(g, 'wormhole', 'rd')
  rez(g, 'wormhole', 'hq')
  rez(g, 'ravana_1_0', 'archives')
  run(g, first).phase = 'encounter-ice'
  const pilot = hardPilot(g, 'corp')
  play(g.fireSub(first, g.subs(first)[0]), d => {
    const i = pilot(d)
    if (d.options[i].kind === 'select') assert.equal(d.options[i].id, 'ravana_1_0')
    return i
  })
})

test('Reboot Biotic Labor can score AstroScript but its counter cannot score a fresh install', () => {
  const m = fixture()
  m.corp.credits = 14
  add(m, 'reboot_biotic_labor')
  const astro = add(m, 'reboot_astroscript_pilot_program')
  turn(m)
  assert.ok(m.corp.scored.includes(astro))
  const next = add(m, 'project_beale')
  turn(m)
  assert.ok(!m.corp.scored.includes(next))
  assert.equal(astro.counters.agenda, 1)
})

test('Advance the agenda when the eligible installations also include a hidden Runner card', () => {
  const g = fixture('tennin_institute_the_secrets_within', 'apex_invasive_predator')
  const hidden = add(g, 'faust')
  play(g.installFacedown([hidden], g.runner.identity))
  const agenda = put(g, 'nisei_mk_ii', 'new')
  g.active = 'corp'
  play(g.emit('turnStart'), hardPilot(g, 'corp', { faust: 1 }))
  assert.equal(agenda.counters.advancement, 1)
  assert.equal(hidden.counters.advancement, undefined)
})
