import assert from 'node:assert/strict'
import test from 'node:test'
import type { Flow } from '../../engine/api.ts'
import { add, agenda, exercise, fixture, identity, install, live, pass, pick, run, start, step, use } from '../rulings/corpRulingsHelpers.ts'

function refuse(flow: Flow<unknown>) {
  let declined = false
  exercise(flow, d => {
    const i = d.options.findIndex(o => o.answer === false || o.mode === 'decline' || o.label === 'Decline')
    if (i === -1) return pass(d)
    declined = true
    return i
  })
  assert.ok(declined, 'Expected a real choice to decline')
}

test('No bonus, a credit and a fourth distinct action are independent MirrorMorph choices', () => {
  for (const mode of ['decline', 'gain', 'action']) {
    const g = fixture()
    identity(g, 'mirrormorph_endless_iteration')
    const op = add(g, 'hedge_fund')
    start(g)
    step(g, 'credit')
    step(g, 'draw')
    step(g, 'play', op)
    const answer = g.project('corp').actions.find(a => a.mode === mode)
    assert.ok(answer, 'Three distinct actions must allow choosing ' + mode)
    g.apply('corp', answer.key)
    assert.equal(g.corp.credits, mode === 'gain' ? 11 : 10)
    assert.equal(g.corp.clicks, mode === 'action' ? 1 : 0)
    assert.equal(!!g.distinctAction, mode === 'action')
  }
})

test('Ending the action phase with IPO does not force a MirrorMorph gain', () => {
  const g = fixture()
  identity(g, 'mirrormorph_endless_iteration')
  const op = add(g, 'ipo')
  g.corp.credits = 12
  start(g)
  step(g, 'credit')
  step(g, 'draw')
  step(g, 'play', op)
  const menu = g.project('corp').actions
  assert.ok(!menu.some(a => a.mode === 'action'))
  const decline = menu.find(a => a.mode === 'decline')
  assert.ok(decline, 'The Corp can turn down the terminal income')
  g.apply('corp', decline.key)
  assert.equal(g.corp.credits, 26 - op.card.cost!)
  assert.equal(g.corp.clicks, 0)
})

test('Synapse cannot convert tagged status to income without a removable tag. Declining its free install keeps the income', () => {
  const g = fixture()
  const id = identity(g, 'synapse_global_faster_than_thought')
  install(g, 'paparazzi')
  const ice = add(g, 'ice_wall')
  start(g)
  const before = g.corp.credits
  assert.ok(!g.project('corp').actions.some(a => a.kind === 'ability' && a.card === id.uid))
  g.runner.tags = 1
  step(g, 'credit')
  step(g, 'ability', id)
  g.apply('corp', g.project('corp').actions.find(a => a.mode === 'decline')!.key)
  assert.equal(g.runner.tags, 0)
  assert.equal(ice.zone, 'hand')
  assert.equal(g.corp.credits, before + 3)
  assert.equal(g.corp.clicks, 1)
})

test('Azmari retains the last named card type when the Corp declines to change it', () => {
  for (const [type, card] of [['hardware', 'akamatsu_mem_chip'], ['resource', 'daily_casts']]) {
    const g = fixture()
    identity(g, 'azmari_edtech_shaping_the_future')
    exercise(g.emit('turnEnd'), d => pick(d, new RegExp(type, 'i')))
    g.serial += 2
    refuse(g.emit('turnEnd'))
    g.active = 'runner'
    const credits = g.corp.credits
    install(g, 'cleaver')
    install(g, card)
    install(g, card)
    assert.equal(g.corp.credits, credits + 2)
  }
})

test('Sportsmetal can take credits on both a theft and a score instead of drawing', () => {
  const g = fixture()
  identity(g, 'sportsmetal_go_big_or_go_home')
  const q = agenda(g, 'project_atlas')
  const before = g.corp.credits
  const length = g.corp.hand.length
  exercise(g.score(q), d => pick(d, /Gain 2/i))
  exercise(g.access(add(g, 'project_atlas', 'deck')), d => pick(d, /Gain 2/i))
  assert.equal(g.corp.credits, before + 4)
  assert.equal(g.corp.hand.length, length)
})

test('After stealing from Argus the Runner can take meat damage and stay untagged', () => {
  const g = fixture()
  identity(g, 'argus_security_protection_guaranteed')
  const grip = g.runner.hand.length
  const t = add(g, 'project_atlas', 'deck')
  exercise(g.access(t), d => pick(d, /damage/i))
  assert.ok(g.runner.scored.includes(t))
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.hand.length, grip - 2)
})

test('Editorial Division may reveal a liability, decline the search or shuffle without finding a card', () => {
  for (const mode of ['take', 'decline', 'shuffle']) {
    const g = fixture()
    identity(g, 'editorial_division_ad_nihilum')
    const liability = add(g, 'piranhas', 'deck')
    const ordinary = add(g, 'ice_wall', 'deck')
    const before = ordinary.uid
    exercise(g.badPublicity(1), d => {
      assert.ok(!d.options.some(o => o.card === ordinary.uid))
      return mode === 'decline' || (mode === 'shuffle' && d.options.some(o => o.card === liability.uid)) ? pass(d) : pick(d, 'Yes', liability)
    })
    exercise(g.badPublicity(1), () => assert.fail('No second search'))
    assert.equal(liability.zone, mode === 'take' ? 'hand' : 'deck')
    assert.equal(g.project('runner').log.some(t => t.includes(liability.card.title)), mode === 'take')
    assert.equal(ordinary.uid === before, mode === 'decline')
  }
})

test('Ob may pass on the first trash, then search and pay additional rez costs on the second', () => {
  const g = fixture()
  identity(g, 'ob_superheavy_logistics_extract_export_excel')
  const first = live(g, 'ansel_1_0', 'hq')
  const second = live(g, 'ansel_1_0', 'rd')
  const next = add(g, 'piranhas', 'deck')
  g.corp.credits = 0
  refuse(g.trash(first))
  assert.equal(next.zone, 'deck')
  exercise(g.trash(second), d => pick(d, 'Yes', next, 'HQ'))
  assert.equal(next.zone, 'installed')
  assert.ok(next.rezzed)
  assert.equal(g.corp.badPub, 1)
  assert.equal(g.corp.credits, 0)
})

for (const name of ['a_teia_ip_recovery', 'asa_group_security_through_vigilance']) {
  test(name + ' does not offer a second bonus after skipping the first eligible install', () => {
    const g = fixture()
    identity(g, name)
    const spare = add(g, 'ice_wall')
    refuse(g.install(add(g, 'pad_campaign'), 'new'))
    const other = add(g, 'hostile_takeover')
    exercise(g.install(other, 'new'), d => pick(d, spare))
    assert.equal(spare.zone, 'hand')
    assert.equal(g.installed('corp').length, 2)
  })
}

for (const name of ['titan_transnational_investing_in_your_future', 'haas_bioroid_precision_design',
  'new_angeles_sol_your_news', 'poetri_luxury_brands_all_the_rage', 'tao_salonga_telepresence_magician']) {
  test(name + ' may skip the bonus from scoring an agenda', () => {
    const g = fixture()
    identity(g, name)
    const one = live(g, 'ice_wall', 'hq')
    const two = live(g, 'ice_wall', 'rd')
    const lag = add(g, 'lag_time', 'discard')
    const pad = add(g, 'pad_campaign', 'deck')
    const scorer = agenda(g, 'project_atlas')
    refuse(g.score(scorer))
    assert.ok(g.corp.scored.includes(scorer))
    assert.ok(!scorer.counters.agenda)
    assert.equal(lag.zone, 'discard')
    assert.equal(pad.zone, 'deck')
    assert.equal(one.server, 'hq')
    assert.equal(two.server, 'rd')
    if (['new_angeles_sol_your_news', 'poetri_luxury_brands_all_the_rage', 'tao_salonga_telepresence_magician'].includes(name)) {
      const hq = add(g, 'pad_campaign')
      const stolen = add(g, 'hostile_takeover', 'deck')
      refuse(g.access(stolen))
      assert.ok(g.runner.scored.includes(stolen))
      assert.equal(hq.zone, 'hand')
      assert.equal(lag.zone, 'discard')
      assert.equal(one.server, 'hq')
      assert.equal(two.server, 'rd')
    }
  })
}

for (const name of ['blue_sun_powering_the_future', 'tennin_institute_the_secrets_within',
  'au_co_the_gold_standard_in_clones', 'apex_invasive_predator']) {
  test(name + ' may leave cards, credits and counters alone at turn start', () => {
    const g = fixture()
    const id = identity(g, name)
    const ice = live(g, 'ice_wall', 'hq')
    const before = g.corp.credits
    const top = g.corp.deck.slice(0, 3)
    const grip = [...g.runner.hand]
    if (name.startsWith('au_co')) id.counters.power = 2
    g.active = id.owner
    refuse(g.emit('turnStart'))
    assert.deepEqual(g.runner.hand, grip)
    assert.ok(ice.rezzed && ice.zone === 'installed')
    assert.ok(!ice.counters.advancement)
    assert.equal(g.corp.credits, before)
    assert.deepEqual(g.corp.deck.slice(0, 3), top)
    if (name.startsWith('au_co')) assert.equal(id.counters.power, 2)
  })
}

test('Installing a Bangun agenda facedown avoids meat damage on access', () => {
  const g = fixture()
  identity(g, 'bangun_when_disaster_strikes')
  const target = add(g, 'project_atlas')
  refuse(g.install(target, 'new'))
  assert.ok(!target.faceup)
  const grip = g.runner.hand.length
  exercise(g.access(target))
  assert.equal(g.runner.hand.length, grip)
  assert.ok(g.runner.scored.includes(target))
})

test('The Corp can allow 419 to expose an install for free', () => {
  const g = fixture()
  identity(g, '419_amoral_scammer')
  const target = add(g, 'ice_wall')
  const credits = g.corp.credits
  exercise(g.install(target, 'hq'), d => d.side === 'runner' ? pick(d, 'Yes') : pass(d))
  assert.equal(g.corp.credits, credits)
  assert.ok(g.project('runner').log.some(line => line.includes(target.card.title)))
  assert.equal(target.zone, 'installed')
  assert.ok(!target.rezzed)
})

test('Controlling the Message can skip the trace but cannot trace a later trash that turn', () => {
  const g = fixture()
  identity(g, 'nbn_controlling_the_message')
  const first = install(g, 'pad_campaign', 'new')
  const second = install(g, 'pad_campaign', 'new')
  refuse(g.trashMany([first], 'runner'))
  exercise(g.trashMany([second], 'runner'), () => assert.fail('First trash already passed'))
  assert.equal(first.zone, 'discard')
  assert.equal(second.zone, 'discard')
  assert.equal(g.runner.tags, 0)
})

for (const name of ['nuvem_sa_law_of_the_land', 'the_zwicky_group_invisible_hands']) {
  test(name + ' can leave the top of R&D alone after operation income', () => {
    const g = fixture()
    identity(g, name)
    const before = g.corp.hand.length
    const top = g.corp.deck[0]
    refuse(g.play(add(g, 'hedge_fund')))
    assert.equal(g.corp.deck[0], top)
    assert.equal(g.corp.hand.length, before)
    assert.equal(g.corp.credits, 9)
  })
}

test('Epiphany can leave the looked-at card in R&D while paying the counter and click', () => {
  const g = fixture()
  const id = identity(g, 'epiphany_analytica_nations_undivided')
  const top = add(g, 'pad_campaign', 'deck')
  g.corp.clicks = 3
  id.counters.power = 1
  use(g, id, pass)
  assert.equal(g.corp.clicks, 2)
  assert.ok(!id.counters.power)
  assert.equal(top.zone, 'deck')
})

test('The Foundry can avoid shuffling and revealing another copy of the first ice rezzed', () => {
  const g = fixture()
  identity(g, 'the_foundry_refining_the_process')
  const wall = install(g, 'ice_wall', 'hq')
  const copy = add(g, 'ice_wall', 'deck')
  const uid = copy.uid
  refuse(g.rez(wall))
  assert.ok(wall.rezzed)
  assert.equal(g.corp.deck[0], copy)
  assert.equal(copy.uid, uid)
})

test('Architects of Tomorrow cannot save a declined first-pass discount for the next bioroid', () => {
  const g = fixture()
  identity(g, 'haas_bioroid_architects_of_tomorrow')
  const wall = live(g, 'eli_1_0', 'hq')
  const eligible = install(g, 'eli_1_0', 'rd')
  refuse(g.emit('passIce', wall))
  exercise(g.emit('passIce', wall), d => pick(d, eligible))
  assert.ok(!eligible.rezzed)
})

for (const name of ['sso_industries_fueling_innovation', 'pt_untaian_lifes_building_blocks']) {
  test(name + ' can leave eligible ice unadvanced at turn end', () => {
    const g = fixture()
    identity(g, name)
    install(g, 'oaktown_renovation', 'new')
    const ice = install(g, 'ice_wall', 'hq')
    while (g.corp.hand.length > 3) g.move(g.corp.hand[0], 'discard')
    const credits = g.corp.credits
    refuse(g.emit('turnEnd'))
    assert.equal(g.corp.credits, credits)
    assert.ok(!ice.counters.advancement)
  })
}

test('NEXT can protect a new remote and stop after its first setup install', () => {
  const g = fixture()
  identity(g, 'next_design_guarding_the_net')
  for (const t of [...g.corp.hand]) g.move(t, 'deck')
  const extra = add(g, 'ice_wall')
  const first = add(g, 'ice_wall')
  exercise(g.emit('setup'), d => first.zone === 'hand' ? pick(d, first, /New remote/) : pass(d))
  assert.equal(g.corp.hand.length, 5)
  assert.equal(extra.zone, 'hand')
  assert.ok(first.server?.startsWith('remote'))
})

test('After declining first net damage selection, Chronos cannot select later damage that turn', () => {
  const g = fixture()
  const id = identity(g, 'chronos_protocol_selective_mind_mapping')
  const grip = g.runner.hand.length
  refuse(g.damage(1, 'net', id))
  exercise(g.damage(1, 'net', id), () => assert.fail('A second choice'))
  assert.equal(g.runner.hand.length, grip - 2)
})

test('Passing Skorpios removal for a full batch preserves the option for a later trash', () => {
  const g = fixture()
  identity(g, 'skorpios_defense_systems_persuasive_power')
  const [a, b, c] = g.runner.hand
  refuse(g.trashMany([a, b], 'runner'))
  exercise(g.trash(c), d => pick(d, c))
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'discard')
  assert.ok(c.marks.removed)
})

test('Seidr can leave Archives untouched after a click is lost on a run', () => {
  const g = fixture()
  identity(g, 'seidr_laboratories_destiny_defined')
  const recover = add(g, 'ice_wall', 'discard')
  const top = g.corp.deck[0]
  run(g)
  g.runner.clicks = 2
  g.changeClicks('runner', -1)
  refuse(g.payments.settle(g))
  assert.equal(g.runner.clicks, 1)
  assert.equal(g.corp.deck[0], top)
  assert.equal(recover.zone, 'discard')
})

test('Null can decline an encounter, then trash a grip card on a later encounter', () => {
  const g = fixture()
  identity(g, 'null_whistleblower')
  const ice = live(g, 'wall_of_thorns', 'rd')
  const cost = add(g, 'sure_gamble')
  g.active = 'runner'
  run(g).ice = ice
  const before = g.strength(ice)
  refuse(g.emit('encounter', ice))
  assert.equal(g.strength(ice), before)
  assert.equal(cost.zone, 'hand')
  exercise(g.emit('encounter', ice), d => pick(d, cost))
  assert.equal(g.strength(ice), before - 2)
  assert.equal(cost.zone, 'discard')
})

test('Nero can stay through a sentry encounter and jack out from a later one', () => {
  const g = fixture()
  identity(g, 'nero_severn_information_broker')
  live(g, 'shadow', 'rd')
  add(g, 'hedge_fund', 'deck')
  g.active = 'runner'
  refuse(g.makeRun('rd'))
  assert.equal(g.flags['success:rd'], 1)
  exercise(g.makeRun('rd'), d => d.prompt?.toLowerCase().includes('jack out') ? pick(d, 'Yes') : pass(d))
  assert.equal(g.flags['success:rd'], 1)
})

test('Akiko needs matching bids to add an access, even when the Runner spends more', () => {
  for (const corp of [1, 2]) {
    const g = fixture()
    identity(g, 'akiko_nisei_head_case')
    const second = add(g, 'project_atlas', 'deck')
    add(g, 'ice_wall', 'deck')
    g.active = 'runner'
    exercise(g.makeRun('rd'), d => d.psiBid ? d.side === 'runner' ? 2 : corp : pass(d))
    assert.equal(g.runner.credits, 3)
    assert.equal(g.corp.credits, 5 - corp)
    assert.equal(g.runner.scored.includes(second), corp === 2)
  }
})

test('Omar can redirect the successful Archives run to HQ without breaching Archives', () => {
  const g = fixture()
  const id = identity(g, 'omar_keung_conspiracy_theorist')
  g.active = 'runner'
  g.runner.clicks = 4
  for (const t of [...g.corp.hand]) g.move(t, 'deck')
  const agenda = add(g, 'hostile_takeover')
  const archive = add(g, 'project_atlas', 'discard')
  use(g, id, d => pick(d, 'HQ'))
  assert.equal(g.flags['success:hq'], 1)
  assert.ok(!g.flags['success:archives'])
  assert.equal(archive.zone, 'discard')
  assert.ok(g.runner.scored.includes(agenda))
})

for (const name of ['mercury_chrome_libertador', 'zahya_sadeghi_versatile_smuggler']) {
  test(name + ' may defer a once-per-turn run reward to the second run', () => {
    const g = fixture()
    identity(g, name)
    const second = add(g, 'project_atlas', 'deck')
    add(g, 'hedge_fund', 'deck')
    g.active = 'runner'
    refuse(g.makeRun('rd'))
    assert.equal(second.zone, 'deck')
    assert.equal(g.runner.credits, 5)
    assert.equal(g.flags.accessed, 1)
    exercise(g.makeRun('rd'), d => d.options.some(o => o.answer === true) ? pick(d, 'Yes') : pass(d))
    assert.equal(g.runner.scored.includes(second), name.startsWith('mercury'))
    assert.equal(g.runner.credits, name.startsWith('zahya') ? 6 : 5)
  })
}

test('Mti can save the free install for the next run', () => {
  const g = fixture()
  identity(g, 'mti_mwekundu_life_improved')
  const wall = add(g, 'ice_wall')
  g.active = 'runner'
  refuse(g.makeRun('archives'))
  assert.equal(wall.zone, 'hand')
  exercise(g.makeRun('archives'), d => d.options.some(o => o.card === wall.uid) ? pick(d, wall) : pass(d))
  assert.equal(wall.server, 'archives')
  assert.equal(wall.zone, 'installed')
})

test('Khan and Hayley both let the Runner skip a legal install without paying for the extra program', () => {
  for (const name of ['hayley_kaplan_universal_scholar', 'khan_savvy_skiptracer']) {
    const g = fixture()
    identity(g, name)
    const extra = add(g, 'mimic')
    install(g, 'ice_wall', 'archives')
    g.active = 'runner'
    if (name.startsWith('hayley')) refuse(g.install(add(g, 'datasucker'), undefined, Infinity))
    else refuse(g.makeRun('archives'))
    assert.equal(extra.zone, 'hand')
    assert.equal(g.runner.credits, 5)
  }
})

for (const name of ['laramy_fisk_savvy_investor', 'pravdivost_consulting_political_solutions',
  'steve_cambridge_master_grifter', 'silhouette_stealth_operative']) {
  test(name + ' can pass on its first HQ success', () => {
    const g = fixture()
    identity(g, name)
    const ice = install(g, 'ice_wall', 'rd')
    const a = add(g, 'sure_gamble', 'discard')
    const b = add(g, 'cleaver', 'discard')
    for (const t of [...g.corp.hand]) g.move(t, 'deck')
    add(g, 'hedge_fund')
    g.active = 'runner'
    refuse(g.makeRun('hq'))
    assert.equal(g.flags['success:hq'], 1)
    assert.equal(g.corp.hand.length, 1)
    assert.equal(a.zone, 'discard')
    assert.equal(b.zone, 'discard')
    assert.ok(!ice.counters.advancement)
    assert.ok(!g.project('runner').log.some(t => t.includes(ice.card.title)))
  })
}

test('Esa can opt out after core damage. If she opts in the Corp can trash both cards from R&D', () => {
  for (const sabotage of [false, true]) {
    const g = fixture()
    identity(g, 'esa_afontov_eco_insurrectionist')
    const first = g.corp.deck.slice(0, 2)
    const grip = g.runner.hand.length
    const hq = g.corp.hand.length
    exercise(g.damage(1, 'core', g.corp.identity), d => sabotage && d.side === 'runner' ? pick(d, 'Yes') : pass(d))
    assert.equal(g.runner.core, 1)
    assert.equal(g.runner.hand.length, grip - Number(!sabotage))
    assert.equal(g.corp.hand.length, hq)
    assert.ok(first.every(t => t.zone === (sabotage ? 'discard' : 'deck')))
  }
})

test('With full memory, Dewi may wait until the next successful run to flip', () => {
  const g = fixture()
  const id = identity(g, 'dewi_subrotoputri_pedagogical_dhalang')
  for (const name of ['unity', 'cleaver', 'leech', 'fermenter']) install(g, name)
  g.active = 'runner'
  const credits = g.runner.credits
  refuse(g.makeRun('archives'))
  assert.ok(!id.marks.face)
  assert.equal(g.runner.credits, credits)
  exercise(g.makeRun('archives'), d => pick(d, 'Yes'))
  assert.equal(id.marks.face, 1)
  assert.equal(g.runner.credits, credits + 1)
})

test('Lat can end with matched hands and Magdalene can leave a just-discarded program in the heap', () => {
  const g = fixture()
  g.active = 'runner'
  identity(g, 'lat_ethical_freelancer')
  assert.equal(g.runner.hand.length, g.corp.hand.length)
  refuse(g.emit('turnEnd'))
  assert.equal(g.runner.hand.length, g.corp.hand.length)
  identity(g, 'magdalene_keino_chemutai_cryptarchitect')
  const program = add(g, 'cleaver', 'discard')
  program.marks.discarded = g.serial
  refuse(g.emit('discard'))
  assert.equal(program.zone, 'discard')
  assert.equal(g.runner.credits, 5)
})

test('Kabonesa can fail to find a program, still paying the click and shuffling the stack', () => {
  const g = fixture()
  const id = identity(g, 'kabonesa_wu_netspace_thrillseeker')
  const prog = add(g, 'cleaver', 'deck')
  const uid = prog.uid
  g.active = 'runner'
  g.runner.clicks = 4
  use(g, id, pass)
  assert.equal(g.rig.length, 0)
  assert.equal(g.runner.credits, 5)
  assert.equal(prog.zone, 'deck')
  assert.notEqual(prog.uid, uid)
  assert.equal(g.runner.clicks, 3)
})

test('Adam can start without Neutralize All Threats or without Safety First', () => {
  for (const missing of ['neutralize_all_threats', 'safety_first']) {
    const g = fixture()
    identity(g, 'adam_compulsive_hacker')
    exercise(g.emit('setup'), d => pick(d, new RegExp(missing.replaceAll('_', ' '), 'i')))
    assert.equal(g.rig.length, 3)
    assert.ok(g.rig.every(t => t.id !== missing))
    assert.equal(g.handSize('runner'), missing === 'safety_first' ? 5 : 3)
  }
})

test('The Runner can let the extra Thunderbolt subroutine end the run without losing an installed card', () => {
  const g = fixture()
  identity(g, 'thunderbolt_armaments_peace_through_power')
  const ice = install(g, 'neural_katana', 'rd')
  const t = install(g, 'cleaver')
  g.active = 'runner'
  exercise(g.makeRun('rd'), d => d.side === 'corp' && d.options.some(o => o.card === ice.uid) ? pick(d, ice) : pass(d))
  assert.ok(ice.rezzed)
  assert.ok(!g.flags['success:rd'])
  assert.equal(t.zone, 'installed')
  assert.equal(g.runner.hand.length, 2)
})

test('Padma, Baz and Sebastião may decline a charge or a discounted install while the triggering event resolves', () => {
  for (const name of ['captain_padma_isbister_intrepid_explorer', 'barry_baz_wong_tri_maf_veteran',
    'sebastiao_souza_pessoa_activist_organizer']) {
    const g = fixture()
    identity(g, name)
    const t = install(g, 'anoetic_void', 'hq')
    const power = install(g, 'unity')
    power.counters.power = 1
    const spare = add(g, 'kati_jones')
    const wall = install(g, 'ice_wall', 'hq')
    add(g, 'hedge_fund', 'deck')
    g.active = 'runner'
    if (name.startsWith('captain')) refuse(g.makeRun('rd'))
    else if (name.startsWith('barry')) refuse(g.rez(wall))
    else refuse(g.tag(1, false, t))
    assert.equal(power.counters.power, 1)
    assert.equal(spare.zone, 'hand')
    assert.equal(g.runner.credits, 5)
    assert.equal(g.runner.tags, Number(name.startsWith('sebastiao')))
  }
})

test('Azmari can replace a previous name with a type that cannot earn income from the rig', () => {
  for (const type of ['Asset', 'Ice', 'Upgrade', 'Operation', 'Agenda', 'Identity']) {
    const g = fixture()
    identity(g, 'azmari_edtech_shaping_the_future')
    exercise(g.emit('turnEnd'), d => pick(d, 'Hardware'))
    g.serial += 2
    exercise(g.emit('turnEnd'), d => d.options.findIndex(o => o.label === type))
    g.active = 'runner'
    const credits = g.corp.credits
    install(g, 'akamatsu_mem_chip')
    assert.equal(g.corp.credits, credits)
  }
})

test('Naming a Runner card type or identity with Falsified Credentials still exposes the card but earns nothing', () => {
  for (const type of ['Event', 'Program', 'Hardware', 'Resource', 'Identity']) {
    const g = fixture()
    g.active = 'runner'
    const card = install(g, 'pad_campaign', 'new')
    const op = add(g, 'falsified_credentials')
    exercise(g.play(op), d => d.options.some(o => o.card === card.uid) ? pick(d, card) : d.options.findIndex(o => o.label === type))
    assert.equal(g.runner.credits, 5 - op.card.cost!)
    assert.equal(g.flags['exposedBy:' + card.uid], g.serial)
    assert.ok(!card.rezzed)
  }
})

test('When Earth Station or A Teia wakes up, the Corp can save Server 2 and all its ice', () => {
  for (const name of ['earth_station_sea_headquarters', 'a_teia_ip_recovery']) {
    const g = fixture()
    identity(g, name)
    g.flags.blank = 1
    const lost = live(g, 'pad_campaign')
    const saved = live(g, 'pad_campaign')
    const wall = live(g, 'ice_wall', saved.server)
    const third = name.startsWith('a_teia') ? live(g, 'pad_campaign') : undefined
    g.flags.blank = 0
    exercise(g.emit('unblanked'), d => pick(d, 'Server 2', 'Server 3'))
    assert.equal(lost.zone, 'discard')
    assert.ok(lost.marks.byGame)
    assert.equal(saved.zone, 'installed')
    assert.equal(wall.zone, 'installed')
    if (third) assert.equal(third.zone, 'installed')
  }
})

test('AgInfusion can send the Runner from R&D to Archives, where they steal a different agenda', () => {
  const g = fixture(), id = identity(g, 'aginfusion_new_miracles_for_a_new_world')
  const wall = install(g, 'ice_wall', 'rd')
  const top = add(g, 'project_atlas', 'deck')
  const stolen = add(g, 'hostile_takeover', 'discard')
  g.active = 'runner'
  exercise(g.makeRun('rd'), d => {
    if (d.side === 'corp' && d.options.some(o => o.id === id.id)) return pick(d, id)
    if (d.focus === id) return pick(d, 'Archives')
    return pass(d)
  })
  assert.equal(wall.zone, 'discard')
  assert.ok(g.runner.scored.includes(stolen))
  assert.equal(top.zone, 'deck')
})

test('Ob spends the once-per-turn ability on a search even if no card is installed', () => {
  const g = fixture()
  identity(g, 'ob_superheavy_logistics_extract_export_excel')
  const a = live(g, 'ansel_1_0', 'hq'), b = live(g, 'ansel_1_0', 'rd')
  const target = add(g, 'piranhas', 'deck'), uid = target.uid
  exercise(g.trash(a), d => d.options.some(o => o.answer === true) ? pick(d, 'Yes') : pass(d))
  assert.notEqual(target.uid, uid)
  exercise(g.trash(b), d => pick(d, 'Yes', target, 'HQ'))
  assert.equal(g.installed('corp').length, 0)
  assert.equal(target.zone, 'deck')
  assert.equal(g.corp.badPub, 0)
})

test('Steve can abandon a recovery before selecting a second card without losing the first', () => {
  const g = fixture()
  const id = identity(g, 'steve_cambridge_master_grifter')
  const first = add(g, 'sure_gamble', 'discard'), second = add(g, 'cleaver', 'discard')
  g.active = 'runner'
  exercise(g.makeRun('hq'), d => {
    if (d.focus === id && d.options.some(o => o.card === first.uid)) return pick(d, first)
    return pass(d)
  })
  assert.ok(g.flags['success:hq'])
  assert.ok(g.runner.discard.includes(first))
  assert.ok(g.runner.discard.includes(second))
})

test('Both seats see Azmari’s last name and Targeted Marketing’s current name without any hidden copies', () => {
  const g = fixture(true)
  const p = identity(g, 'azmari_edtech_shaping_the_future')
  const q = add(g, 'targeted_marketing')
  add(g, 'sure_gamble')
  exercise(g.play(q), d => pick(d, 'Sure Gamble'))
  exercise(g.emit('turnEnd'), d => pick(d, 'Event'))
  const frame = g.frame()
  for (const seat of [frame.corp, frame.runner, frame.omni!]) {
    const current = seat.choices?.find(c => c.source === q.uid)
    assert.equal(current?.value, 'Sure Gamble')
    assert.equal(current?.card, undefined)
    assert.equal(seat.choices?.find(c => c.source === p.uid)?.value, 'Event')
  }
  g.serial += 2
  exercise(g.emit('turnEnd'), pass)
  exercise(g.play(add(g, 'paywall_implementation')))
  const choices = g.project('runner').choices
  assert.ok(!choices?.some(c => c.source === q.uid))
  assert.equal(choices?.find(c => c.source === p.uid)?.value, 'Event')
  g.serial += 2
  exercise(g.emit('turnEnd'), d => pick(d, 'Hardware'))
  assert.equal(g.project('runner').choices?.find(c => c.source === p.uid)?.value, 'Hardware')
})

test('Freedom chooses which installed card pays for trashing the accessed ice', () => {
  for (const fromProgram of [true, false]) {
    const g = fixture()
    identity(g, 'freedom_khumalo_crypto_anarchist')
    const program = install(g, 'datasucker')
    const wall = live(g, 'ice_wall', 'rd')
    program.counters.virus = wall.counters.virus = 2
    const accessed = add(g, 'ice_wall')
    g.active = 'runner'
    exercise(g.access(accessed), d => pick(d, fromProgram ? program : wall, /Trash/))
    assert.equal(accessed.zone, 'discard')
    assert.equal(program.counters.virus, fromProgram ? 1 : 2)
    assert.equal(wall.counters.virus, fromProgram ? 2 : 1)
    assert.ok(wall.rezzed)
  }
})
