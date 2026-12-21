import test from 'node:test'
import assert from 'node:assert/strict'
import { add, board, scored as held, start } from '../rulings/legacyBoardHelpers.ts'
import { actions } from './driver.ts'
import { corp, runner, rig, table, score, choose, root, hq, bank, publicity, grip, tags, scored, active, run, access, steal, observer, endTurn, runnerCredits } from './agenda.ts'

test('Award Bait places only the chosen number of counters during access', () => {
  for (const n of [-1, 0, 1, 2]) {
    const g = access('award_bait')
    if (n < 0) choose(g, 'decline')
    else {
      choose(g, 'ice_wall')
      assert.equal(g.project('corp').focus?.id, 'ice_wall')
      choose(g, n)
    }
    assert.equal(g.actingSeat, 'runner')
    steal(g)
    assert.equal(root(g, 'ice_wall').counters.advancement || 0, Math.max(n, 0))
    assert.equal(g.runner.scored[0].id, 'award_bait')
  }
})
test('Palooza income and Plausible Deniability protection resolve before the steal', () => {
  for (const yes of [false, true]) {
    const payout = choose(access('explode_a_palooza'), yes)
    assert.equal(bank(payout), yes ? 25 : 20)
    assert.equal(steal(payout).runner.scored.length, 1)
    const shield = choose(access('reboot_plausible_deniability'), yes)
    assert.equal(bank(shield), yes ? 18 : 20)
    if (!yes) steal(shield)
    else assert.ok(!actions(shield).some(a => a.access === 'steal'))
    assert.equal(shield.runner.scored.length, yes ? 0 : 1)
  }
})
test('Stealing can cost a program, two installed cards, or a grip card', () => {
  const drone = choose(steal(access('sds_drone_deployment')), 'mimic')
  assert.equal(drone.runner.discard[0].id, 'mimic')
  const degree = choose(steal(access('degree_mill')), 'akamatsu_mem_chip', 'corroder')
  assert.equal(degree.runner.deck.length, 7)
  assert.deepEqual(degree.rig.map(p => p.id), ['daily_casts', 'mimic'])
  const mind = choose(steal(access('reboot_mindmap_optimization')), 'sure_gamble')
  assert.equal(grip(mind), 4)
  for (const g of [drone, degree, mind]) assert.equal(g.runner.scored.length, 1)
})
test('The Basalt Spire can recover from Archives after being stolen', () => {
  for (const yes of [false, true]) {
    const g = choose(steal(access('the_basalt_spire')), yes)
    assert.equal(g.actingSeat, yes ? 'corp' : 'runner')
    if (yes) choose(g, 'hedge_fund')
    assert.equal(hq(g), yes ? 4 : 3)
    assert.equal(g.runner.scored.length, 1)
    assert.equal(g.corp.discard.some(p => p.id === 'hedge_fund'), !yes)
    assert.equal(g.actingSeat, 'runner')
    assert.ok(!g.run)
  }
})
test('Divested Trust can forfeit, decline, or skip a window shared with another copy', () => {
  const id = 'divested_trust'
  for (const answer of [true, false, 'skip-window']) {
    const copies = answer === 'skip-window' ? [id, id] : [id]
    const g = board()
    copies.forEach(id => held(g, id))
    start(g)
    add(g, 'hostile_takeover', 'deck')
    const credits = bank(g)
    choose(steal(run(g, 'rd')), answer)
    assert.equal(g.runner.scored.length, answer === true ? 0 : 1)
    assert.equal(scored(g), copies.length - Number(answer === true))
    assert.equal(bank(g) - credits, answer === true ? 5 : 0)
  }
})

test('Agenda steal costs are charged only if the Runner chooses to steal', () => {
  for (const [id, credits, clicks, damage] of [
    ['bellona', 5, 0, 0], ['melies_city_luxury_line', 0, 1, 0],
    ['napd_contract', 4, 0, 0], ['reboot_napd_contract', 3, 0, 0],
    ['ikawah_project', 2, 1, 0], ['reboot_ikawah_project', 2, 1, 0],
    ['fetal_ai', 2, 0, 0], ['reboot_fetal_ai', 2, 0, 0], ['obokata_protocol', 0, 0, 4],
  ] as const) {
    for (const yes of [false, true]) {
      const g = access(id)
      const before = grip(g)
      assert.equal(before, id.endsWith('fetal_ai') ? 3 : 5)
      choose(g, a => a.access === (yes ? 'steal' : 'leave'))
      assert.equal(g.runner.scored.length, Number(yes))
      assert.equal(g.runner.credits, 12 - (yes ? credits : 0))
      assert.equal(g.runner.clicks, 2 - (yes ? clicks : 0))
      assert.equal(grip(g), before - (yes ? damage : 0))
    }
  }
})
test('The Future Perfect and See How They Run keep secret bids across a restart', () => {
  for (const bid of [1, 2]) {
    for (const id of ['the_future_perfect', 'reboot_the_future_perfect']) {
      const g = choose(access(id), 1, bid)
      assert.equal(actions(g).some(a => a.access === 'steal'), bid === 1)
      if (bid === 1) assert.equal(steal(g).runner.scored.length, 1)
    }
    const g = choose(score('see_how_they_run'), 1, bid)
    assert.equal(g.runner.core, bid === 1 ? 0 : 1)
    assert.equal(tags(g), 3)
    assert.equal(grip(g), 4)
  }
})
test('Dedicated Neural Net gives the Corp the HQ selection only on mismatched bids', () => {
  for (const bid of [0, 1]) {
    const g = run(observer('dedicated_neural_net', { servers: [] }), 'hq')
    choose(g, 0, bid)
    if (bid) {
      choose(g, 'hostile_takeover')
      assert.equal(steal(g).runner.scored[0].id, 'hostile_takeover')
    } else assert.equal(g.actingSeat, 'runner')
  }
})
test('Agenda traces persist both bids and apply consequences only on success', () => {
  for (const success of [true, false]) {
    const paper = score('paper_trail', { rig: [...rig, 'kati_jones'] })
    choose(paper, 0, success ? 0 : 6)
    assert.equal(paper.rig.some(t => t.id === 'kati_jones'), !success)
    for (const id of ['restructured_datapool', 'reboot_restructured_datapool']) {
      const g = active(id)
      choose(g, 2, success ? 0 : 6)
      assert.equal(tags(g), success ? 3 : 2)
    }
  }
})

test('Access effects apply before an agenda changes hands', () => {
  const city = table('runner', { servers: [{ id: 'remote1', root: [
    { id: 'city_works_project', counters: { advancement: 1 } },
  ] }] })
  assert.equal(grip(run(city, 'remote1')), 2)
  assert.equal(steal(city).runner.scored.length, 1)
  for (const id of ['tgtbt', 'reboot_tgtbt']) {
    const g = access(id)
    assert.equal(tags(g), id === 'tgtbt' ? 3 : 4)
    assert.equal(steal(g).runner.scored.length, 1)
  }
  const qpm = access('quantum_predictive_model')
  assert.equal(qpm.corp.scored[0].id, 'quantum_predictive_model')
  assert.equal(qpm.runner.scored.length, 0)
})

test('Stolen agendas apply their own damage, tags, credits and counters', () => {
  for (const [id, effect, change] of [
    ['fujii_asset_retrieval', grip, -2], ['sting', grip, -1],
    ['tomorrows_headline', tags, 1], ['oracle_thinktank', tags, 1],
    ['clone_retirement', publicity, 1], ['witch_hunt', publicity, 1], ['vulcan_coverup', publicity, 1],
    ['reboot_vulcan_coverup', publicity, 1], ['hyperloop_extension', bank, 3], ['improved_protein_source', runnerCredits, 4],
  ] as const) {
    const g = access(id), before = effect(g)
    steal(g)
    assert.equal(effect(g), before + change, id)
  }
  for (const [id, kind, count] of [
    ['ssl_endorsement', 'credit', 9], ['next_big_thing', 'agenda', 1], ['project_vacheron', 'agenda', 4],
  ] as const) {
    const g = steal(access(id))
    assert.equal(g.runner.scored[0].counters[kind], count)
    if (id === 'project_vacheron') {
      assert.equal(g.runner.points, 0)
      endTurn(g)
      endTurn(g)
      assert.equal(g.runner.scored[0].counters.agenda, 3)
    }
  }
  const bacteria = choose(steal(access('bacterial_programming')), false)
  assert.equal(bacteria.corp.deck[0].id, 'ice_wall')
  assert.equal(bacteria.actingSeat, 'runner')
  assert.ok(!bacteria.run)
  const message = table('runner', { servers: [
    { id: 'remote1', root: ['send_a_message'] }, { id: 'hq', ice: [{ id: 'eli_1_0', rezzed: false }] },
  ] })
  choose(steal(run(message, 'remote1')), 'eli_1_0')
  assert.equal(root(message, 'eli_1_0').rezzed, true)
})

test('Reboot Award Bait can place three counters', () => {
  const g = choose(access('reboot_award_bait'), 'fire_wall', 3)
  assert.equal(root(g, 'fire_wall').counters.advancement, 3)
})

test('Run events and net damage prevention can interrupt agenda resolution', () => {
  const citizen = observer('better_citizen_program', { runner: { ...runner, hand: ['account_siphon'] } })
  choose(citizen, 'account_siphon', true)
  assert.equal(tags(citizen), 3)
  const fetal = table('runner', { rig: ['net_shield'], servers: [],
    corp: { ...corp, deck: ['fetal_ai', ...corp.deck!] } })
  choose(run(fetal, 'rd'), true)
  assert.equal(grip(fetal), 4)
  assert.equal(steal(fetal).runner.credits, 9)
})
