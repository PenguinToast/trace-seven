import assert from 'node:assert/strict'
import test from 'node:test'
import type { Match } from '../../engine.ts'
import type { Puzzle } from '../../puzzles/types.ts'
import { actions } from './driver.ts'
import { tagCount } from '../../engine/requirements.ts'
import { table, bank, choose, corp, endTurn, grip, hq, publicity, root, run, runner, tags, until } from './agenda.ts'

function play(id: string, setup: Partial<Puzzle> = {}) {
  const g = table('corp', {
    flags: { lastRuns: 2, lastSuccess: 1, lastSteal: 1, lastStolenPoints: 2, lastResources: 1, lastAccessTrash: 1 },
    runner: { ...runner, scored: ['offworld_office'] },
    servers: [
      { id: 'remote1', root: [{ id: 'offworld_office', counters: { advancement: 4 } }], ice: ['enigma'] },
      { id: 'remote2', root: ['pad_campaign'], ice: [{ id: 'ice_wall', counters: { advancement: 1 } }] },
    ],
    ...setup,
    corp: { ...corp, identity: 'nisei_division_the_next_generation', ...setup.corp,
      hand: [id, ...setup.corp?.hand ?? corp.hand!] },
  })
  if (id === 'myoshu' || id === 'neurospike') choose(g, a => a.kind === 'score')
  return choose(g, a => a.kind === 'play' && a.id === id)
}

test('Operation income counts the relevant cards, servers, advances and previous runs', () => {
  for (const [id, net] of [
    ['successful_demonstration', 5], ['stock_buy_back', 2], ['sweeps_week', 4],
    ['diversified_portfolio', 1], ['mass_commercialization', 4], ['peak_efficiency', 1],
    ['your_digital_life', 1], ['restructure', 5], ['armed_asset_protection', 3],
    ['subliminal_messaging', 1], ['green_level_clearance', 2], ['violet_level_clearance', 3],
    ['medical_research_fundraiser', 5], ['market_forces', 6], ['vulture_fund', 7],
  ] as const) {
    const g = play(id)
    assert.equal(bank(g), 20 + net, id)
    if (id === 'medical_research_fundraiser') assert.equal(g.runner.credits, 15)
    if (id === 'market_forces') assert.equal(g.runner.credits, 6)
    if (id === 'subliminal_messaging') assert.equal(g.corp.clicks, 3)
    if (id === 'vulture_fund') assert.equal(publicity(g), 1)
    if (id === 'violet_level_clearance') assert.equal(hq(g), 7)
  }
  const bailout = play('too_big_to_fail', { corp: { identity: 'nisei_division_the_next_generation', credits: 9 } })
  assert.equal(bank(bailout), 16)
  assert.equal(publicity(bailout), 1)
  assert.equal(play('economic_warfare').runner.credits, 8)
})
test('Operation draw, click, score and purge effects complete in the match', () => {
  for (const [id, size] of [['corporate_shuffle', 5], ['election_day', 5], ['anonymous_tip', 6]] as const)
    assert.equal(hq(play(id)), size)
  for (const id of ['biotic_labor', 'nanomanagement']) assert.equal(play(id).corp.clicks, 4)
  const change = play('game_changer')
  assert.equal(change.corp.clicks, 3)
  assert.equal(change.corp.other[0].marks.removed, 1)
  assert.equal(endTurn(play('load_testing')).runner.clicks, 3)
  const points = play('myoshu')
  assert.equal(points.corp.scored.at(-1)!.id, 'myoshu')
  const purge = play('cyberdex_trial', { rig: [{ id: 'leech', counters: { virus: 3 } }] })
  assert.equal(purge.rig[0].counters.virus || 0, 0)
})
test('Tagged and run-dependent operations apply damage and tags to the Runner', () => {
  for (const [id, loss] of [
    ['traffic_accident', 2], ['scorched_earth', 4], ['boom', 7],
    ['neural_emp', 1], ['high_profile_target', 4],
  ] as const) {
    const g = play(id, { runner: { ...runner, hand: Array(8).fill('sure_gamble') } })
    assert.equal(grip(g), 8 - loss, id)
  }
  assert.equal(tags(play('distributed_tracing')), 3)
  assert.equal(tags(play('big_brother')), 4)
  for (const pay of [false, true]) {
    const g = choose(play('public_trail'), pay ? 'pay' : 'take-tag')
    assert.equal(tags(g), pay ? 2 : 3)
    assert.equal(g.runner.credits, pay ? 4 : 12)
  }
})
test('Trace operations apply their printed margins, damage and consequences of failed traces', () => {
  for (const [id, added] of [
    ['hard_hitting_news', 4], ['sea_source', 1], ['midseason_replacements', 7], ['threat_level_alpha', 2],
  ] as const) {
    const g = choose(play(id), 2, 0)
    assert.equal(tags(g), 2 + added, id)
    const lost = choose(play(id), 2, 8)
    assert.equal(tags(lost), 2, id)
  }
  assert.equal(grip(choose(play('punitive_counterstrike'), 0, 0)), 3)
  for (const id of ['invasion_of_privacy', 'hellion_alpha_test', 'hellion_beta_test']) {
    const g = choose(play(id), 0, 2)
    assert.equal(publicity(g), 1)
    assert.equal(g.rig.length, 3)
  }
})
test('Installation and advancement operations select a card and destination', () => {
  const flood = choose(play('flood_the_market'), 'ice_wall')
  assert.equal(root(flood, 'ice_wall').counters.advancement, 3)
  const interns = choose(play('interns'), 'hostile_takeover', 'new')
  assert.equal(root(interns, 'hostile_takeover').zone, 'installed')
  const top = choose(play('top_down_solutions'), 'ice_wall', 'rd', 'decline')
  assert.equal(hq(top), 4)
  assert.equal(top.servers.find(t => t.id === 'rd')!.ice[0].id, 'ice_wall')
})

function selectIfAsked(g: Match, id: string) {
  if (g.project(g.actingSeat).actions.some(a => a.id === id && a.kind === 'select')) choose(g, id)
}

test('Currents react to later score, successful run and event windows', () => {
  const clones = choose(play('clones_are_not_people'), a => a.kind === 'score')
  if (clones.decisionState().choice.choose === 'trigger-order') choose(clones, 'clones_are_not_people')
  assert.ok(clones.corp.scored.some(p => p.id === 'clones_are_not_people'))
  for (const id of ['paywall_implementation', 'argus_crackdown']) {
    const g = play(id, { servers: [{ id: 'rd', ice: ['neural_katana'] }] })
    endTurn(g)
    const before = bank(g)
    run(g, 'rd')
    if (id === 'paywall_implementation') assert.equal(bank(g), before + 1)
    else assert.equal(grip(g), 0)
  }
  for (const id of ['rolling_brownout', 'targeted_marketing']) {
    const g = play(id)
    if (id === 'targeted_marketing') choose(g, 'sure_gamble')
    endTurn(g)
    const before = bank(g)
    choose(g, 'sure_gamble')
    assert.equal(bank(g), before + (id === 'rolling_brownout' ? 1 : 10))
  }
})
test('Door to Door resolves trace damage or a new tag at Runner turn start', () => {
  for (const tagged of [false, true]) {
    const g = play('door_to_door', { runner: { ...runner, tags: Number(tagged) } })
    choose(endTurn(g), 2, 0)
    assert.equal(grip(g), tagged ? 4 : 5)
    assert.equal(tags(g), 1)
  }
})
test('Kill Switch traces on both agenda score and access', () => {
  const g = play('kill_switch', { corp: { ...corp, deck: ['hostile_takeover', ...corp.deck!] } })
  choose(g, a => a.kind === 'score')
  if (g.decisionState().choice.choose === 'trigger-order') choose(g, 'kill_switch')
  choose(g, 0, 0)
  assert.equal(g.runner.core, 1)
  endTurn(g)
  choose(run(g, 'rd'), 0, 0)
  assert.equal(g.runner.core, 2)
})
test('Manhunt and Eavesdrop trace on successful run and ice encounter respectively', () => {
  const hand = play('manhunt')
  choose(run(endTurn(hand), 'rd'), 0, 0)
  assert.equal(tags(hand), 3)
  const ice = choose(play('eavesdrop'), 'ice_wall')
  choose(run(endTurn(ice), 'remote2'), 0, 0)
  assert.equal(tags(ice), 3)
})
test('Advancing a public agenda with Transparency Initiative returns the advance credit', () => {
  const g = play('transparency_initiative')
  selectIfAsked(g, 'offworld_office')
  const agenda = root(g, 'offworld_office')
  const view = g.project('runner').servers.find(s => s.id === 'remote1')
  assert.equal(view?.root[0].id, 'offworld_office')
  const before = bank(g)
  choose(g, a => a.kind === 'advance' && a.id === 'offworld_office')
  assert.ok(g.subtype(agenda, 'public'))
  assert.equal(agenda.counters.advancement, 5)
  assert.equal(bank(g), before)
  choose(g, a => a.kind === 'score')
  assert.ok(g.corp.scored.includes(agenda))
  assert.ok(!g.subtype(agenda, 'public'))
})
test('Casting Call tags the Runner on access and MCA Informant can pay to trash its host', () => {
  const cast = play('casting_call')
  selectIfAsked(cast, 'hostile_takeover')
  choose(cast, 'new')
  run(endTurn(cast), root(cast, 'hostile_takeover').server!)
  assert.equal(tags(cast), 4)
  const mca = play('mca_informant', { rig: ['kati_jones', 'lucky_charm'] })
  selectIfAsked(mca, 'kati_jones')
  assert.equal(tagCount(mca), 3)
  if (mca.active === 'corp') endTurn(mca)
  choose(mca, a => a.id === 'mca_informant')
  assert.ok(mca.runner.discard.some(t => t.id === 'kati_jones'))
  assert.ok(mca.corp.discard.some(t => t.id === 'mca_informant'))
  assert.equal(tagCount(mca), 2)
  assert.equal(mca.runner.credits, 10)
})
test('Hosted conditions resolve distinctly on a full break and on passing ice', () => {
  for (const id of ['bioroid_efficiency_research', 'oversight_ai', 'rover_algorithm']) {
    const g = play(id, { servers: [{ id: 'rd', ice: [{ id: 'eli_1_0', rezzed: id === 'rover_algorithm' }] }] })
    selectIfAsked(g, 'eli_1_0')
    const ice = root(g, 'eli_1_0')
    assert.ok(ice.rezzed)
    const condition = g.hosted(ice)[0]
    endTurn(g)
    choose(g, a => a.kind === 'run' && a.server === 'rd')
    until(g, a => a.id === 'corroder' && a.dynamic === 'auto-pump-and-break')
    if (id === 'rover_algorithm') {
      until(g, a => a.kind === 'jack-out')
      assert.equal(condition.counters.power, 1)
    } else {
      assert.equal(condition.zone, 'discard')
      if (id === 'oversight_ai') assert.equal(ice.zone, 'discard')
      else assert.equal(ice.rezzed, false)
    }
  }
})
test('Unleash finishes its additional tag cost before rezzing the chosen ice', () => {
  const g = play('unleash', {
    servers: [{ id: 'remote1', ice: [{ id: 'ice_wall', rezzed: false }, { id: 'enigma', rezzed: false }] }],
  })
  choose(g, 'ice_wall', 'decline')
  assert.equal(tags(g), 1)
  assert.ok(root(g, 'ice_wall').rezzed)
})

test('Political Dealings can install an agenda drawn during Anonymous Tip', () => {
  const g = play('anonymous_tip', { servers: [{ id: 'remote1', root: [{ id: 'political_dealings', rezzed: true }] }] })
  choose(g, true, 'new')
  assert.equal(hq(g), 5)
  assert.equal(root(g, 'hostile_takeover').zone, 'installed')
})
test('Unleash can rez the ice installed by Synapse during its tag cost', () => {
  const g = play('unleash', {
    corp: { ...corp, identity: 'synapse_global_faster_than_thought', hand: ['tithe'] },
    servers: [{ id: 'rd', ice: [{ id: 'ice_wall', rezzed: false }] }],
  })
  choose(g, 'tithe', 'hq', 'tithe', 'decline')
  assert.equal(tags(g), 1)
  assert.ok(root(g, 'tithe').rezzed)
  assert.equal(root(g, 'ice_wall').rezzed, false)
})

test('Operation income respects face cost, a Double and a Terminal', () => {
  assert.equal(bank(play('government_subsidy')), 25)
  assert.equal(bank(play('beanstalk_royalties')), 23)
  const blue = play('blue_level_clearance')
  assert.equal(bank(blue), 23)
  assert.equal(hq(blue), 5)
  assert.equal(blue.corp.clicks, 1)
  const ipo = play('ipo')
  assert.equal(bank(ipo), 25)
  assert.ok(!actions(ipo).some(a => a.kind === 'credit' && ipo.active === 'corp'))
})

test('Operation costs can remove a tag to score a point or deal meat damage', () => {
  const backroom = play('backroom_machinations')
  assert.equal(tags(backroom), 1)
  assert.equal(backroom.corp.points, 2)
  const line = play('end_of_the_line')
  assert.equal(tags(line), 1)
  assert.equal(grip(line), 1)
  assert.equal(grip(play('neurospike')), 3)
})

test('Petty Cash refunds its click only when played from Archives', () => {
  const normal = play('petty_cash')
  assert.equal(bank(normal), 22)
  assert.equal(normal.corp.clicks, 2)
  assert.ok(!actions(normal).some(a => a.kind === 'play' && a.id === 'petty_cash'))
  const g = table('corp', { corp: { ...corp, discard: ['petty_cash'] }, servers: [] })
  choose(g, a => a.kind === 'play' && a.id === 'petty_cash')
  assert.equal(bank(g), 23) // Building a Better World also gains a credit.
  assert.equal(g.corp.clicks, 3)
  assert.ok(!g.corp.discard.length)
})

test('Lateral Growth pays out whether or not the Corp chooses to install', () => {
  for (const install of [false, true]) {
    const g = play('lateral_growth')
    if (install) choose(g, 'ice_wall', 'remote1', 'decline')
    else choose(g, 'decline')
    assert.equal(bank(g), install ? 21 : 22)
    assert.equal(g.servers.find(s => s.id === 'remote1')!.ice.length, install ? 2 : 1)
  }
})

test('Defective Brainchips augments the first Hypoxia only', () => {
  const g = play('defective_brainchips', { corp: { ...corp, hand: ['hypoxia', 'hypoxia'] } })
  choose(g, 'hypoxia')
  assert.equal(g.runner.core, 2)
  choose(g, 'hypoxia')
  assert.equal(g.runner.core, 3)
  assert.equal(grip(g), 2)
  if (g.active === 'corp') endTurn(g)
  assert.equal(g.runner.clicks, 2)
})

test('Current and lockdown steal costs are paid only on a confirmed steal', () => {
  for (const [id, fee] of [['predictive_algorithm', 2], ['napd_cordon', 8]] as const) {
    for (const pay of [false, true]) {
      const g = play(id, { servers: [{ id: 'remote1', root: [{ id: 'hostile_takeover', counters: { advancement: 2 } }] }] })
      endTurn(g)
      run(g, 'remote1')
      choose(g, a => a.access === (pay ? 'steal' : 'leave'))
      assert.equal(g.runner.credits, 12 - (pay ? fee : 0))
      assert.equal(g.runner.points, 2 + Number(pay))
      assert.equal(g.corp.discard.some(p => p.id === id), pay && id === 'predictive_algorithm')
    }
  }
})

test('Run taxes apply only on the first basic run of the turn', () => {
  for (const click of [false, true]) {
    const g = play(click ? 'enhanced_login_protocol' : 'service_outage', { servers: [] })
    endTurn(g)
    for (const turnRun of [1, 2]) {
      run(g, 'rd')
      assert.equal(g.runner.credits, click ? 12 : 11)
      assert.equal(g.runner.clicks, 4 - turnRun - Number(click))
      choose(g, a => a.access === 'leave')
    }
  }
})

test('Currents change the first install price and the end-of-turn discard', () => {
  for (const [current, target, price] of [
    ['scarcity_of_resources', 'kati_jones', 4], ['cerebral_static', 'yog_0', 5],
  ] as const) {
    const g = play(current, { runner: { ...runner, hand: [target] } })
    endTurn(g)
    choose(g, target)
    assert.equal(g.runner.credits, 12 - price)
    assert.ok(g.rig.some(p => p.id === target))
  }
  const curfew = play('enforced_curfew')
  endTurn(curfew)
  endTurn(curfew)
  choose(curfew, 'sure_gamble')
  assert.equal(grip(curfew), 4)
})

test('Surveillance Sweep puts the Runner bid first on a run trace', () => {
  const g = play('surveillance_sweep', { servers: [{ id: 'rd', ice: ['hunter'] }] })
  endTurn(g)
  run(g, 'rd')
  assert.equal(g.actingSeat, 'runner')
  choose(g, 2)
  assert.equal(g.actingSeat, 'corp')
  choose(g, 1)
  assert.equal(tags(g), 3)
})

test('Lag Time and NEXT affect ice strength but only NEXT prevents bioroid click breaks', () => {
  for (const locked of [true, false]) {
    const g = play(locked ? 'next_activation_command' : 'lag_time', {
      corp: { ...corp, hand: ['napd_cordon'] }, servers: [{ id: 'rd', ice: ['eli_1_0'] }],
    })
    assert.equal(actions(g).some(a => a.id === 'napd_cordon' && a.kind === 'play'), !locked)
    assert.equal(g.strength(root(g, 'eli_1_0')), locked ? 6 : 5)
    endTurn(g)
    choose(g, a => a.kind === 'run' && a.server === 'rd')
    while (!actions(g).some(a => a.dynamic === 'auto-pump-and-break')) choose(g, a => a.kind === 'continue')
    assert.equal(actions(g).some(a => a.kind === 'runner-ability' && a.id === 'eli_1_0'), !locked)
    choose(g, a => a.dynamic === 'auto-pump-and-break')
    assert.equal(g.runner.credits, locked ? 6 : 7)
  }
})

test('Sub Boost adds a barrier subtype that Corroder can break', () => {
  const g = play('sub_boost', { servers: [{ id: 'rd', ice: ['enigma'] }] })
  selectIfAsked(g, 'enigma')
  endTurn(g)
  choose(g, a => a.kind === 'run' && a.server === 'rd')
  until(g, a => a.id === 'corroder' && a.dynamic === 'auto-pump-and-break')
  assert.ok(g.subtype(root(g, 'enigma'), 'barrier'))
  assert.equal(g.runner.credits, 9)
})

test('An Offer You Can’t Refuse scores if the Runner refuses to pay the server toll', () => {
  for (const pay of [false, true]) {
    const g = play('an_offer_you_cant_refuse', { servers: [
      { id: 'rd', root: [{ id: 'reduced_service', rezzed: true, counters: { power: 1 } }], ice: ['ice_wall'] },
    ] })
    choose(g, 'rd')
    assert.equal(g.decisionState().choice.choose, 'pay-run-toll')
    choose(g, pay)
    assert.equal(g.corp.points, pay ? 1 : 2)
    assert.equal(g.runner.credits, pay ? 10 : 12)
    assert.equal(g.run?.server, pay ? 'rd' : undefined)
  }
})

test('MCA Informant makes Quantum Predictive Model score while the Runner has no actual tags', () => {
  const g = play('mca_informant', {
    runner: { ...runner, tags: 0 }, rig: ['kati_jones'],
    servers: [{ id: 'remote1', root: ['quantum_predictive_model'] }],
  })
  selectIfAsked(g, 'kati_jones')
  if (g.active === 'corp') endTurn(g)
  run(g, 'remote1')
  assert.equal(g.runner.tags, 0)
  assert.equal(g.corp.scored[1].id, 'quantum_predictive_model')
  assert.equal(g.runner.points, 0)
})

test('Targetless Mitosis and Retribution warn the Corp and remain playable', () => {
  for (const id of ['mitosis', 'retribution']) {
    const g = table('corp', { corp: { ...corp, hand: [id] }, rig: [], servers: [] })
    choose(g, a => a.kind === 'credit')
    assert.ok(actions(g).find(a => a.id === id)?.playWarning)
    choose(g, id)
    assert.ok(g.corp.discard.some(p => p.id === id))
    assert.equal(g.corp.clicks, id === 'mitosis' ? 0 : 1)
  }
})
