import assert from 'node:assert/strict'
import test from 'node:test'
import { add, agenda, fixture, identity, install, scored, start } from '../rulings/corpRulingsHelpers.ts'
import { answer, prompt, startRun, through, turn } from './choices.ts'
import { actions, move, ruleAt } from './driver.ts'

for (const id of [
  'haas_bioroid_precision_design',
  'titan_transnational_investing_in_your_future',
  'sportsmetal_go_big_or_go_home',
  'new_angeles_sol_your_news',
  'editorial_division_ad_nihilum',
])
  test(id + ' resolves the reward for scoring Hostile Takeover', () => {
    for (const pick of id.startsWith('editorial') ? [0, 1, 2] : [0, 1]) {
      const g = fixture(true)
      identity(g, id)
      const target = agenda(g, 'hostile_takeover')
      const current = add(g, 'lag_time', 'discard')
      const black = add(g, 'scorched_earth', 'deck')
      add(g, 'hedge_fund', 'deck')
      start(g)
      const before = g.corp.hand.length
      move(g, a => a.kind === 'score' && a.card === target.uid)
      if (ruleAt(g).endsWith('/trigger-order')) answer(g, target)
      if (id.startsWith('editorial')) {
        if (pick) {
          answer(g, 'yes')
          assert.ok(actions(g).some(a => a.card === black.uid))
          answer(g, pick === 2 ? black : 'decline')
        } else answer(g, 'no')
        assert.equal(g.decisionState().choice.choose, 'action')
        assert.equal(g.corp.hand.length, before + Number(pick === 2))
        assert.equal(black.zone, pick === 2 ? 'hand' : 'deck')
      } else if (id.startsWith('sportsmetal')) {
        answer(g, pick ? 'gain' : 'draw')
        assert.equal(g.corp.credits, pick ? 14 : 12)
        assert.equal(g.corp.hand.length, before + (pick ? 0 : 2))
      } else if (id.startsWith('titan')) {
        answer(g, pick ? 'yes' : 'no')
        assert.equal(target.counters.agenda || 0, pick)
      } else {
        answer(g, pick ? current : 'decline')
        assert.equal(current.zone, !pick ? 'discard' : id.startsWith('haas') ? 'hand' : 'other')
      }
      assert.equal(g.corp.badPub, 1)
    }
  })

for (const id of [
  'alice_merchant_clan_agitator',
  'laramy_fisk_savvy_investor',
  'dewi_subrotoputri_pedagogical_dhalang',
  'mercury_chrome_libertador',
  'zahya_sadeghi_versatile_smuggler',
  'pravdivost_consulting_political_solutions',
  'silhouette_stealth_operative',
  'steve_cambridge_master_grifter',
])
  test(id + ' resolves its central run ability on both boards', () => {
    for (const take of [true, false]) {
      const g = fixture(true)
      const me = identity(g, id)
      const site = id.startsWith('alice')
        ? 'archives'
        : id.startsWith('silhouette') || id.startsWith('steve')
          ? 'hq'
          : 'rd'
      if (id.startsWith('dewi')) for (let i = 0; i < 4; i++) install(g, 'cleaver')
      const wall = install(g, 'ice_wall', 'new')
      const heap = add(g, 'akamatsu_mem_chip', 'discard'),
        other = add(g, 'sure_gamble', 'discard')
      const second = add(g, 'hedge_fund', 'deck')
      add(g, 'hedge_fund', 'deck')
      startRun(g, site)
      prompt(g, id)
      const hq = g.corp.hand.length,
        credits = g.runner.credits
      if (id.startsWith('alice')) {
        const card = g.corp.hand[Number(take)]
        answer(g, card)
        assert.equal(card.zone, 'discard')
      } else if (id.startsWith('pravdivost')) {
        answer(g, take ? wall : 'decline')
        assert.equal(wall.counters.advancement || 0, Number(take))
      } else if (id.startsWith('steve')) {
        if (take) {
          answer(g, heap)
          assert.ok(actions(g).some(a => a.card === other.uid))
          answer(g, other)
          assert.equal(g.actingSeat, 'corp')
          answer(g, other)
        } else answer(g, 'decline')
        assert.equal(g.run!.accessed, 1)
        assert.equal(heap.zone, take ? 'hand' : 'discard')
        assert.equal(!!other.marks.removed, take)
      } else if (id.startsWith('silhouette')) {
        answer(g, take ? wall : 'decline')
        assert.equal(
          g.project('runner').log.some(t => t.includes(wall.card.title)),
          take,
        )
      } else {
        answer(g, take ? 'yes' : 'no')
        if (id.startsWith('laramy')) assert.equal(g.corp.hand.length, hq + Number(take))
        if (id.startsWith('dewi') || id.startsWith('zahya')) assert.equal(g.runner.credits, credits + Number(take))
        if (id.startsWith('mercury')) {
          const run = g.run!
          through(g, () => !g.run)
          assert.equal(run.accessed, 1 + Number(take))
          assert.equal(second.zone, 'deck')
        }
        if (id.startsWith('dewi')) assert.equal(!!me.marks.face, take)
      }
    }
  })

for (const id of [
  'argus_security_protection_guaranteed',
  'thule_subsea_safety_below',
  'poetri_luxury_brands_all_the_rage',
  'leela_patel_trained_pragmatist',
  'tao_salonga_telepresence_magician',
])
  test(id + ' reacts to a stolen agenda on R&D', () => {
    for (const take of [true, false]) {
      const g = fixture(true),
        first = install(g, 'ice_wall', 'hq'),
        second = install(g, 'ice_wall', 'archives')
      identity(g, id)
      if (id.startsWith('tao')) install(g, 'ice_wall', 'new')
      const extra = add(g, 'ice_wall')
      const steal = add(g, 'offworld_office', 'deck')
      startRun(g, 'rd')
      prompt(g, id)
      const grip = g.runner.hand.length,
        clicks = g.runner.clicks,
        credits = g.runner.credits
      assert.ok(g.runner.scored.includes(steal))
      if (id.startsWith('argus')) {
        answer(g, take ? 'tag' : 'damage')
        assert.equal(g.runner.tags, Number(take))
        assert.equal(g.runner.hand.length, grip - (take ? 0 : 2))
      } else if (id.startsWith('thule')) {
        answer(g, take ? 'yes' : 'no')
        assert.equal(g.runner.core, Number(!take))
        assert.equal(g.runner.clicks, clicks - Number(take))
        assert.equal(g.runner.credits, credits - 2 * Number(take))
      } else if (id.startsWith('leela')) {
        answer(g, take ? first : second)
        assert.equal(first.zone, take ? 'hand' : 'installed')
        assert.equal(second.zone, take ? 'installed' : 'hand')
      } else if (id.startsWith('tao')) {
        if (take) answer(g, first, second)
        else answer(g, 'decline')
        assert.ok(!g.run)
        assert.equal(first.server, take ? 'archives' : 'hq')
        assert.equal(second.server, take ? 'hq' : 'archives')
      } else {
        if (take) answer(g, extra, 'rd')
        else answer(g, 'decline')
        assert.ok(!g.run)
        assert.equal(extra.zone, take ? 'installed' : 'hand')
      }
    }
  })

test('At six counters The Horde offers all five effects and resets after resolving the choice', () => {
  for (let effect = 1; effect <= 5; effect++) {
    const g = fixture(),
      id = 'reboot_the_horde_defiant_disenfrancistos'
    const me = identity(g, id)
    const t = add(g, 'hedge_fund', 'deck')
    me.counters.power = 5
    startRun(g, 'rd')
    prompt(g, id)
    const grip = g.runner.hand.length,
      clicks = g.runner.clicks
    const runner = g.runner.credits,
      corp = g.corp.credits
    answer(g, '#' + effect)
    through(g, () => !g.run)
    assert.ok(!me.counters.power)
    assert.equal(g.runner.credits, runner + (effect === 1 ? 2 : 0))
    assert.equal(g.runner.hand.length, grip + (effect === 2 ? 1 : effect === 3 ? -1 : 0))
    assert.equal(g.runner.clicks, clicks + Number(effect === 3))
    assert.equal(g.corp.credits, corp - Number(effect === 4))
    assert.equal(t.zone, effect === 5 ? 'discard' : 'deck')
  }
})

test('Méliès keeps the campus secret until a successful matching run', () => {
  const id = 'melies_u_only_the_brightest'
  for (const site of ['rd', 'hq', 'archives', 'no-run']) {
    const g = fixture(true)
    identity(g, id)
    const old = add(g, 'hedge_fund', 'discard')
    prompt(g, id)
    const campus = site === 'no-run' ? 'archives' : site
    answer(g, campus)
    turn(g, 'runner')
    const top = g.corp.deck[0]
    assert.equal(g.project('corp').choices?.[0].server, campus)
    assert.equal(g.project('runner').choices, undefined)
    assert.ok(!g.project('runner').corp.identity.face)
    if (site === 'no-run') {
      const bank = g.corp.credits
      turn(g, 'corp')
      assert.equal(g.corp.credits, bank + 1)
      continue
    }
    move(g, a => a.kind === 'run' && a.server === site)
    prompt(g, id)
    const recover = site !== 'rd'
    if (recover) {
      answer(g, 'yes')
      assert.equal(top.zone, 'discard')
      answer(g, old)
    } else answer(g, 'no')
    assert.ok(g.project('runner').corp.identity.face)
    assert.equal(old.zone, recover ? 'hand' : 'discard')
    assert.equal(top.zone, recover ? 'discard' : 'deck')
  }
})

test('Freedom pays the selected virus counter and CTM can trace after the installed card is trashed', () => {
  for (const trace of [true, false]) {
    const g = fixture(true)
    identity(g, 'freedom_khumalo_crypto_anarchist')
    identity(g, 'nbn_controlling_the_message')
    const first = install(g, 'leech'),
      second = install(g, 'leech')
    first.counters.virus = second.counters.virus = 2
    const t = install(g, 'balanced_coverage', 'new')
    startRun(g, t.server!)
    through(g, () => ruleAt(g).endsWith('/access-card'))
    answer(g, /virus|Freedom/i, first)
    assert.equal(first.counters.virus, 1)
    assert.equal(second.counters.virus, 2)
    answer(g, trace ? 'yes' : 'no')
    if (trace) {
      assert.equal(g.project('corp').traceBid?.base, 4)
      answer(g, 0, 0)
    }
    assert.ok(!g.run)
    assert.equal(g.runner.tags, Number(trace))
    assert.equal(t.zone, 'discard')
  }
})

test('Esa can draw and sabotage after Thule inflicts core damage', () => {
  for (const take of [true, false]) {
    const g = fixture()
    identity(g, 'esa_afontov_eco_insurrectionist')
    const me = identity(g, 'thule_subsea_safety_below')
    add(g, 'offworld_office', 'deck')
    startRun(g, 'rd')
    prompt(g, me.id)
    const hand = g.runner.hand.length,
      size = g.corp.deck.length
    answer(g, 'no', take ? 'yes' : 'no')
    assert.equal(g.runner.core, 1)
    assert.equal(g.runner.hand.length, hand - Number(!take))
    if (take) answer(g, 'decline')
    assert.equal(g.corp.deck.length, size - 2 * Number(take))
  }
})

for (const id of ['earth_station_sea_headquarters', 'a_teia_ip_recovery'])
  test(id + ' keeps only the chosen remotes when Employee Strike expires', () => {
    const max = id.startsWith('earth') ? 1 : 2
    for (let lose = -1; lose <= max; lose++) {
      const g = fixture(true)
      const remotes = Array.from({ length: max }, () => install(g, 'ice_wall', 'new'))
      const extra = add(g, 'pad_campaign')
      // An archived game can already have its next decision pinned.
      if (lose < 0) g.timingVersion = 10
      const scoring = lose === 1 ? agenda(g, 'offworld_office', remotes[0].server) : undefined
      const op = add(g, 'lag_time')
      identity(g, id)
      const event = add(g, 'employee_strike')
      g.active = 'runner'
      start(g)
      move(g, a => a.kind === 'play' && a.card === event.uid)
      turn(g, 'corp')
      move(g, a => a.card === extra.uid && /New remote/i.test(a.label))
      remotes.push(extra)
      if (scoring) move(g, a => a.kind === 'score' && a.card === scoring.uid)
      else move(g, a => a.kind === 'play' && a.card === op.uid)
      if (lose >= 0) {
        for (const [i, p] of remotes.entries())
          if (i !== lose) {
            assert.equal(ruleAt(g), id + '/remote-to-keep')
            answer(g, p.server!)
          }
      }
      if (scoring) assert.equal(g.corp.credits, 12)
      assert.equal(event.zone, 'discard')
      for (const [i, p] of remotes.entries()) assert.equal(p.zone, i === lose ? 'discard' : 'installed')
    }
  })

test('Jemison advances the selected agenda after Sacrifice', () => {
  const g = fixture()
  identity(g, 'jemison_astronautics_sacrifice_audacity_success')
  const first = install(g, 'offworld_office', 'new'),
    keep = install(g, 'offworld_office', 'new')
  const op = add(g, 'sacrifice')
  scored(g, 'hostile_takeover')
  g.corp.badPub = 1
  start(g)
  answer(g, op, '#target', first)
  assert.equal(first.counters.advancement, 2)
  assert.ok(!keep.counters.advancement)
  assert.equal(g.corp.badPub, 0)
})

for (const id of [
  'issuaq_adaptics_sustaining_diversity',
  'the_outfit_family_owned_and_operated',
  'jinteki_personal_evolution',
  'poetri_luxury_brands_all_the_rage',
  'leela_patel_trained_pragmatist',
  'tao_salonga_telepresence_magician',
])
  test(id + ' sees an agenda scored on a later turn than its installation', () => {
    const g = fixture(),
      target = agenda(g, 'hostile_takeover')
    const first = install(g, 'ice_wall', 'hq'),
      second = install(g, 'ice_wall', 'rd')
    const pad = add(g, 'pad_campaign', 'deck')
    add(g, 'hedge_fund', 'deck')
    const me = identity(g, id)
    start(g)
    move(g, a => a.kind === 'score' && a.card === target.uid)
    if (ruleAt(g).endsWith('/trigger-order')) answer(g, target)
    if (id.startsWith('issuaq')) assert.equal(me.counters.power, 1)
    if (id.startsWith('the')) assert.equal(g.corp.credits, 15)
    if (id.startsWith('jinteki')) assert.equal(g.runner.hand.length, 4)
    if (id.startsWith('poetri')) {
      answer(g, pad)
      assert.equal(pad.zone, 'installed')
    }
    if (id.startsWith('leela')) {
      answer(g, first)
      assert.equal(first.zone, 'hand')
    }
    if (id.startsWith('tao')) {
      answer(g, first)
      assert.equal(first.server, 'rd')
      assert.equal(second.server, 'hq')
    }
  })

for (const id of [
  'sportsmetal_go_big_or_go_home',
  'bangun_when_disaster_strikes',
  'new_angeles_sol_your_news',
  'jinteki_personal_evolution',
  'epiphany_analytica_nations_undivided',
])
  test(id + ' reacts during a remote agenda theft', () => {
    const g = fixture(),
      target = install(g, 'oaktown_renovation', 'new')
    const me = identity(g, id),
      current = add(g, 'lag_time', 'discard')
    startRun(g, target.server!)
    through(g, () => g.runner.scored.includes(target))
    if (id.startsWith('sportsmetal')) {
      answer(g, 'gain')
      assert.equal(g.corp.credits, 7)
    }
    if (id.startsWith('new_angeles')) {
      answer(g, current)
      assert.equal(current.zone, 'other')
    }
    if (id.startsWith('epiphany')) assert.equal(me.counters.power, 1)
    if (id.startsWith('bangun')) {
      assert.equal(g.runner.tags, 1)
      assert.equal(g.runner.hand.length, 3)
    }
    if (id.startsWith('jinteki')) assert.equal(g.runner.hand.length, 4)
  })

test('Akiko accesses two cards only when both bids match', () => {
  for (const match of [true, false]) {
    const g = fixture(true)
    identity(g, 'akiko_nisei_head_case')
    add(g, 'hedge_fund', 'deck')
    add(g, 'hedge_fund', 'deck')
    startRun(g, 'rd')
    through(g, () => actions(g).some(a => a.pickPurpose === 'psiBid'))
    const attacking = g.run!
    answer(g, 1, match ? 1 : 0)
    through(g, () => !g.run)
    assert.equal(attacking.accessed, match ? 2 : 1)
  }
})

test('Edward Kim trashes the first operation he accesses', () => {
  const g = fixture(true),
    op = add(g, 'hedge_fund', 'deck')
  identity(g, 'edward_kim_humanitys_hammer')
  startRun(g, 'rd')
  through(g, () => op.zone === 'discard')
  assert.equal(g.runner.credits, 5)
})

test('Epiphany and René both benefit when René trashes a card he accessed', () => {
  const g = fixture()
  const me = identity(g, 'epiphany_analytica_nations_undivided')
  identity(g, 'rene_loup_arcemont_party_animal')
  const t = install(g, 'pad_campaign', 'new')
  const ice = add(g, 'ice_wall', 'deck')
  add(g, 'hedge_fund', 'deck')
  startRun(g, t.server!)
  through(g, () => ruleAt(g).endsWith('/access-card'))
  answer(g, /Trash/i)
  assert.equal(g.runner.hand.length, 6)
  assert.equal(g.runner.credits, 2)
  assert.equal(me.counters.power, 1)
  turn(g, 'corp')
  answer(g, me, ice, 'rd')
  assert.equal(ice.server, 'rd')
  assert.ok(!me.counters.power)
})
