import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, decks, printedInfluence } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { registry } from '../../registry.ts'
import type { Decision, Piece } from '../../engine/api.ts'
import { derez } from '../../engine/cards/shared/extras.ts'
import { add, agenda, exercise, fixture, identity, install, live, pass, pick, run, scored, start, step, use } from './corpRulingsHelpers.ts'

test('NRDB 55 129 130 131 132 133 134 136 137 138 139 1081 1084 1086 1087 1088 1089 1091 1092 1269 1270 1271 · Alliance influence stays with the original list and HQ or R&D access does not disclose it', () => {
  const names = ['consulting_visit', 'salems_hospitality', 'executive_search_firm', 'heritage_committee',
    'ibrahim_salem', 'jeeves_model_bioroids', 'mumba_temple', 'museum_of_history', 'pad_factory', 'product_recall', 'raman_rai']
  const core = { pad_campaign: 3, hedge_fund: 31, hostile_takeover: 6, snare: 6, breaking_news: 6, eli_1_0: 6 }
  for (const id of names) {
    for (const zone of ['deck', 'hand'] as const) {
      const responses = []
      for (const discount of [false, true]) {
        const list = { ...decks['starter-corp'], cards: { ...(discount ? core : { wall_of_static: 20 }), [id]: 1 } }
        const g = new Match('alliance', list, decks['starter-runner'])
        const t = [...g.corp.hand, ...g.corp.deck].find(p => p.id === id)!
        const initial = printedInfluence(cards[id], list.cards)
        assert.equal(initial === 0, discount, id)
        for (const c of [...g.corp.deck, ...g.corp.hand]) if (c !== t) g.removeFromGame(c)
        if (t.zone !== zone) g.move(t, zone)
        assert.equal(printedInfluence(cards[id], list.cards), initial)
        const decisions: unknown[] = []
        exercise(g.access(t), d => {
          decisions.push([d.side, d.prompt, d.options.map(o => o.label)])
          return pass(d)
        })
        responses.push(decisions)
      }
      assert.deepEqual(responses[0], responses[1], id)
    }
  }
})

test('NRDB 8 160 · Returning a qualified operation reveals it even from faceup Archives', () => {
  for (const faceup of [true, false]) {
    const g = fixture()
    identity(g, 'hyoubu_institute_absolute_clarity')
    const op = add(g, faceup ? 'subliminal_messaging' : 'hedge_fund', 'discard')
    op.faceup = faceup
    if (!faceup) live(g, 'clone_suffrage_movement')
    const credits = g.corp.credits
    exercise(g.emit('turnStart'), d => pick(d, 'Yes', op))
    assert.equal(op.zone, 'hand')
    assert.equal(g.corp.credits, credits + 1)
  }
})

test('NRDB 158 159 160 161 · Returning the last ice with Blue Sun enables the political asset in that same window', () => {
  for (const id of ['sensie_actors_union', 'bio_ethics_association', 'clone_suffrage_movement', 'commercial_bankers_group']) {
    const g = fixture()
    identity(g, 'blue_sun_powering_the_future')
    const a = live(g, id), wall = live(g, 'ice_wall', a.server!), op = add(g, 'hedge_fund', 'discard')
    const before = g.corp.credits
    const toBottom = g.corp.hand[0]
    exercise(g.emit('turnStart'), d => pick(d, g.corp.identity, wall.zone === 'installed' ? wall : toBottom, op, 'Yes'))
    assert.equal(wall.zone, 'hand')
    if (id === 'bio_ethics_association') assert.equal(g.runner.hand.length, 4)
    if (id === 'clone_suffrage_movement') assert.equal(op.zone, 'hand')
    if (id === 'sensie_actors_union') assert.equal(g.corp.deck.at(-1), toBottom)
    if (id === 'commercial_bankers_group') assert.equal(g.corp.credits, before + 4)
  }
})

test('NRDB 63 64 65 66 67 68 69 · Each Terminal ends the action phase even as the first Subcontract choice', () => {
  for (const id of ['hard_hitting_news', 'stock_buy_back', 'preemptive_action', 'friends_in_high_places', 'violet_level_clearance', 'psychokinesis', 'mca_informant']) {
    const g = fixture()
    start(g)
    install(g, 'kati_jones')
    g.flags.lastRuns = 1
    g.runner.tags = 1; g.corp.credits = 20
    add(g, 'ice_wall', 'discard')
    g.addToScore(add(g, 'hostile_takeover'), 'runner')
    const op = add(g, id), other = add(g, 'hedge_fund'), parent = add(g, 'subcontract')
    exercise(g.play(parent), d => pick(d, op, other, /Decline|No/))
    assert.equal(g.flags.terminal, 1, id)
    assert.equal(g.corp.clicks, 0, id)
    assert.equal(other.zone, 'hand', id)
    assert.equal(parent.zone, 'discard', id)
    if (id === 'mca_informant') assert.ok(op.host)
    if (id === 'preemptive_action') assert.ok(op.marks.removed)
  }
})
test("NRDB 55 1249 · Consulting Visit’s shuffle ends Accelerated Diagnostics without trashing the forgotten cards", () => {
  const g = fixture()
  g.corp.credits = 12
  const bank = add(g, 'ice_wall', 'deck')
  const second = add(g, 'hedge_fund', 'deck'), visit = add(g, 'consulting_visit', 'deck')
  const third = add(g, 'beanstalk_royalties', 'deck')
  const previous = third.uid
  exercise(g.play(add(g, 'accelerated_diagnostics')), d => pick(d, visit, second, third))
  assert.equal(visit.zone, 'discard')
  assert.equal(second.zone, 'discard')
  assert.equal(third.zone, 'deck')
  assert.notEqual(third.uid, previous)
  assert.equal(bank.zone, 'deck')
})

test('NRDB 122 1098 · City Hall can search empty R&D or fail to find a card and still shuffles', () => {
  const g = fixture(), city = live(g, 'mumbad_city_hall')
  g.corp.clicks = 3
  for (const t of [...g.corp.deck]) g.move(t, 'discard')
  use(g, city, pass)
  assert.equal(g.corp.clicks, 2)
  for (const id of ['hedge_fund', 'consulting_visit']) {
    g.corp.credits = 0
    const t = add(g, id, 'deck'), before = t.uid
    use(g, city, pass)
    assert.equal(t.zone, 'deck')
    assert.notEqual(t.uid, before)
    g.move(t, 'discard')
  }
})

test('NRDB 50 351 · Additional tags cannot be removed even when every token is cleared', () => {
  for (const acme of [true, false]) {
    const g = fixture()
    if (acme) {
      identity(g, 'acme_consulting_the_truth_you_need')
      const ice = live(g, 'ice_wall', 'rd')
      run(g).ice = ice
    } else {
      install(g, 'kati_jones')
      exercise(g.play(add(g, 'mca_informant')))
    }
    g.runner.tags = 1
    exercise(g.removeTags(2))
    assert.equal(g.runner.tags, 0)
    assert.equal(g.mod('additionalTags'), 1)
  }
})
test('NRDB 14 · Bad Times lets the Runner lose restricted memory by trashing Caïssa or ordinary programs', () => {
  for (const loseRestricted of [true, false]) {
    const g = fixture()
    install(g, 'deep_red')
    const regular = [install(g, 'corroder'), install(g, 'mimic'), install(g, 'gordian_blade'), install(g, 'mimic')]
    const restricted = [install(g, 'rook'), install(g, 'bishop'), install(g, 'knight')]
    g.runner.tags = 1
    const choices = loseRestricted ? restricted : regular
    exercise(g.play(add(g, 'bad_times')), d => pick(d, loseRestricted ? 'Caïssa MU −2' : 'Unrestricted MU −2', ...choices))
    assert.ok(choices.slice(0, 2).every(t => t.zone === 'discard'))
    assert.equal(g.memory(), g.maxMemory())
  }
})

test('NRDB 15 · Foundry can fail to find an existing Tithe and still shuffles', () => {
  const g = fixture()
  identity(g, 'the_foundry_refining_the_process')
  const copy = add(g, 'tithe', 'deck'), before = copy.uid
  exercise(g.rez(install(g, 'tithe', 'rd'), Infinity), d => pick(d, 'Yes', 'Shuffle only'))
  assert.equal(copy.zone, 'deck')
  assert.notEqual(copy.uid, before)
})

test('NRDB 16 292 · Employee Strike disables both the identity and named current before a play reaction', () => {
  const g = fixture()
  const id = identity(g, 'azmari_edtech_shaping_the_future')
  const current = add(g, 'targeted_marketing')
  exercise(g.play(current), d => pick(d, 'Employee Strike'))
  exercise(registry[id.id].on!.turnEnd(g, id), d => pick(d, 'Event'))
  const before = g.corp.credits
  exercise(g.play(add(g, 'employee_strike')))
  assert.equal(current.zone, 'discard')
  assert.ok(!g.activeCards('corp').includes(id))
  assert.equal(g.corp.credits, before)
})

test('NRDB 23 · Yale rewards himself for spending a counter but pays only two to trash himself', () => {
  const g = fixture(), yale = live(g, 'mark_yale'), a = scored(g, 'hostile_takeover', 1), before = g.corp.credits
  use(g, yale, d => pick(d, a), 1)
  assert.equal(g.corp.credits, before + 3)
  use(g, yale)
  assert.equal(yale.zone, 'discard')
  assert.equal(g.corp.credits, before + 5)
})

test('NRDB 25 · Installing the last card under Housekeeping causes no flatline', () => {
  const g = fixture()
  exercise(g.play(add(g, 'housekeeping')))
  for (const t of [...g.runner.hand]) g.move(t, 'discard')
  const t = add(g, 'imp')
  exercise(g.install(t))
  assert.equal(t.zone, 'installed')
  assert.equal(g.runner.hand.length, 0)
  assert.ok(!g.winner)
})

test('NRDB 33 · Allele Repression can recover itself after its trash cost', () => {
  const g = fixture(), a = live(g, 'allele_repression'), other = add(g, 'hedge_fund')
  a.counters.advancement = 1
  use(g, a, d => pick(d, other, a))
  assert.deepEqual([a.zone, other.zone], ['hand', 'discard'])
})

test('NRDB 41 42 · Jemison counts actual points before Quarantine rezzes Asteroid Belt using printed points', () => {
  for (const [which, counters, price] of [['normal', 2, 1], ['graffiti', 1, 4], ['converted', 2, 3]] as const) {
    const g = fixture()
    identity(g, 'jemison_astronautics_sacrifice_audacity_success')
    const sys = live(g, 'quarantine_system'), belt = install(g, 'asteroid_belt', 'rd')
    const a = which === 'converted' ? add(g, 'clones_are_not_people') : scored(g, 'hostile_takeover')
    if (which === 'converted') g.addToScore(a, 'corp', 1)
    if (which === 'graffiti') g.host(a, add(g, 'political_graffiti'))
    const before = g.corp.credits
    use(g, sys, d => pick(d, a, belt))
    assert.equal(belt.counters.advancement, counters)
    assert.ok(belt.rezzed)
    assert.equal(g.corp.credits, before - price)
  }
})

test('NRDB 51 · Sacrifice uses Beale’s increased value and pays only for publicity actually removed', () => {
  for (const n of [0, 1, 4]) {
    const g = fixture(), a = scored(g, 'project_beale', 1), op = add(g, 'sacrifice')
    assert.ok(g.canPlay(op))
    g.corp.badPub = n
    const credits = g.corp.credits
    exercise(g.play(op), d => pick(d, a))
    assert.equal(g.corp.badPub, Math.max(0, n - 3))
    assert.equal(g.corp.credits, credits - op.card.cost! + Math.min(3, n))
  }
})

test('NRDB 52 · Pālanā counts the first Runner draw separately on each player’s turn', () => {
  const g = fixture()
  identity(g, 'palana_foods_sustainable_growth')
  const before = g.corp.credits
  for (const side of ['runner', 'corp'] as const) {
    g.active = side
    g.serial++
    exercise(g.draw('runner', 1))
    exercise(g.draw('runner', 1))
  }
  assert.equal(g.corp.credits, before + 2)
})
test('NRDB 70 1111 · Mass trash deals damage per card but causes only one CTM trace, after Aryabhata leaves play', () => {
  const g = fixture()
  identity(g, 'nbn_controlling_the_message')
  const hostile = live(g, 'hostile_infrastructure'), tech = live(g, 'aryabhata_tech'), before = g.runner.credits
  exercise(g.trashMany([install(g, 'ice_wall', 'hq')], 'corp'))
  assert.equal(g.runner.hand.length, 5)
  exercise(g.trashMany([hostile, tech], 'runner'), d => pick(d, 'Yes', /^0/))
  assert.equal(g.runner.hand.length, 3)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.credits, before)
})

test('NRDB 71 · Paying for Hedge Fund drops Ice Wall to zero before the income can restore Sandburg', () => {
  const g = fixture()
  live(g, 'sandburg')
  const wall = live(g, 'ice_wall', 'rd')
  g.corp.credits = 10
  const parasite = install(g, 'parasite')
  parasite.counters.virus = 1
  assert.equal(g.strength(wall), 2)
  exercise(g.play(add(g, 'hedge_fund')))
  assert.equal(g.corp.credits, 14)
  assert.equal(wall.zone, 'discard')
  assert.equal(parasite.zone, 'discard')
})

test('NRDB 83 98 109 277 · Loyalty and Observe can select Corp cards where Best Defense needs a printed Runner install cost', () => {
  const g = fixture(), wall = install(g, 'ice_wall', 'rd'), a = install(g, 'pad_campaign', 'new')
  const hidden = install(g, 'data_leak_reversal'), neutral = install(g, 'kati_jones')
  const other = install(g, 'professional_contacts')
  hidden.faceup = false
  g.runner.credits = 2
  g.runner.tags = 7
  g.corp.credits = 15
  g.corp.clicks = 3
  exercise(g.play(add(g, 'best_defense')), d => {
    assert.ok(!d.options.some(o => [wall, a, hidden].some(t => t.uid === o.card)))
    return pick(d, other)
  })
  assert.equal(other.zone, 'discard')
  exercise(g.play(add(g, 'enforcing_loyalty')), d => {
    if (!d.traceBid) assert.ok(d.options.some(o => o.card === neutral.uid))
    return pick(d, wall, /^0/)
  })
  assert.equal(wall.zone, 'discard')
  exercise(g.play(add(g, 'observe_and_destroy')), d => pick(d, a))
  assert.equal(a.zone, 'discard')
})

test('NRDB 84 · Hatchet Job returns a facedown Virtual card but cannot cross ownership', () => {
  const g = fixture(), wall = install(g, 'ice_wall', 'rd')
  const hidden = install(g, 'data_leak_reversal')
  install(g, 'professional_contacts')
  hidden.faceup = false
  exercise(g.play(add(g, 'hatchet_job')), d => {
    assert.ok(!d.options.some(o => o.card === wall.uid))
    return pick(d, hidden, /^0/)
  })
  assert.equal(hidden.zone, 'hand')
})

test('NRDB 85 86 88 94 197 343 · No targets are needed to play a card unless explicitly required', () => {
  const g = fixture()
  for (const t of [...g.corp.deck, ...g.corp.hand]) g.move(t, 'discard')
  const report = add(g, 'special_report')
  g.corp.clicks = 3
  assert.ok(g.canPlay(report))
  const top = add(g, 'ice_wall', 'deck')
  assert.ok(g.canPlay(report))
  exercise(g.play(report), pass)
  assert.equal(g.corp.deck[0], top)
  const election = add(g, 'election_day')
  assert.ok(!g.canPlay(election))
  const liquid = add(g, 'liquidation')
  assert.ok(g.canPlay(election))
  assert.ok(g.canPlay(liquid))
  g.runner.credits = 6
  const collapse = add(g, 'financial_collapse')
  exercise(g.play(collapse))
  assert.equal(g.runner.credits, 6)
  assert.equal(collapse.zone, 'discard')
  const divert = add(g, 'divert_power')
  assert.ok(g.canPlay(divert))
  const wall = live(g, 'ice_wall', 'rd')
  exercise(g.play(divert), d => pick(d, /Done|Decline|No|None/))
  assert.ok(wall.rezzed)
  exercise(g.play(liquid), d => pick(d, /Done|Decline|No|None/))
  assert.ok(wall.rezzed)
  const op = add(g, 'ark_lockdown'), target = add(g, 'sure_gamble', 'discard')
  exercise(g.play(op), d => pick(d, 'Daily Casts'))
  assert.equal(target.zone, 'discard')
})

test('NRDB 120 · NASX accepts money from an operation whose cost emptied the pool', () => {
  const g = fixture(), a = live(g, 'nasx')
  g.corp.credits = 5
  exercise(g.play(add(g, 'hedge_fund')), d => pick(d, '1'))
  exercise(g.payments.settle(g), d => pick(d, '1'))
  assert.equal(a.counters.power, 1)
  assert.equal(g.corp.credits, 8)
})

test('NRDB 247 · Whampoa pays with the card it recovers even with empty Archives', () => {
  const g = fixture(), w = live(g, 'whampoa_reclamation'), cost = add(g, 'hedge_fund')
  assert.equal(g.corp.discard.length, 0)
  use(g, w, d => pick(d, cost))
  assert.equal(g.corp.deck.at(-1), cost)
})
test('NRDB 87 108 · Trash during encounter retains advancement and unbroken rows even for variable ice', () => {
  for (const id of ['hive', 'komainu']) {
    const g = fixture()
    identity(g, 'weyland_consortium_builder_of_nations')
    g.active = 'corp'
    const slee = live(g, 'chief_slee')
    const t = live(g, id, 'rd')
    if (id === 'hive') {
      scored(g, 'project_beale')
      g.corp.points = 2
      t.counters.advancement = 1
    } else live(g, 'satellite_grid', 'rd')
    const chisel = install(g, 'chisel')
    chisel.counters.virus = 10
    run(g)
    exercise(g.encounterIce(t), pass)
    assert.equal(t.zone, 'discard')
    assert.equal(g.runner.hand.length, 4)
    assert.equal(slee.counters.power, id === 'hive' ? 3 : 5)
  }
})

test('NRDB 106 · Chisel destroys a bioroid without consuming Architects of Tomorrow', () => {
  const g = fixture()
  identity(g, 'haas_bioroid_architects_of_tomorrow')
  const a = live(g, 'eli_1_0', 'rd')
  const c = install(g, 'chisel')
  c.counters.virus = 4
  const b = install(g, 'eli_1_0', 'hq')
  g.active = 'runner'
  exercise(g.makeRun('rd'), pass)
  assert.equal(a.zone, 'discard')
  assert.equal(b.rezzed, false)
  run(g)
  const other = live(g, 'eli_1_0', 'rd')
  exercise(g.emit('passIce', other), d => pick(d, b))
  assert.ok(b.rezzed)
})

test('NRDB 97 · Active player resolves Potential Unleashed or I’ve Had Worse first, once per damage batch', () => {
  for (const side of ['corp', 'runner'] as const) {
    const g = fixture()
    identity(g, 'jinteki_potential_unleashed')
    g.active = side
    for (const t of [...g.runner.hand]) g.move(t, 'discard')
    add(g, 'ive_had_worse')
    add(g, 'sure_gamble')
    const pile = g.runner.deck.slice(0, 5)
    exercise(g.damage(2, 'net', g.corp.identity))
    assert.equal(g.runner.hand.length, 3)
    assert.equal(pile[side === 'corp' ? 0 : 3].zone, 'discard')
    assert.equal(g.runner.deck[0], pile[4])
  }
})

test('NRDB 99 1381 · Declining an event run’s extra cost keeps the first-run tax live', () => {
  const g = fixture(), p = add(g, 'service_outage')
  exercise(g.play(p))
  g.active = 'runner'
  const event = add(g, 'the_makers_eye')
  g.corp.badPub = 1
  g.runner.credits = 0
  exercise(g.makeRun('rd', event), pass)
  assert.ok(!g.flags.runs)
  g.runner.credits = 5
  exercise(g.makeRun('rd', event), pass)
  assert.equal(g.flags.runs || 0, 0)
  assert.equal(g.runner.credits, 5)
  exercise(g.makeRun('rd', event), d => pick(d, /^Pay/, /Pass priority/))
  assert.equal(g.flags.runs, 1)
  assert.equal(g.runner.credits, 4)
})

test('NRDB 100 · Door to Door gives a tag only on success against an untagged Runner', () => {
  const g = fixture(), p = add(g, 'door_to_door')
  exercise(g.play(p))
  g.active = 'runner'
  exercise(g.emit('turnStart'), d => d.side === 'runner' ? pick(d, /^2/) : pass(d))
  assert.equal(g.runner.tags, 0)
  exercise(g.emit('turnStart'), pass)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.hand.length, 5)
  exercise(g.emit('turnStart'), pass)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.hand.length, 4)
})

test('NRDB 327 · Mti may trash existing ice and trigger K. P. Lynn twice', () => {
  const g = fixture()
  identity(g, 'mti_mwekundu_life_improved')
  const t = install(g, 'ice_wall', 'rd')
  live(g, 'k_p_lynn', 'rd')
  const inner = add(g, 'ice_wall')
  g.active = 'runner'
  exercise(g.makeRun('rd'), d => {
    if (d.side === 'corp' && d.focus?.id === 'mti_mwekundu_life_improved') return pick(d, inner, 'Yes')
    if (d.side === 'corp' && d.focus === inner) return pick(d, t)
    return pass(d)
  })
  assert.equal(inner.server, 'rd')
  assert.equal(t.zone, 'discard')
  assert.equal(g.runner.tags, 2)
})


test('NRDB 178 · The Corp orders Virgo and Aryabhata, so City Hall may have too few credits', () => {
  for (const drainFirst of [true, false]) {
    const g = fixture(), tech = live(g, 'aryabhata_tech'), ice = live(g, 'virgo', 'rd')
    const hall = install(g, 'new_angeles_city_hall')
    g.runner.credits = 2
    g.active = 'runner'
    run(g)
    exercise(g.encounterIce(ice), d => {
      if (d.options.some(o => o.card === tech.uid)) return pick(d, drainFirst ? tech : ice)
      if (d.traceBid) return pick(d, /^0/)
      if (d.focus === hall) return pick(d, /^Prevent/)
      return pass(d)
    })
    assert.equal(g.runner.tags, +drainFirst)
    assert.equal(g.runner.credits, +drainFirst)
  }
})

test('NRDB 107 · Fumiko opens the damage prevention window before Caprice ends the run', () => {
  const g = fixture()
  live(g, 'fumiko_yamamori')
  live(g, 'caprice_nisei', 'rd')
  install(g, 'plascrete_carapace')
  const r = run(g)
  let before = false
  exercise(g.emit('passAllIce'), d => {
    if (d.side === 'corp') return pick(d, /^1/)
    if (d.options.some(o => o.label.includes('prevent') || o.label.includes('Prevent'))) before = !r.ended
    return pass(d)
  })
  assert.ok(before)
  assert.ok(r.ended)
})

test('NRDB 95 · Slums and later trash do not enable Hellion, whose trace can force Corp self-trash', () => {
  const g = fixture()
  const slums = install(g, 'salsette_slums')
  const first = add(g, 'pad_campaign', 'deck')
  g.runner.credits = 16
  exercise(g.access(first), d => pick(d, /Remove from game/))
  assert.ok(first.marks.removed)
  const a = install(g, 'pad_campaign', 'new')
  exercise(g.access(a), pass)
  exercise(g.trashMany([a], 'runner'))
  assert.ok(!g.flags.trashedDuringAccess)
  const b = add(g, 'pad_campaign', 'deck')
  exercise(g.access(b), d => pick(d, /^Trash/))
  assert.equal(g.flags.trashedDuringAccess, 1)
  g.flags.lastAccessTrash = 1
  const wall = install(g, 'ice_wall', 'rd')
  g.corp.clicks = 3
  exercise(g.play(add(g, 'hellion_beta_test')), d => pick(d, /^0/, slums, wall))
  assert.equal(slums.zone, 'discard')
  assert.equal(wall.zone, 'discard')
})

test('NRDB 137 1119 · Tennin and PAD Factory place counters even on Runner cards, never on an identity', () => {
  const g = fixture(), id = identity(g, 'tennin_institute_the_secrets_within')
  const pad = live(g, 'pad_factory'), t = install(g, 'kati_jones')
  g.corp.clicks = 2
  function target(d: Decision) {
    assert.ok(!d.options.some(o => o.card === id.uid || o.card === g.corp.hand[0]?.uid))
    return pick(d, t)
  }
  exercise(g.emit('turnStart'), target)
  use(g, pad, target)
  assert.equal(t.counters.advancement, 2)
})

test('NRDB 138 · Product Recall receives the modified Industrial Genomics trash price', () => {
  const g = fixture()
  identity(g, 'industrial_genomics_growing_solutions')
  const a = live(g, 'pad_campaign')
  add(g, 'ice_wall', 'discard').faceup = false
  exercise(g.play(add(g, 'product_recall')), d => pick(d, a))
  assert.equal(g.corp.credits, 5 + a.card.trash! + 1)
})

test('NRDB 139 · Political Dealings sees a swapped agenda, while installing first prevents a swap', () => {
  for (const swap of [true, false]) {
    const g = fixture()
    const deal = live(g, 'political_dealings'), rai = live(g, 'raman_rai')
    const a = add(g, 'project_beale', 'deck'), b = add(g, 'hostile_takeover', 'discard')
    g.corp.clicks = 3
    g.serial = 1
    exercise(g.draw('corp', 1), d => pick(d, swap ? rai : deal, b, 'Yes', /New remote/))
    assert.equal(a.zone, swap ? 'discard' : 'installed')
    assert.equal(b.zone, swap ? 'installed' : 'discard')
  }
})

test('NRDB 149 157 260 · Public agendas do not trigger on placement or transfer and cannot host Transparency', () => {
  const g = fixture(), co = live(g, 'mumbad_construction_co')
  const arc = live(g, 'haas_arcology_ai'), a = install(g, 'oaktown_renovation', 'new')
  const ti = add(g, 'transparency_initiative')
  exercise(g.play(ti))
  assert.ok(!ti.host)
  co.counters.advancement = 1
  g.corp.credits = 10
  const p = add(g, 'dedication_ceremony')
  exercise(g.play(p), d => pick(d, a))
  exercise(g.play(add(g, p.id)), d => pick(d, arc))
  use(g, co, d => pick(d, a))
  assert.equal(g.corp.credits, 8 - 2 * p.card.cost!)
  assert.equal(a.counters.advancement, 4)
  assert.equal(arc.counters.advancement, 3)
})

test('NRDB 169 1097 · Fast Track adds without drawing, and installed draws cannot be put back by Daily Business Show', () => {
  for (const both of [false, true]) {
    const g = fixture()
    start(g)
    const deals = live(g, 'political_dealings')
    const agenda = add(g, 'hostile_takeover', 'deck')
    exercise(g.play(add(g, 'fast_track')), d => pick(d, agenda, 'Yes'))
    assert.equal(agenda.zone, 'hand')
    live(g, 'daily_business_show')
    g.serial++
    g.flags['draw:corp'] = 0
    const b = add(g, both ? 'project_beale' : 'ice_wall', 'deck'), a = add(g, 'hostile_takeover', 'deck')
    exercise(g.draw('corp', 1), d => pick(d, deals, 'Yes', /New remote/))
    assert.equal(a.zone, 'installed')
    if (both) assert.equal(b.zone, 'installed')
    else assert.equal(g.corp.deck.at(-1), b)
  }
})

test('NRDB 170 193 · Scored Clones stays in place and Fan Site allows Voter Intimidation', () => {
  const g = fixture(), x = add(g, 'clones_are_not_people'), site = install(g, 'fan_site')
  const voter = add(g, 'voter_intimidation')
  assert.ok(!g.canPlay(voter))
  exercise(g.play(x))
  exercise(g.score(agenda(g, 'hostile_takeover')), d => pick(d, 'Yes'))
  assert.equal(site.zone, 'scored')
  assert.equal(x.zone, 'scored')
  assert.ok(g.canPlay(voter))
  exercise(g.play(add(g, 'service_outage')))
  exercise(g.access(add(g, 'hostile_takeover')))
  assert.ok(g.corp.scored.includes(x))
  assert.equal(g.corp.points, 2)
})

test('NRDB 179 · Stock Exchange compares factions against the identity, even on rez', () => {
  for (const id of ['weyland_consortium_built_to_last', 'jinteki_personal_evolution']) {
    const g = fixture()
    identity(g, id)
    live(g, 'indian_union_stock_exchange')
    assert.equal(g.corp.credits, id.startsWith('weyland') ? 5 : 6)
    const n = g.corp.credits
    live(g, 'pad_campaign')
    assert.equal(g.corp.credits, n + 1)
    exercise(g.play(add(g, 'hedge_fund')))
    assert.equal(g.corp.credits, n + 6)
  }
})

test('NRDB 196 · Unrezable Judge can be installed by License Acquisition, not Worlds Plaza', () => {
  const g = fixture(), plaza = live(g, 'worlds_plaza'), judge = add(g, 'zealous_judge')
  g.corp.clicks = 3
  for (const p of g.corp.hand.slice()) if (p !== judge) g.move(p, 'discard')
  assert.ok(!registry[plaza.id].abilities!(g, plaza, 'corp', 'action').some(o => o.exec))
  exercise(g.score(agenda(g, 'license_acquisition')), d => pick(d, judge, 'Yes', /New remote/))
  assert.equal(judge.zone, 'installed')
  assert.ok(!judge.rezzed)
})

test('NRDB 198 · Subcontract stays in play while choosing a newly drawn or newly affordable operation', () => {
  for (const draw of [true, false]) {
    const g = fixture(), sub = add(g, 'subcontract')
    const pay = add(g, 'hedge_fund', draw ? 'deck' : 'hand')
    const first = add(g, draw ? 'anonymous_tip' : 'beanstalk_royalties')
    g.runner.tags = 1
    g.corp.credits = (sub.card.cost || 0) + (draw ? 5 : 2)
    exercise(g.play(sub), d => {
      assert.ok(!g.corp.discard.includes(sub))
      return pick(d, first, pay)
    })
    assert.equal(g.corp.credits, 9)
    assert.equal(sub.zone, 'discard')
    assert.equal(pay.zone, 'discard')
  }
})

test('NRDB 215 220 · Inactive assets cannot recycle or give bad publicity when trashed', () => {
  const g = fixture(), m = install(g, 'marilyn_campaign', 'new'), f = install(g, 'illegal_arms_factory', 'new')
  exercise(g.trashMany([m, f], 'runner'), d => pick(d, 'Yes'))
  assert.equal(m.zone, 'discard')
  assert.equal(g.corp.badPub, 0)
})

test('NRDB 233 · Audacity needs exactly two other cards at minimum', () => {
  const g = fixture()
  for (const t of [...g.corp.hand]) g.move(t, 'discard')
  const p = add(g, 'audacity')
  add(g, 'ice_wall')
  assert.ok(!g.canPlay(p))
  add(g, 'ice_wall')
  assert.ok(g.canPlay(p))
})

test('NRDB 246 543 · Success advances one card five separate times for NAPD, after Jemison and only once for Built to Last', () => {
  for (const jemison of [true, false]) {
    const g = fixture()
    identity(g, jemison ? 'jemison_astronautics_sacrifice_audacity_success' : 'weyland_consortium_built_to_last')
    const x = install(g, 'ice_wall', 'rd'), y = install(g, 'oaktown_renovation', 'new')
    const n = scored(g, 'napd_contract')
    g.corp.badPub = 1
    g.corp.clicks = 3
    const op = add(g, 'success')
    exercise(g.play(op), d => {
      if (d.focus === g.corp.identity) { assert.ok(!y.counters.advancement); return pick(d, x) }
      return pick(d, n, y)
    })
    assert.equal(x.counters.advancement || 0, jemison ? 3 : 0)
    assert.equal(y.counters.advancement, 5)
    assert.equal(g.corp.credits, 5 - op.card.cost! + 11 + (jemison ? 0 : 2))
  }
})

test('NRDB 261 · Rover remains active on a derezzed host', () => {
  const g = fixture(), t = live(g, 'ice_wall', 'rd'), p = add(g, 'rover_algorithm')
  exercise(g.play(p), d => pick(d, t))
  t.rezzed = false
  run(g)
  exercise(g.emit('passIce', t))
  assert.equal(p.counters.power, 1)
})

test('NRDB 267 · Restore reveals unrezzed installs and removes duplicate agendas and ice', () => {
  for (const id of ['project_beale', 'wotan']) {
    const g = fixture(), a = add(g, id, 'discard'), b = add(g, id, 'discard')
    a.faceup = b.faceup = false
    exercise(g.play(add(g, 'restore')), d => pick(d, a, /New remote/))
    assert.equal(a.zone, 'installed')
    assert.ok(!a.rezzed)
    assert.ok(b.marks.removed)
    assert.ok(g.project('runner').log.some(s => s.includes(a.card.title)))
  }
})

test('NRDB 194 · Harishchandra exposes the remaining grip without choosing damage victims', () => {
  const victims = new Set<number>()
  for (let i = 0; i < 8; i++) {
    const g = fixture(), id = identity(g, 'harishchandra_ent_where_youre_the_star')
    for (let k = 0; k < i; k++) g.random(10000)
    g.runner.tags = 1
    const hand = g.runner.hand.slice()
    exercise(g.damage(1, 'net', id), () => assert.fail('Damage should be random'))
    victims.add(hand.findIndex(t => t.zone === 'discard'))
    assert.ok(g.project('corp').runner.hand.every(f => f.id))
  }
  assert.ok(victims.size > 1)
})

test('NRDB 228 · Work Crew can rez after a terminal operation and use multiple copies in the next window', () => {
  const g = fixture()
  const a = install(g, 'bioroid_work_crew', 'new'), b = install(g, 'bioroid_work_crew', 'new')
  const x = add(g, 'ice_wall'), y = add(g, 'pad_campaign')
  g.corp.credits = 8
  exercise(g.play(add(g, 'ipo')))
  assert.ok(g.flags.terminal)
  for (const [p, t] of [[a, x], [b, y]]) {
    exercise(g.rez(p))
    use(g, p, d => pick(d, t, /New remote/))
    assert.equal(t.zone, 'installed')
  }
})

test('NRDB 276 · Wake Up Call requires a target and lets the Runner trash protected Mercs', () => {
  const g = fixture(), p = add(g, 'wake_up_call')
  g.flags.lastTrash = 1
  assert.ok(!g.canPlay(p))
  const m = install(g, 'jarogniew_mercs'), other = install(g, 'kati_jones')
  assert.ok(g.canPlay(p))
  exercise(g.play(p), d => pick(d, m, /Trash/))
  assert.equal(m.zone, 'discard')
  assert.equal(other.zone, 'installed')
})

test('NRDB 302 · Medical Breakthrough already modifies Amani Senai at the score checkpoint', () => {
  const g = fixture()
  live(g, 'amani_senai')
  for (const base of [3, 2]) {
    let seen = false
    install(g, 'daily_casts')
    exercise(g.score(agenda(g, 'medical_breakthrough')), d => {
      if (d.traceBid) { assert.equal(d.traceBid.base, base); seen = true }
      return pick(d, 'Yes', /^0/)
    })
    assert.ok(seen)
  }
})

test('NRDB 313 318 · Newest static subroutine comes first and Loki copies the granted Warden row too', () => {
  for (const last of [true, false]) {
    const g = fixture(), eli = live(g, 'eli_1_0', 'rd'), w = install(g, 'warden_fatuma', 'new')
    if (!last) exercise(g.rez(w, Infinity))
    exercise(g.play(add(g, 'wetwork_refit')), d => pick(d, eli))
    if (last) exercise(g.rez(w, Infinity))
    const rows = g.subs(eli)
    assert.equal(rows[last ? 0 : 1].origin, 'globalPrefix')
    const loki = live(g, 'loki', 'hq')
    const r = run(g)
    r.ice = loki
    exercise(registry.loki.encounter!(g, loki), d => pick(d, eli))
    const copied = g.subs(loki)
    assert.equal(copied.filter(s => s.label === rows[last ? 0 : 1].label).length, 2)
    assert.equal(copied[rows.length].origin, 'globalPrefix')
  }
})

test('NRDB 316 · Standard Procedure allows all real types, even one absent from the grip', () => {
  const g = fixture(), p = add(g, 'standard_procedure')
  g.flags.lastSuccess = 1
  exercise(g.play(p), d => {
    assert.deepEqual(new Set(d.options.map(o => o.label.toLowerCase())), new Set(['event', 'resource', 'hardware', 'program', 'ice', 'agenda', 'operation', 'upgrade', 'asset', 'identity']))
    return pick(d, 'Asset')
  })
  assert.equal(g.corp.credits, 5 - p.card.cost!)
})

test('NRDB 344 · Fast Break fixes draw count before drawing, while later installs are optional', () => {
  const g = fixture()
  for (let i = 0; i < 2; i++) g.addToScore(add(g, 'fan_site'), 'runner')
  const p = add(g, 'fast_break'), ice = add(g, 'ice_wall', 'deck'), q = add(g, 'pad_campaign')
  exercise(g.play(p), d => {
    if (d.options.some(o => o.label === '2')) {
      assert.equal(ice.zone, 'deck')
      return pick(d, '1')
    }
    if (ice.zone === 'installed') return pass(d)
    return pick(d, ice, /New remote/)
  })
  assert.equal(ice.zone, 'installed')
  assert.equal(q.zone, 'hand')
})

test('NRDB 349 · Installed ice is a legal Hangeki access, including an Imp trash', () => {
  const g = fixture(), t = install(g, 'ice_wall', 'rd'), imp = install(g, 'imp')
  g.flags.lastTrash = 1
  const op = add(g, 'hangeki')
  exercise(g.play(op), d => pick(d, t, 'Access', imp, /^Trash this card/))
  assert.equal(t.zone, 'discard')
  assert.ok(op.marks.removed)
})

test('NRDB 352 · Hunting Grounds cannot prevent an encounter trace from a condition counter', () => {
  const g = fixture(), ice = live(g, 'ice_wall', 'rd')
  const hg = install(g, 'hunting_grounds')
  exercise(g.play(add(g, 'eavesdrop')), d => pick(d, ice))
  run(g)
  exercise(g.encounterIce(ice), d => { assert.notEqual(d.focus, hg); return pass(d) })
  assert.equal(g.runner.tags, 1)
})

test('NRDB 353 · Valencia gives starting publicity without The Outfit income', () => {
  const g = fixture()
  identity(g, 'valencia_estevez_the_angel_of_cayambe')
  identity(g, 'the_outfit_family_owned_and_operated')
  exercise(g.emit('setup'))
  assert.equal(g.corp.badPub, 1)
  assert.equal(g.corp.credits, 5)
  exercise(g.badPublicity(1))
  assert.equal(g.corp.credits, 8)
})

test('NRDB 355 · Building Blocks installs before its free rez, letting 419 expose ice', () => {
  const g = fixture(), id = identity(g, '419_amoral_scammer'), t = add(g, 'ice_wall')
  let seen = false
  exercise(g.play(add(g, 'building_blocks')), d => {
    if (d.prompt === 'Expose' && id.zone === 'identity') { seen = true; assert.ok(!t.rezzed) }
    return pick(d, t, /R&D/, 'Yes')
  })
  assert.ok(seen)
  assert.ok(t.rezzed)
})

test('NRDB 574 · Winning the last point beats lethal Personal Evolution damage', () => {
  const g = fixture()
  identity(g, 'jinteki_personal_evolution')
  for (let i = 0; i < 2; i++) g.addToScore(add(g, 'priority_requisition'), 'runner')
  for (const t of [...g.runner.hand]) g.move(t, 'discard')
  const a = add(g, 'hostile_takeover')
  assert.throws(() => exercise(g.access(a)))
  assert.equal(g.winner, 'runner')
})

test('NRDB 696 · NGO Front cannot cash out between a successful run and access', () => {
  const g = fixture(), a = live(g, 'ngo_front')
  a.counters.advancement = 1
  g.active = 'runner'
  let accessed = false
  exercise(g.makeRun(a.server!), d => {
    if (g.run?.successful) {
      assert.ok(!d.options.some(o => o.kind === 'ability' && o.card === a.uid))
      if (d.focus === a) accessed = true
    }
    return pass(d)
  })
  assert.ok(accessed)
})

test('NRDB 726 727 951 · AgInfusion redirects past Front Company into an encounter or a jack-out window', () => {
  for (const defended of [true, false]) {
    const g = fixture(), id = identity(g, 'aginfusion_new_miracles_for_a_new_world')
    const a = install(g, 'ice_wall', 'rd'), target = live(g, 'front_company'), dest = target.server!
    if (defended) live(g, 'ice_wall', dest)
    g.active = 'runner'
    let phase
    exercise(g.makeRun('rd'), d => {
      if (g.run?.server === dest) {
        phase ??= g.run.phase
        if (!defended) return pick(d, 'Jack out')
      }
      if (d.side === 'corp' && d.options.some(o => o.id === id.id)) return pick(d, id)
      if (d.focus === id) return pick(d, 'Server 1')
      return pass(d)
    })
    assert.equal(a.zone, 'discard')
    assert.equal(phase, defended ? 'encounter-ice' : 'movement')
    assert.ok(!g.flags['success:' + dest])
  }
})

test('NRDB 933 · Derez with Capybara leaves the Architects trigger pending on bypass', () => {
  const g = fixture()
  identity(g, 'haas_bioroid_architects_of_tomorrow')
  const a = live(g, 'fairchild_1_0', 'hq'), b = install(g, 'eli_1_0', 'rd')
  install(g, 'malandragem')
  const c = install(g, 'capybara')
  g.active = 'runner'
  exercise(g.makeRun('hq'), d => {
    if (d.focus === c) return d.options.findIndex(o => o.answer === true)
    if (d.side === 'corp') return pick(d, b)
    return pick(d, 'Spend 1 power counter', 'Pass priority', 'Jack out')
  })
  assert.ok(!a.rezzed)
  assert.ok(b.rezzed)
})

test('NRDB 1100 · Casting Call does not make ordinary agendas active and leaves with the agenda', () => {
  for (const active of [true, false]) {
    const g = fixture(), a = add(g, active ? 'oaktown_renovation' : 'oracle_thinktank'), p = add(g, 'casting_call')
    exercise(g.play(p), d => pick(d, a, 'New remote'))
    assert.ok(a.faceup && p.host === a)
    assert.equal(g.activeCards('corp').includes(a), active)
    exercise(g.uninstall(a, 'hand'))
    assert.equal(p.zone, 'discard')
  }
})

test('NRDB 1125 · Restoring Face reveals a facedown executive to the Runner', () => {
  const g = fixture(), h = install(g, 'chairman_hiro', 'new')
  g.corp.badPub = 2
  exercise(g.play(add(g, 'restoring_face')), d => pick(d, h, '2'))
  assert.ok(g.project('runner').log.some(l => l.includes(h.card.title)))
  assert.equal(h.zone, 'discard')
  assert.equal(g.corp.badPub, 0)
})

test('NRDB 1250 · Power Shutdown can mill R&D even with nothing to trash', () => {
  const g = fixture(), n = g.corp.deck.length, op = add(g, 'power_shutdown')
  g.flags.lastRuns = 1
  exercise(g.play(op), d => pick(d, '2'))
  assert.equal(g.corp.deck.length, n - 2)
  assert.equal(op.zone, 'discard')
})

test('NRDB 1260 · Trashing Plaza on access trashes its guests before those accesses', () => {
  const g = fixture(), p = live(g, 'worlds_plaza'), m = add(g, 'pad_campaign')
  g.corp.clicks = 3
  use(g, p, d => pick(d, m))
  assert.equal(m.host, p)
  g.runner.credits = 10
  g.active = 'runner'
  exercise(g.makeRun(p.server!), d => {
    assert.notEqual(d.focus, m)
    if (g.run?.successful) return pick(d, /^Trash/, p)
    return pass(d)
  })
  assert.equal(p.zone, 'discard')
  assert.equal(m.zone, 'discard')
})

test('NRDB 1276 · Oversight creates a condition without an install and leaves with the host', () => {
  const g = fixture(), t = install(g, 'ice_wall', 'rd'), p = add(g, 'oversight_ai')
  identity(g, 'haas_bioroid_engineering_the_future')
  exercise(g.play(p), d => pick(d, t))
  assert.equal(p.host, t)
  assert.equal(g.corp.credits, 5 - p.card.cost!)
  assert.ok(!g.installed('corp').includes(p))
  exercise(g.uninstall(t, 'hand'))
  assert.equal(p.zone, 'discard')
})

test('NRDB 1394 · Secretary selects distinct programs before trashing any', () => {
  const g = fixture(), t = install(g, 'aggressive_secretary', 'new')
  t.counters.advancement = 2
  const a = install(g, 'corroder'), b = install(g, 'mimic'), c = install(g, 'yog_0')
  exercise(g.access(t), d => {
    if (d.options.some(o => o.card === b.uid)) assert.equal(a.zone, 'installed')
    return pick(d, 'Yes', a, b)
  })
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'discard')
  assert.equal(c.zone, 'installed')
})

test('NRDB 299 · Blanking suppresses the chosen printed box, preserving hosting and granted actions', () => {
  const g = fixture(), a = install(g, 'kati_jones'), b = install(g, 'fall_guy')
  const wire = add(g, 'mca_informant')
  exercise(g.play(wire), d => pick(d, a))
  const m = install(g, 'malia_z0l0k4', 'new')
  a.counters.credit = 3
  exercise(g.rez(m, Infinity), d => pick(d, a))
  assert.ok(a.marks.suppressHost)
  assert.equal(a.counters.credit, 3)
  assert.equal(wire.host, a)
  g.runner.clicks = 2
  assert.ok(registry[wire.id].abilities!(g, wire, 'runner', 'action').some(o => o.exec))
  exercise(derez(g, m))
  assert.ok(!a.marks.suppressHost)
  exercise(g.rez(m, Infinity), d => pick(d, b))
  assert.ok(!a.marks.suppressHost && b.marks.suppressHost)
})

test('NRDB 299 · Malia and Councilman resolve in active-player order and can invalidate each other', () => {
  for (const side of ['runner', 'corp'] as const) {
    const g = fixture(), c = install(g, 'councilman'), m = install(g, 'malia_z0l0k4', 'new')
    g.active = side
    exercise(g.rez(m), d => pick(d, c, 'Yes', /Derez/))
    assert.equal(m.rezzed, side === 'corp')
    assert.equal(!!c.marks.suppressHost, side === 'corp')
  }
})

test('NRDB 340 · Sportsmetal draws during a breach. Access continues at the topmost unvisited card', () => {
  for (const index of [0, 3]) {
    const g = fixture()
    identity(g, 'sportsmetal_go_big_or_go_home')
    install(g, 'r_d_interface')
    install(g, 'r_d_interface')
    g.active = 'runner'
    const last = add(g, 'breaking_news', 'deck')
    if (index === 0) for (let i = 0; i < 2; i++) add(g, 'pad_campaign', 'deck')
    const stolen = add(g, 'hostile_takeover', 'deck')
    for (let i = 0; i < index; i++) add(g, 'pad_campaign', 'deck')
    const seen = new Set<Piece>()
    exercise(g.play(add(g, 'the_makers_eye')), d => {
      if (d.focus?.id === 'pad_campaign') { assert.ok(!seen.has(d.focus)); seen.add(d.focus) }
      if (d.focus === g.corp.identity) return pick(d, /Draw/)
      return pass(d)
    })
    assert.ok(g.runner.scored.includes(stolen))
    assert.ok(g.runner.scored.includes(last))
    assert.equal(seen.size, index)
  }
})

test('NRDB 1281 · Sunset keeps visible slot identities even for facedown ice', () => {
  const g = fixture(), a = install(g, 'ice_wall', 'hq'), b = install(g, 'archer', 'hq')
  const slots = () => g.project('runner').servers.find(s => s.id === 'hq')!.ice.map(f => f.uid)
  assert.deepEqual(slots(), [a.uid, b.uid])
  exercise(g.play(add(g, 'sunset')), d => pick(d, 'HQ', b))
  assert.deepEqual(slots(), [b.uid, a.uid])
})

test('NRDB 1390 · A draw-phase score enables first-action Aggressive Negotiation', () => {
  const g = fixture(), a = agenda(g, 'hostile_takeover'), op = add(g, 'aggressive_negotiation')
  step(g, 'keep')
  step(g, 'keep')
  step(g, 'score', a)
  while (g.project('corp').phase !== 'action') step(g, 'continue')
  assert.equal(g.corp.clicks, 3)
  step(g, 'play', op)
  assert.equal(g.corp.clicks, 2)
})
test('NRDB 94 · Ark Lockdown can name a card with an empty heap', () => {
  const g = fixture(), p = add(g, 'ark_lockdown')
  assert.ok(g.canPlay(p))
  let named = false
  exercise(g.play(p), d => {
    const i = d.options.findIndex(o => o.id === 'sure_gamble')
    assert.ok(i >= 0)
    named = true
    return i
  })
  assert.ok(named)
  assert.equal(g.runner.discard.length, 0)
})
test('NRDB 346 · Saraswati prevents scoring or rez in the start window before the mandatory draw', () => {
  const g = fixture(), s = identity(g, 'saraswati_mnemonics_endless_exploration')
  const a = add(g, 'hostile_takeover'), b = add(g, 'pad_campaign')
  g.corp.clicks = 3
  for (const p of [a, b]) use(g, s, d => pick(d, p, 'New remote'))
  a.counters.advancement++
  g.serial++
  assert.ok(!g.canScore(a))
  for (const p of [a, b]) assert.ok(p.marks.lockUntilCorpTurn)
  let checked = false
  exercise(g.beginTurn('corp', g.corp), d => {
    if (d.window === 'start-window') {
      checked = true
      assert.ok(!g.canScore(a))
      assert.ok(!d.options.some(o => o.exec && o.kind === 'rez' && o.card === b.uid))
    }
    return pass(d)
  })
  assert.ok(checked)
  assert.ok(g.canScore(a))
  exercise(g.rez(b))
  assert.ok(b.rezzed)
})

test('NRDB 358 · Skorpios cannot remove Employee Strike but can replace a cost without disrupting Clone Chip', () => {
  const g = fixture()
  identity(g, 'skorpios_defense_systems_persuasive_power')
  const strike = add(g, 'employee_strike')
  exercise(g.play(strike), d => pick(d, 'Yes'))
  exercise(g.play(add(g, 'service_outage')), d => pick(d, 'Yes', strike))
  assert.equal(strike.zone, 'discard')
  const chip = install(g, 'clone_chip'), q = add(g, 'corroder', 'discard')
  use(g, chip, d => pick(d, chip, q, 'Yes'))
  assert.ok(chip.marks.removed)
  assert.equal(q.zone, 'installed')
})

test('NRDB 34 133 · Jeeves groups basic operation plays including their extra clicks', () => {
  const g = fixture()
  live(g, 'jeeves_model_bioroids')
  const a = add(g, 'blue_level_clearance'), b = add(g, 'beanstalk_royalties')
  start(g)
  step(g, 'play', a)
  assert.equal(g.corp.clicks, 1)
  step(g, 'play', b)
  assert.equal(g.corp.clicks, 1)
})

test('NRDB 133 · Jeeves counts a particular copy of a paid action independently', () => {
  for (const repeated of [false, true]) {
    const g = fixture()
    live(g, 'jeeves_model_bioroids')
    const cards = [live(g, 'marked_accounts'), live(g, 'marked_accounts'), live(g, 'marked_accounts')]
    start(g)
    for (const p of cards) step(g, 'ability', repeated ? cards[0] : p)
    assert.equal(g.corp.clicks, +repeated)
  }
})

test('NRDB 55 · The third City Hall search can pay Consulting Visit with the Jeeves click', () => {
  const g = fixture()
  live(g, 'jeeves_model_bioroids')
  const hall = live(g, 'mumbad_city_hall')
  start(g)
  const visit = add(g, 'consulting_visit', 'deck'), money = add(g, 'beanstalk_royalties', 'deck')
  const select = (t?: Piece) => {
    const v = g.project('corp')
    const o = v.actions.find(o => t ? o.card === t.uid : o.mode === 'decline' || o.label.includes('Shuffle only'))
    assert.ok(o, v.actions.map(q => q.label).join(', '))
    g.apply('corp', o.key)
  }
  for (let i = 0; i < 3; i++) {
    step(g, 'ability', hall)
    select(i === 2 ? visit : undefined)
  }
  select(money)
  assert.equal(visit.zone, 'discard')
  assert.equal(money.zone, 'discard')
  assert.equal(g.corp.clicks, 0)
})
test('NRDB 14 · A two-MU Virus frees only one ordinary MU after reassignment to MemStrips', () => {
  const g = fixture()
  install(g, 'memstrips')
  const a = install(g, 'hivemind'), b = install(g, 'yusuf')
  const regular = install(g, 'corroder')
  install(g, 'mimic')
  install(g, 'gordian_blade')
  g.runner.tags = 1
  exercise(g.play(add(g, 'bad_times')), d => {
    if (d.options.some(o => o.card === regular.uid) && !d.options.some(o => o.card === a.uid)) {
      assert.equal(a.zone, 'installed')
      assert.ok(!d.options.some(o => o.card === b.uid))
    }
    return pick(d, 'Unrestricted MU −2', a, regular)
  })
  assert.equal(a.zone, 'discard')
  assert.equal(regular.zone, 'discard')
  assert.equal(b.zone, 'installed')
  assert.equal(g.memory(), g.maxMemory())
})

test('NRDB 299 · A temporary loss of link forces a memory decision before Councilman can restore it', () => {
  const g = fixture()
  const link = install(g, 'maxwell_james'), c = install(g, 'councilman'), m = install(g, 'malia_z0l0k4', 'new')
  install(g, 'access_to_globalsec')
  const cloud = install(g, 'zu_13_key_master')
  for (let i = 0; i < 4; i++) install(g, 'mimic')
  exercise(g.rez(m), d => {
    if (d.focus === c) assert.equal(cloud.zone, 'discard')
    return pick(d, link, cloud, 'Yes', /Derez/)
  })
  assert.ok(!m.rezzed)
  assert.equal(cloud.zone, 'discard')
})
