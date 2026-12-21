import test from 'node:test'
import assert from 'node:assert/strict'
import { actions } from './driver.ts'
import { corp, runner, table, score, choose, root, hq, bank, publicity, grip, tags, scored, active, endTurn } from './agenda.ts'

test('Agenda counters move the selected search result or discarded card into HQ', () => {
  for (const id of ['project_atlas', 'project_vitruvius', 'the_basalt_spire', 'reboot_nostalgiologists']) {
    const g = choose(active(id), 'hedge_fund')
    assert.ok(g.corp.hand.some(p => p.id === 'hedge_fund'))
    assert.equal(g.corp.scored[0].counters.agenda || 0, ['reboot_nostalgiologists', 'the_basalt_spire'].includes(id) ? 1 : 0)
  }
  const glenn = choose(active('glenn_station'), 'ice_wall')
  assert.equal(hq(glenn), 2)
  assert.equal(glenn.hosted(glenn.corp.scored[0])[0].id, 'ice_wall')
  choose(glenn, a => a.card === glenn.corp.scored[0].uid)
  assert.equal(hq(glenn), 3)
})
test('Next Big Thing draws first and recycles only selected cards', () => {
  const g = choose(active('next_big_thing'), 'hedge_fund')
  if (g.decisionState().choice.choose === 'recycle') choose(g, 'decline')
  assert.equal(hq(g), 6)
  assert.equal(g.corp.deck.length, 7)
})
test('Timely Public Release inserts ice at the chosen depth', () => {
  for (const pos of [0, 1]) {
    const g = active('timely_public_release', { servers: [{ id: 'hq', ice: ['fire_wall'] }] })
    choose(g, 'ice_wall', pos ? '#positive' : '#zero')
    if (g.decisionState().choice.choose === 'install-replacement') choose(g, 'decline')
    assert.equal(g.servers.find(s => s.id === 'hq')!.ice[pos].id, 'ice_wall')
    assert.equal(bank(g), 20)
  }
})
test('Lotus Haze moves the chosen rezzed upgrade between central and remote servers', () => {
  for (const dest of ['rd', 'archives', 'remote1', 'remote3']) {
    const g = active('lotus_haze', { servers: [
      { id: 'hq', root: [{ id: 'crisium_grid', rezzed: true }] },
      { id: 'remote1', root: ['pad_campaign'] },
      { id: 'remote2', root: [{ id: 'sansan_city_grid', rezzed: true }] },
      { id: 'remote3', root: ['hostile_takeover'] },
    ] })
    choose(g, 'crisium_grid', dest)
    assert.equal(root(g, 'crisium_grid').server, dest)
    assert.equal(root(g, 'crisium_grid').rezzed, true)
    assert.equal(root(g, 'sansan_city_grid').server, 'remote2')
  }
})
test('Agenda counters can advance ice, or rez either kind of bioroid for free', () => {
  for (const id of ['firmware_updates', 'reboot_astroscript_pilot_program']) {
    const g = choose(active(id), 'ice_wall')
    assert.equal(root(g, 'ice_wall').counters.advancement, 1)
    assert.equal(g.corp.scored[0].counters.agenda || 0, id === 'firmware_updates' ? 2 : 0)
  }
  for (const id of ['eli_1_0', 'wage_workers']) {
    const g = active('sensor_net_activation', { servers: [
      { id: 'remote1', ice: [{ id: 'eli_1_0', rezzed: false }], root: [{ id: 'wage_workers', rezzed: false }] },
    ] })
    choose(g, id)
    assert.equal(root(g, id).rezzed, true)
    assert.equal(bank(g), 20)
    endTurn(g)
    assert.equal(root(g, id).rezzed, false)
  }
})

test('Faceup agendas resolve their additional install or placement after advancing', () => {
  for (const id of ['hollywood_renovation', 'new_construction']) {
    for (const target of id === 'new_construction' ? ['hostile_takeover', 'pad_campaign', 'decline'] : ['ice_wall', 'decline']) {
      const g = table('corp', { servers: [
        { id: 'remote1', ice: ['ice_wall'], root: [{ id, faceup: true, counters: { advancement: 5 } }] },
      ] })
      choose(g, a => a.kind === 'advance' && a.id === id, target)
      assert.equal(root(g, id).counters.advancement, 6)
      if (id === 'new_construction') {
        assert.equal(hq(g), target === 'decline' ? 3 : 2)
        if (target !== 'decline') assert.equal(root(g, target).rezzed, target === 'pad_campaign')
      } else assert.equal(root(g, 'ice_wall').counters.advancement || 0, target === 'decline' ? 0 : 2)
    }
  }
})

test('Scored click abilities spend the right number of clicks and pay their printed rewards', () => {
  for (const [id, clicks, reward] of [
    ['gila_hands_arcology', 2, 3], ['government_contracts', 2, 4], ['reboot_government_contracts', 2, 5],
    ['government_takeover', 1, 3], ['high_risk_investment', 1, 12], ['escalate_vitriol', 1, 2],
    ['geothermal_fracking', 1, 7], ['reboot_geothermal_fracking', 1, 9],
  ] as const) {
    const g = active(id)
    assert.equal(bank(g), 20 + reward, id)
    assert.equal(g.corp.clicks, 3 - clicks)
    if (id.includes('fracking')) assert.equal(publicity(g), 1)
  }
  for (const id of ['efficiency_committee', 'elective_upgrade']) {
    const g = active(id)
    assert.equal(g.corp.clicks, 4)
    assert.equal(actions(g).some(a => a.kind === 'advance'), id === 'elective_upgrade')
  }
  for (const id of ['executive_retreat', 'reboot_executive_retreat']) assert.equal(hq(active(id)), 5)
  assert.equal(active('domestic_sleepers').corp.points, 1)
  assert.equal(grip(active('private_security_force')), 4)
  assert.equal(scored(active('15_minutes')), 0)
  for (const id of ['astroscript_pilot_program', 'remastered_edition', 'reboot_firmware_updates'])
    assert.equal(root(choose(active(id), 'ice_wall'), 'ice_wall').counters.advancement, 1)
  const oracle = table('corp', { runner: { ...runner, scored: ['oracle_thinktank'] } })
  choose(oracle, a => a.card === oracle.runner.scored[0].uid)
  assert.equal(oracle.runner.points, 0)
  assert.equal(tags(oracle), 1)
})

test('Additional agenda abilities attach credits, pay for damage and place advancement from HQ', () => {
  assert.equal(score('ssl_endorsement').corp.scored[1].counters.credit, 9)
  const g = choose(score('broad_daylight'), true, a => a.id === 'broad_daylight')
  assert.equal(grip(g), 3)
  assert.equal(g.corp.scored[1].counters.agenda, 2)
  const grow = table('corp', { corp: { ...corp, hand: ['slash_and_burn_agriculture'] },
    servers: [{ id: 'hq', ice: ['ice_wall', 'fire_wall'] }] })
  choose(grow, a => a.kind === 'expend', 'fire_wall')
  assert.equal(root(grow, 'fire_wall').counters.advancement, 2)
})
