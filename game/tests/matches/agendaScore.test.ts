import test from 'node:test'
import assert from 'node:assert/strict'
import { type Match } from '../../engine.ts'
import { actions, move, reopen } from './driver.ts'
import { type Effect, corp, runner, rig, table, score, choose, root, hq, bank, publicity, grip, tags, installed, scored, runnerCredits } from './agenda.ts'

for (const [id, effect, yes, no] of [
  ['cyberdex_sandbox', bank, 24, 20], ['illicit_sales', bank, 29, 26],
  ['post_truth_dividend', hq, 4, 3], ['superconducting_hub', hq, 5, 3],
  ['salvo_testing', grip, 4, 5], ['next_wave_2', (g: Match) => g.runner.core, 1, 0],
  ['posted_bounty', tags, 3, 2], ['reboot_posted_bounty', scored, 1, 2],
  ['broad_daylight', (g: Match) => g.corp.scored[1].counters.agenda, 3, 2],
  ['reboot_genetic_resequencing', (g: Match) => g.corp.scored[0].counters.agenda || 0, 1, 0],
] as const) test(id + ' resolves both answers on score', () => {
  assert.equal(effect(choose(score(id), true)), yes)
  assert.equal(effect(choose(score(id), false)), no)
})

for (const [id, effect, values] of [
  ['armed_intimidation', tags, [2, 4]], ['reboot_armed_intimidation', tags, [2, 5]],
  ['clone_retirement', publicity, [2, 1]], ['veterans_program', publicity, [2, 1, 0]],
  ['reboot_veterans_program', publicity, [2, 1, 0]], ['profiteering', bank, [20, 25, 30, 35]],
  ['meteor_mining', bank, [27, 20, 20]],
] as const) test(id + ' resolves each available amount or consequence', () => {
  for (const [n, value] of values.entries()) {
    const g = score(id, id === 'meteor_mining' ? { runner: { ...runner, hand: Array(8).fill('sure_gamble') } } : {})
    choose(g, id.includes('armed_intimidation') ? n ? '#positive' : '#zero' : n)
    assert.equal(effect(g), value)
    if (id.includes('armed_intimidation')) assert.equal(grip(g), n ? 5 : 0)
    if (id === 'meteor_mining') assert.equal(grip(g), n === 2 ? 1 : 8)
  }
})

for (const [id, target, effect, yes, no] of [
  ['above_the_law', 'daily_casts', installed, 2, 3], ['reboot_character_assassination', 'daily_casts', installed, 2, 3],
  ['bifrost_array', 'hostile_takeover', bank, 27, 20],
  ['genetic_resequencing', 'hostile_takeover', (g: Match) => g.corp.scored[0].counters.agenda ?? 0, 1, 0],
  ['regenesis', 'hostile_takeover', scored, 3, 2],
  ...['priority_requisition', 'reboot_priority_requisition', 'send_a_message'].map(id =>
    [id, 'eli_1_0', (g: Match) => Number(root(g, 'eli_1_0').rezzed), 1, 0] as const),
] as const) test(id + ' applies only the chosen score effect', () => {
  assert.equal(effect(choose(score(id), target)), yes)
  assert.equal(effect(choose(score(id), 'decline')), no)
})

test('Elivagar can derez either the asset or the ice, or leave both rezzed', () => {
  for (const pick of ['pad_campaign', 'next_bronze', 'decline']) {
    const g = choose(score('elivagar_bifurcation'), pick)
    assert.equal(root(g, 'pad_campaign').rezzed, pick !== 'pad_campaign')
    assert.equal(root(g, 'next_bronze').rezzed, pick !== 'next_bronze')
  }
})

test('Unorthodox Predictions blocks exactly the chosen subtype', () => {
  for (const [mode, subtype] of ['sentry', 'code gate', 'barrier'].entries()) {
    const g = choose(score('unorthodox_predictions'), mode)
    assert.deepEqual(Object.keys(g.flags).filter(k => k.startsWith('blockSubtype:')), ['blockSubtype:' + subtype])
  }
})
test('Brain Rewiring can decline, draw for zero, or replace random cards for credits', () => {
  for (const n of [-1, 0, 3]) {
    const g = choose(score('brain_rewiring'), n === -1 ? '#negative' : n)
    assert.equal(grip(g), n < 0 ? 5 : 6 - n)
    assert.equal(bank(g), n < 0 ? 20 : 20 - n)
  }
})
test('Helium-3 adds the directed amount of power to a powered card', () => {
  for (const id of ['helium_3_deposit', 'reboot_helium_3_deposit']) {
    for (const n of [-1, 0, 1, 2, ...(id.startsWith('reboot') ? [3, 4] : [])]) {
      const g = score(id)
      if (n < 0) choose(g, 'decline')
      else {
        choose(g, 'pad_campaign')
        assert.equal(g.project('corp').focus?.id, 'pad_campaign')
        choose(g, n)
      }
      assert.equal(root(g, 'pad_campaign').counters.power, 1 + Math.max(n, 0))
      assert.equal(g.project('corp').phase, 'action')
    }
  }
})
test('Kingmaking draws up to three then can add Hostile Takeover without its score income', () => {
  for (const n of [0, 1, 2, 3]) {
    const g = choose(score('kingmaking'), n, n ? 'hostile_takeover' : 'decline')
    assert.equal(hq(g), 3 + n - Number(n > 0))
    assert.equal(scored(g), n ? 3 : 2)
    assert.equal(bank(g), 20)
  }
})

test('Mandatory score costs and trash effects remove the chosen installed card', () => {
  const azef = choose(score('azef_protocol'), 'eli_1_0')
  assert.ok(!root(azef, 'eli_1_0'))
  assert.equal(grip(azef), 3)
  for (const [id, target] of [
    ['character_assassination', 'daily_casts'], ['sds_drone_deployment', 'corroder'],
    ['project_ares', 'akamatsu_mem_chip'],
  ]) {
    const g = choose(score(id, { rig: [...rig, 'same_old_thing', 'mimic'] }), target)
    assert.equal(g.runner.discard[0].id, target)
  }
  const declined = choose(score('kimberlite_field'), 'decline')
  assert.equal(installed(declined), 3)
  assert.ok(root(declined, 'next_bronze') && root(declined, 'pad_campaign'))
  assert.equal(declined.project('corp').phase, 'action')
  const k = choose(score('kimberlite_field'), 'next_bronze')
  assert.ok(k.corp.discard.some(p => p.id === 'next_bronze'))
  choose(k, 'corroder')
  assert.equal(k.runner.discard[0].id, 'corroder')
  assert.ok(!root(k, 'next_bronze'))
})

test('Standoff repeats only while both sides keep trashing their own cards', () => {
  const g = choose(score('standoff'), 'daily_casts')
  assert.equal(installed(g), 2)
  choose(g, 'pad_campaign', 'decline')
  assert.equal(hq(g), 4)
  assert.equal(bank(g), 25)
  assert.equal(bank(choose(score('standoff'), 'daily_casts', 'decline')), 20)
})

for (const id of ['architect_deployment_test', 'eminent_domain', 'hybrid_release', 'license_acquisition',
  'reboot_license_acquisition', 'successful_field_test']) {
  test(id + ' can decline or install a card in a fresh remote', () => {
    const targets = id.includes('license') ? ['pad_campaign'] : ['hostile_takeover', 'pad_campaign']
    if (id === 'eminent_domain') {
      const noSearch = choose(score(id), false)
      assert.equal(noSearch.project('corp').phase, 'action')
      assert.deepEqual(noSearch.corp.deck.map(p => p.id), corp.deck)
    }
    for (const target of [...targets, 'decline']) {
      const g = score(id)
      if (id === 'eminent_domain') {
        choose(g, true)
        assert.ok(actions(g).some(a => a.id === 'hostile_takeover' && a.pickPurpose === 'install'))
      }
      choose(g, target)
      if (target !== 'decline') {
        assert.equal(g.project('corp').focus?.id, target)
        choose(g, 'new')
        if (g.decisionState().choice.card) choose(g, 'decline')
        const fresh = g.installed('corp').find(t => t.server !== 'remote2' && t.id === target)!
        assert.equal(fresh.rezzed, target === 'pad_campaign' && !['hybrid_release', 'successful_field_test'].includes(id))
      }
      assert.equal(g.installed('corp').length, target === 'decline' ? 3 : 4)
      assert.equal(g.project('corp').phase, 'action')
      if (target === 'decline') {
        assert.equal(hq(g), 3)
        assert.equal(g.corp.deck.length, 10)
        assert.equal(g.corp.discard.length, 4)
      }
    }
  })
}
test('Expending Eminent Domain can install an agenda or rez an asset from HQ', () => {
  for (const target of ['hostile_takeover', 'pad_campaign']) {
    const g = table('corp', { corp: { ...corp, hand: ['eminent_domain', ...corp.hand!] }, servers: [] })
    choose(g, a => a.kind === 'expend', target)
    if (g.decisionState().choice.choose === 'install-destination') choose(g, 'new')
    assert.equal(root(g, target)?.rezzed, target === 'pad_campaign')
  }
})
test('Installing Stoke the Embers from R&D can reveal it for advancement and income', () => {
  for (const yes of [true, false]) {
    const g = score('architect_deployment_test', { corp: { ...corp, deck: ['stoke_the_embers', 'ice_wall'] } })
    choose(g, 'stoke_the_embers', 'new', yes)
    assert.equal(g.decisionState().choice.choose, yes ? 'advance-installed-card' : 'action')
    if (yes) choose(g, 'stoke_the_embers')
    // Architect reveals the installed agenda even if the Corp declines Stoke.
    const reveals = g.project('runner').events!.filter(e => e.kind === 'reveal' && e.ids?.includes('stoke_the_embers'))
    assert.equal(reveals.length, yes ? 2 : 1)
    assert.equal(root(g, 'stoke_the_embers').counters.advancement || 0, yes ? 1 : 0)
    assert.equal(bank(g), yes ? 22 : 20)
  }
})
test('Remote Enforcement can leave R&D alone, shuffle, or install Archer and separately pay its forfeit', () => {
  const open = () => score('remote_enforcement', { corp: { ...corp, deck: ['archer', ...corp.deck!] } })
  for (const answer of ['decline', 'shuffle']) {
    const g = open()
    choose(g, answer)
    assert.equal(g.project('runner').events!.some(e => e.kind === 'shuffle'), answer === 'shuffle')
    if (answer === 'decline') assert.equal(g.corp.deck[0].id, 'archer')
    assert.ok(!root(g, 'archer'))
  }
  for (const yes of [false, true]) {
    const g = choose(open(), 'archer')
    assert.equal(g.project('corp').focus?.id, 'archer')
    choose(g, 'remote2', yes)
    if (yes) choose(g, 'hostile_takeover')
    assert.equal(root(g, 'archer').rezzed, yes)
    assert.equal(scored(g), yes ? 1 : 2)
    assert.equal(g.project('corp').phase, 'action')
  }
})
for (const id of ['accelerated_beta_test', 'reboot_accelerated_beta_test']) {
  test(id + ' may inspect R&D and rez ice or discard it with the other inspected cards', () => {
    const no = choose(score(id), false)
    assert.equal(no.project('corp').phase, 'action')
    assert.deepEqual(no.corp.deck.map(p => p.id), corp.deck)
    const skipped = choose(score(id), true, 'decline')
    assert.equal(skipped.corp.deck.length, id.startsWith('reboot') ? 8 : 7)
    const g = choose(score(id), true)
    assert.ok(actions(g).some(a => a.id === 'ice_wall' && a.pickPurpose === 'install'))
    choose(g, 'ice_wall')
    assert.equal(g.project('corp').focus?.id, 'ice_wall')
    choose(g, 'new')
    assert.equal(root(g, 'ice_wall').rezzed, true)
    assert.equal(g.corp.deck.length, id.startsWith('reboot') ? 8 : 7)
  })
}
test('Pet Project can install in a new remote then stop', () => {
  const g = choose(score('director_haas_pet_project'), 'ice_wall')
  assert.equal(hq(g), 2)
  choose(g, 'hostile_takeover', 'decline')
  assert.deepEqual(g.corp.hand.map(p => p.id), ['pad_campaign'])
  assert.equal(g.installed('corp').length, 5)
  assert.equal(root(g, 'ice_wall').server, root(g, 'hostile_takeover').server)
})
test('Mandatory Seed Replacement can cancel the second target or swap then stop', () => {
  const g = choose(score('mandatory_seed_replacement'), 'eli_1_0')
  assert.equal(g.project('corp').focus?.id, 'eli_1_0')
  choose(g, 'next_bronze', 'decline')
  assert.equal(g.servers.find(s => s.id === 'hq')!.ice[0].id, 'next_bronze')
  assert.equal(g.project('corp').phase, 'action')
  const cancelled = choose(score('mandatory_seed_replacement'), 'eli_1_0', 'decline')
  assert.equal(cancelled.servers.find(s => s.id === 'hq')!.ice[0].id, 'eli_1_0')
})
test('Research Grant can score its unadvanced copy', () => {
  for (const yes of [false, true]) {
    const g = score('research_grant', { servers: [{ id: 'remote3', root: ['research_grant'] }] })
    assert.equal(scored(choose(g, yes ? 'research_grant' : 'decline')), yes ? 3 : 2)
  }
})
test('Let Them Dream keeps central searches, failed searches and final placement distinct', () => {
  for (const search of [false, true]) {
    const g = score('let_them_dream')
    if (search) choose(g, 'rd')
    choose(g, 'decline')
    assert.equal(g.project('corp').phase, 'action')
    assert.equal(hq(g), 3)
    assert.equal(g.project('runner').events!.some(e => e.kind === 'shuffle'), search)
    if (!search) assert.deepEqual(g.corp.deck.map(p => p.id), corp.deck)
  }
  const bottom = choose(score('let_them_dream'), 'hq', 'bottom')
  assert.equal(bottom.corp.deck.at(-1)!.id, 'hostile_takeover')
  assert.equal(hq(bottom), 2)
  for (const central of ['rd', 'archives']) {
    const g = choose(score('let_them_dream'), central)
    if (central === 'rd') choose(g, 'hostile_takeover')
    choose(g, 'hq')
    assert.equal(g.corp.hand.filter(t => t.id === 'hostile_takeover').length, 2)
  }
})
test('Agenda searches and exchanges keep each selected card in its intended zone', () => {
  const expected = ['hedge_fund']
  for (const id of ['the_future_is_now', 'reboot_the_future_is_now', 'graft']) {
    const g = choose(score(id), ...expected)
    if (g.decisionState().choice.choose === 'select-cards') choose(g, 'decline')
    assert.equal(hq(g), 4)
    assert.ok(g.corp.hand.some(p => p.id === 'hedge_fund'))
  }
  const serum = choose(score('longevity_serum'), 'pad_campaign')
  if (serum.decisionState().choice.choose === 'trash-from-hand') choose(serum, 'decline')
  assert.equal(hq(serum), 2)
  assert.equal(serum.corp.discard.length, 5)
  choose(serum, 'hostile_takeover')
  if (serum.decisionState().choice.choose === 'recycle') choose(serum, 'decline')
  assert.equal(serum.corp.deck.length, 11)
  const exchange = choose(score('reeducation'), 'pad_campaign')
  if (exchange.decisionState().choice.choose === 'select-cards') choose(exchange, 'decline')
  assert.equal(grip(exchange), 4)
  assert.equal(exchange.corp.deck.at(-1)!.id, 'pad_campaign')
})
test('Bacterial Programming splits its inspected cards among HQ, Archives and ordered R&D', () => {
  assert.equal(choose(score('bacterial_programming'), false).corp.deck[0].id, 'ice_wall')
  const g = choose(score('bacterial_programming'), true)
  assert.equal(actions(g).filter(a => a.kind === 'select').length, 7)
  choose(g, 'ice_wall')
  if (g.decisionState().choice.choose === 'select-cards') choose(g, 'decline')
  assert.equal(hq(g), 4)
  choose(g, 'hostile_takeover')
  if (g.decisionState().choice.choose === 'trash-from-rd') choose(g, 'decline')
  assert.ok(!actions(g).some(a => a.id === 'hostile_takeover'))
  choose(g, 'hedge_fund', 'pad_campaign', 'hedge_fund', 'hedge_fund')
  assert.equal(g.corp.discard.length, 5)
  assert.deepEqual(g.corp.deck.slice(0, 2).map(t => t.id), ['hedge_fund', 'pad_campaign'])
})

test('Reboot score effects retain names, partitions, and specific cards in Archives', () => {
  const tax = choose(score('reboot_oddly_specific_horoscope'), 'sure_gamble')
  assert.equal(tax.playCost(tax.runner.hand[0]), 8)
  for (const type of ['hardware', 'virtual']) {
    const g = choose(score('reboot_power_grid_reroute', { rig: [...rig, 'dreamnet'] }), type)
    assert.equal(g.runner.discard[0].id, type === 'hardware' ? 'akamatsu_mem_chip' : 'dreamnet')
  }
  const pulse = score('reboot_psychomagnetic_pulse', { rig: [...rig, 'mimic'] })
  move(pulse, actions(pulse)[0]) // Separate the program trash from the other three effects.
  move(pulse, actions(pulse)[0])
  choose(pulse, 'mimic')
  assert.equal(pulse.runner.discard[0].id, 'mimic')
  assert.equal(grip(pulse), 5)
  const draw = score('reboot_uncanny_compulsion')
  while (draw.decisionState().choice.choose === 'select-cards') move(draw, actions(draw)[0])
  choose(draw, 'ice_wall', 'pad_campaign', 'hostile_takeover')
  assert.equal(draw.corp.deck[0].id, 'hostile_takeover')
  assert.equal(draw.corp.deck.at(-1)!.id, 'hedge_fund')
  assert.equal(draw.corp.discard.length, 0)
})

test('Automatic score effects change the correct credit pool, hand, tags or click allotment', () => {
  const clicks: Effect = g => g.corp.clicks
  for (const [id, effect, amount] of [
    ['artificial_cryptocrash', runnerCredits, 5], ['reboot_smear_campaign', runnerCredits, 7],
    ['improved_protein_source', runnerCredits, 16], ['bellona', bank, 25],
    ['offworld_office', bank, 27], ['greenmail', bank, 22], ['hostile_takeover', bank, 27],
    ['hyperloop_extension', bank, 23], ['corporate_war', bank, 27], ['reboot_corporate_war', bank, 27],
    ['fujii_asset_retrieval', grip, 3], ['orbital_superiority', grip, 1],
    ['sting', grip, 4], ['show_of_force', grip, 3], ['vulcan_coverup', grip, 3], ['reboot_vulcan_coverup', grip, 2],
    ['tomorrows_headline', tags, 3], ['fly_on_the_wall', tags, 3], ['reboot_fly_on_the_wall', tags, 4],
    ['melies_city_luxury_line', clicks, 4], ['luminal_transubstantiation', clicks, 6], ['midnight_3_arcology', hq, 6],
  ] as const) assert.equal(effect(score(id)), amount, id)
  const innocent = score('orbital_superiority', { runner: { ...runner, tags: 0 } })
  assert.equal(tags(innocent), 1)
  assert.equal(grip(innocent), 5)
  assert.equal(grip(score('philotic_entanglement', { runner: { ...runner, scored: ['hostile_takeover'] } })), 4)
  for (const id of ['corporate_war', 'reboot_corporate_war'])
    assert.equal(bank(score(id, { corp: { ...corp, credits: 4 } })), 0)
  const removed = score('chronos_project', { runner: { ...runner, discard: ['sure_gamble'] } })
  assert.equal(removed.runner.discard.length, 0)
  assert.equal(removed.runner.other[0].marks.removed, 1)
})
test('Ice-based income counts each rezzed card of the matching subtype', () => {
  for (const [id, amount] of [
    ['cfc_excavation_contract', 2], ['reboot_chronal_retrofitting', 1],
    ['encrypted_portals', 1], ['reboot_encrypted_portals', 2],
    ['superior_cyberwalls', 1], ['reboot_superior_cyberwalls', 1],
  ] as const) {
    const g = score(id, { servers: [{ id: 'rd', ice: ['eli_1_0'] }] })
    assert.equal(bank(g), 20 + amount, id)
  }
})
test('On-score counters use the correct thresholds and Reboot values', () => {
  for (const [id, count] of Object.entries({
    project_wotan: 3, reboot_project_wotan: 6, house_of_knives: 3, nisei_mk_ii: 1, transport_monopoly: 2,
    proprionegation: 1, project_kusanagi: 1, project_yagi_uda: 1, armored_servers: 1, lightning_laboratory: 1,
    market_research: 1, reboot_market_research: 1, reboot_firmware_updates: 5, reboot_braintrust: 1,
  })) assert.equal(score(id).corp.scored[1].counters.agenda, count, id)
  for (const id of ['labyrinthine_servers', 'reboot_labyrinthine_servers'])
    assert.equal(score(id).corp.scored[1].counters.power, id.startsWith('reboot') ? 5 : 2)
  const duplicate = score('megaprix_qualifier', { runner: { ...runner, scored: ['megaprix_qualifier'] } })
  assert.equal(duplicate.corp.scored[1].counters.agenda, 1)
  for (const id of ['braintrust', 'project_beale']) {
    const g = table('corp', { servers: [{ id: 'remote1', root: [{ id, counters: { advancement: 5 } }] }] })
    choose(g, a => a.kind === 'score')
    assert.equal(g.corp.scored[1].counters.agenda, 1, id)
  }
  const stoke = choose(score('stoke_the_embers'), 'eli_1_0')
  assert.equal(bank(stoke), 23)
  assert.equal(root(stoke, 'eli_1_0').counters.advancement, 1)
  const ares = choose(score('reboot_project_ares'), 'daily_casts', 'corroder')
  assert.equal(installed(ares), 0)
  assert.equal(publicity(ares), 3)
})

test('Patent Acquisition installs its other face, then spends a click to return to the score area', () => {
  const g = score('reboot_patent_acquisition')
  assert.equal(reopen(g).project('corp').reaction?.parent, 'reboot_patent_acquisition')
  choose(g, 'rd')
  const ice = root(g, 'reboot_injunction')
  assert.equal(ice.rezzed, true)
  choose(g, a => a.card === ice.uid)
  assert.equal(g.corp.scored[1].id, 'reboot_patent_acquisition')
})

test('Scored agendas augment damage from other agendas', () => {
  for (const prefix of ['', 'reboot_']) {
    const sentry = score('next_wave_2', { corp: { ...corp, scored: [prefix + 'sentinel_defense_program'] } })
    assert.equal(grip(choose(sentry, true)), prefix ? 2 : 3)
    const meat = score('show_of_force', { corp: { ...corp, scored: [prefix + 'the_cleaners'] } })
    assert.equal(grip(meat), prefix ? 1 : 2)
  }
})
