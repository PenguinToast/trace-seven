import assert from 'node:assert/strict'
import test from 'node:test'
import { actions } from './driver.ts'
import { access, bank, choose, corp, endTurn, grip, observer, root, run, runner, score, steal, table, tags, until } from './agenda.ts'

test('Agendas worth a different amount when stolen update the Runner score', () => {
  for (const [id, points] of [['global_food_initiative', 2], ['merger', 3], ['let_them_dream', 1]] as const) {
    const g = steal(access(id))
    assert.equal(g.runner.points, points, id)
    assert.equal(g.runner.scored[0].id, id)
  }
})

test('15 Minutes is usable from the Runner score area and removes its point', () => {
  const g = steal(access('15_minutes'))
  endTurn(g)
  choose(g, a => a.card === g.runner.scored[0].uid)
  assert.equal(g.runner.points, 0)
  assert.ok(g.corp.deck.some(p => p.id === '15_minutes'))
})

test('Agenda requirements gate the score action until the last necessary advance', () => {
  for (const [id, need] of [
    ['vanity_project', 6], ['freedom_of_information', 2], ['blood_in_the_water', 5],
    ['medical_breakthrough', 3], ['regulatory_capture', 2], ['ontological_dependence', 3],
  ] as const) {
    const g = table('corp', {
      runner: { ...runner, scored: ['medical_breakthrough'] },
      servers: [{ id: 'remote1', root: [{ id, counters: { advancement: need - 1 } }] }],
    })
    g.corp.badPub = 5
    g.runner.core = 1
    assert.ok(!actions(g).some(a => a.kind === 'score'), id)
    choose(g, a => a.kind === 'advance', a => a.kind === 'score')
    assert.equal(g.corp.scored[1].id, id)
  }
})

test('Utopia Fragment quotes the advanced agenda only and lets the Runner refuse to pay', () => {
  for (const pay of [true, false]) {
    const g = observer('utopia_fragment', {
      servers: [{ id: 'remote1', root: [{ id: 'hostile_takeover', counters: { advancement: 2 } }] }],
    })
    run(g, 'remote1')
    if (pay) steal(g)
    else choose(g, a => a.access === 'leave')
    assert.equal(g.runner.credits, pay ? 8 : 12)
    assert.equal(g.runner.points, +pay)
  }
})

test('Scored adjustments to hand size change which discards the player must make', () => {
  const g = endTurn(observer('self_destruct_chips'))
  choose(g, 'sure_gamble')
  assert.equal(grip(g), 4)
  const farm = score('remote_data_farm', { corp: { ...corp, hand: Array(7).fill('ice_wall') } })
  endTurn(farm)
  assert.equal(farm.active, 'runner')
  assert.equal(farm.corp.hand.length, 7)
})

test('Mandatory Upgrades adds a click to the next Corp turn allotment', () => {
  const g = score('mandatory_upgrades')
  assert.equal(g.corp.clicks, 3)
  endTurn(g)
  endTurn(g)
  assert.equal(g.corp.clicks, 4)
})

test('Eden waives only the first ice install charge, even over existing ice', () => {
  const g = score('eden_fragment', { corp: { ...corp, hand: ['ice_wall', 'enigma'] } })
  choose(g, a => a.id === 'ice_wall' && a.server === 'hq', 'decline')
  assert.equal(bank(g), 20)
  choose(g, a => a.id === 'enigma' && a.server === 'hq', 'decline')
  assert.equal(bank(g), 17)
})

test('Braintrust counters discount the subsequent ice rez', () => {
  const g = table('corp', { servers: [
    { id: 'remote1', root: [{ id: 'braintrust', counters: { advancement: 7 } }] },
    { id: 'hq', ice: [{ id: 'enigma', rezzed: false }] },
  ] })
  choose(g, a => a.kind === 'score')
  endTurn(g)
  const before = bank(g)
  choose(g, a => a.kind === 'run' && a.server === 'hq')
  until(g, a => a.kind === 'rez')
  assert.ok(root(g, 'enigma').rezzed)
  assert.equal(bank(g), before - 1)
})

test('Improved Tracers increases both Hunter strength and its trace base', () => {
  const g = observer('improved_tracers', { servers: [{ id: 'hq', ice: ['hunter'] }] })
  assert.equal(g.strength(root(g, 'hunter')), 5)
  run(g, 'hq')
  choose(g, 0, 2)
  assert.equal(tags(g), 3)
})

test('Net Quarantine suppresses link for only the first trace and rewards both bids', () => {
  const g = observer('net_quarantine', { servers: [{ id: 'hq', ice: ['hunter', 'hunter'] }] })
  run(g, 'hq')
  choose(g, 0, 2)
  assert.equal(tags(g), 3)
  until(g, a => a.mode === 0)
  choose(g, 2)
  assert.equal(tags(g), 3)
  assert.equal(bank(g), 22)
})

test('Water Monopoly charges for a connection but exempts virtual resources', () => {
  const g = observer('water_monopoly', { runner: { ...runner, hand: ['kati_jones', 'the_turning_wheel'] } })
  choose(g, 'kati_jones')
  assert.equal(g.runner.credits, 9)
  choose(g, 'the_turning_wheel')
  assert.equal(g.runner.credits, 7)
})

test('Rebranding Team qualifies a non-advertisement asset for Ad Blitz', () => {
  const g = score('rebranding_team', { corp: { ...corp, hand: ['ad_blitz', 'jackson_howard'] } })
  choose(g, 'ad_blitz', 1, 'jackson_howard', 'new')
  assert.ok(root(g, 'jackson_howard').rezzed)
})

test('Vulnerability Audit cannot score this turn even after a full Psychographics', () => {
  const g = table('corp', {
    corp: { ...corp, hand: ['vulnerability_audit', 'psychographics'] },
    runner: { ...runner, tags: 4 }, servers: [],
  })
  choose(g, 'vulnerability_audit', 'psychographics', 4)
  const agenda = root(g, 'vulnerability_audit')
  assert.equal(agenda.counters.advancement, 4)
  assert.equal(bank(g), 16)
  assert.ok(!actions(g).some(a => a.kind === 'score'))
  endTurn(g)
  endTurn(g)
  choose(g, a => a.kind === 'score')
  assert.ok(g.corp.scored.includes(agenda))
})

test('Azef Protocol cannot score until the Corp supplies a second installed card', () => {
  const g = table('corp', { servers: [
    { id: 'remote1', root: [{ id: 'azef_protocol', counters: { advancement: 3 } }] },
  ] })
  choose(g, a => a.kind === 'credit')
  assert.ok(!actions(g).some(a => a.kind === 'score'))
  choose(g, a => a.id === 'ice_wall' && a.server === 'hq', a => a.kind === 'score')
  if (actions(g).some(a => a.kind === 'select')) choose(g, 'ice_wall')
  assert.equal(grip(g), 3)
  assert.equal(g.corp.scored[1].id, 'azef_protocol')
  assert.ok(!root(g, 'ice_wall'))
})

test('The Cleaners also augments unpreventable meat damage from Flare', () => {
  const g = observer('the_cleaners', { servers: [{ id: 'hq', ice: ['flare'] }], rig: [] })
  run(g, 'hq')
  choose(g, 0, 0)
  assert.equal(grip(g), 2)
  assert.ok(!g.run)
})
