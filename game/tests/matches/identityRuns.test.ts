import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, identity, install, live, start } from '../rulings/corpRulingsHelpers.ts'
import { answer, prompt, startRun, through } from './choices.ts'
import { actions, move } from './driver.ts'

test('Omar diverts his successful Archives run to either central', () => {
  for (const site of ['hq', 'rd']) {
    const g = fixture(),
      me = identity(g, 'omar_keung_conspiracy_theorist')
    g.active = 'runner'
    start(g)
    move(g, a => a.card === me.uid)
    prompt(g, me.id)
    answer(g, site)
    assert.equal(g.flags['success:' + site], 1)
    assert.ok(!g.flags['success:archives'])
  }
})

for (const id of [
  'barry_baz_wong_tri_maf_veteran',
  'the_foundry_refining_the_process',
  'nero_severn_information_broker',
  'null_whistleblower',
  'thunderbolt_armaments_peace_through_power',
  'ryo_phoenix_ono_out_of_the_ashes',
])
  test(id + ' resolves when Neural Katana is rezzed on a live run', () => {
    for (const pick of id.startsWith('the') ? [0, 1, 2] : [0, 1]) {
      const g = fixture(true)
      identity(g, id)
      const ice = install(g, 'neural_katana', 'rd')
      const copy = add(g, 'neural_katana', 'deck')
      const chip = add(g, 'akamatsu_mem_chip')
      const rig = install(g, 'cleaver')
      startRun(g, 'rd')
      through(g, () => actions(g).some(a => a.kind === 'rez'))
      move(g, a => a.kind === 'rez' && a.card === ice.uid)
      prompt(g, id)
      if (id.startsWith('barry')) {
        answer(g, pick ? chip : 'decline')
        assert.equal(chip.zone, pick ? 'installed' : 'hand')
        assert.equal(g.runner.credits, 5 - pick)
      } else if (id.startsWith('the')) {
        if (pick) {
          answer(g, 'yes')
          assert.ok(actions(g).some(a => a.card === copy.uid))
          answer(g, pick === 2 ? copy : 'decline')
        } else answer(g, 'no')
        assert.equal(g.actingSeat, 'runner')
        assert.equal(g.run!.ice, ice)
        assert.equal(copy.zone, pick === 2 ? 'hand' : 'deck')
      } else if (id.startsWith('nero')) {
        answer(g, pick ? 'yes' : 'no')
        assert.equal(!g.run, !!pick)
      } else if (id.startsWith('null')) {
        const strength = g.strength(ice)
        answer(g, pick ? chip : 'decline')
        assert.equal(g.strength(ice), strength - 2 * pick)
        assert.equal(chip.zone, pick ? 'discard' : 'hand')
      } else if (id.startsWith('thunderbolt')) {
        answer(g, pick ? rig : 'decline')
        assert.equal(rig.zone, pick ? 'discard' : 'installed')
        assert.equal(!!g.run, !!pick)
      } else {
        const card = g.corp.hand[pick]
        answer(g, card)
        assert.equal(g.runner.credits, 6)
        assert.equal(card.zone, 'discard')
      }
    }
  })

test('MTI can pass, or install an extra ice which the Runner can choose to approach', () => {
  const id = 'mti_mwekundu_life_improved'
  for (const addIce of [0, 1, 2]) {
    const g = fixture()
    const t = add(g, 'ice_wall')
    live(g, 'neural_katana', 'rd')
    identity(g, id)
    startRun(g, 'rd')
    prompt(g, id)
    if (addIce) {
      answer(g, t)
      assert.equal(g.actingSeat, 'corp')
      assert.equal(g.decisionState().choice.choose, 'install-replacement')
      answer(g, 'decline', addIce === 2 ? 'yes' : 'no')
    } else answer(g, 'decline')
    assert.equal(t.zone, addIce ? 'installed' : 'hand')
    if (addIce === 0) assert.equal(g.run!.accessed, 1)
    if (addIce === 1) assert.equal(g.run?.ice, t)
    if (addIce === 2) assert.ok(!g.run)
  }
})

test('Khan can discount a breaker after passing unrezzed ice', () => {
  for (const take of [true, false]) {
    const g = fixture(),
      id = 'khan_savvy_skiptracer'
    identity(g, id)
    install(g, 'ice_wall', 'rd')
    const t = add(g, 'cleaver')
    startRun(g, 'rd')
    prompt(g, id)
    answer(g, take ? t : 'decline')
    assert.equal(t.zone, take ? 'installed' : 'hand')
    assert.equal(g.runner.credits, take ? 6 - t.card.cost! : 5)
  }
})

test('AgInfusion redirects the approach to any other server and trashes only the approached ice', () => {
  for (const site of ['archives', 'hq', 'rd', 'remote1']) {
    const g = fixture()
    const me = identity(g, 'aginfusion_new_miracles_for_a_new_world')
    install(g, 'nico_campaign', 'new')
    const origin = site === 'rd' ? 'hq' : 'rd'
    const ice = install(g, 'ice_wall', origin)
    startRun(g, origin)
    through(g, () => actions(g).some(a => a.card === me.uid))
    answer(g, me, site)
    assert.equal(ice.zone, 'discard')
    assert.equal(g.run?.server, site)
  }
})

test('Leo ends the run by trashing just one of two defending bioroids', () => {
  const g = fixture()
  const me = identity(g, 'leo_construction_labor_solutions')
  const keep = live(g, 'eli_1_0', 'rd'),
    t = live(g, 'eli_1_0', 'rd')
  g.apply('corp', 'stop/approach-ice/always')
  startRun(g, 'rd')
  through(g, () => actions(g).some(a => a.card === me.uid))
  answer(g, me, t)
  assert.equal(t.zone, 'discard')
  assert.equal(keep.zone, 'installed')
  assert.ok(!g.run)
})

test('Seidr can recover after Enigma takes a click', () => {
  for (const take of [true, false]) {
    const g = fixture(),
      id = 'seidr_laboratories_destiny_defined'
    identity(g, id)
    live(g, 'enigma', 'rd')
    const t = add(g, 'offworld_office', 'discard')
    startRun(g, 'rd')
    prompt(g, id)
    answer(g, take ? t : 'decline')
    assert.equal(g.runner.clicks, 2)
    assert.equal(g.corp.deck[0] === t, take)
  }
})

test('Architects of Tomorrow can rez Eli for free after a passed bioroid', () => {
  const id = 'haas_bioroid_architects_of_tomorrow'
  for (const take of [true, false]) {
    const g = fixture()
    identity(g, id)
    const t = install(g, 'eli_1_0', 'hq')
    live(g, 'eli_1_0', 'rd')
    const job = add(g, 'inside_job')
    g.active = 'runner'
    start(g)
    move(g, a => a.kind === 'play' && a.card === job.uid)
    answer(g, 'rd')
    prompt(g, id)
    const credits = g.corp.credits
    answer(g, take ? t : 'decline')
    assert.equal(!!t.rezzed, take)
    assert.equal(g.corp.credits, credits)
  }
})

test('Arissana installs from grip during the run, then loses the non-trojan', () => {
  const g = fixture(),
    me = identity(g, 'arissana_rocha_nahu_street_artist')
  const t = add(g, 'cleaver')
  add(g, 'unity')
  live(g, 'ice_wall', 'rd')
  startRun(g, 'rd')
  through(g, () => actions(g).some(a => a.card === me.uid))
  answer(g, me, t)
  assert.equal(t.zone, 'installed')
  through(g, () => !g.run)
  assert.equal(t.zone, 'discard')
})

for (const id of ['au_co_the_gold_standard_in_clones', 'jinteki_potential_unleashed'])
  test(id + ' reacts once to a single instance of three net damage', () => {
    const g = fixture(),
      me = identity(g, id)
    live(g, 'neural_katana', 'rd')
    const first = g.runner.deck[0],
      next = g.runner.deck[1]
    startRun(g, 'rd')
    through(g, () => g.runner.hand.length === 2)
    if (id.startsWith('au_co')) assert.equal(me.counters.power, 1)
    else assert.equal(first.zone, 'discard')
    assert.equal(next.zone, 'deck')
  })

for (const id of ['gabriel_santiago_consummate_professional', 'liza_talking_thunder_prominent_legislator'])
  test(id + ' gains a reward for a central success', () => {
    const g = fixture()
    identity(g, id)
    startRun(g, 'hq')
    through(g, () => !!g.flags['success:hq'])
    if (id.startsWith('gabriel')) assert.equal(g.runner.credits, 7)
    else {
      assert.equal(g.runner.tags, 1)
      assert.equal(g.runner.hand.length, 7)
    }
  })

test('Padma charges an installed card on initiating a run against R&D', () => {
  const g = fixture()
  identity(g, 'captain_padma_isbister_intrepid_explorer')
  const card = install(g, 'unity')
  card.counters.power = 1
  startRun(g, 'rd')
  answer(g, card)
  assert.equal(card.counters.power, 2)
})

test('Jesminder prevents the first tag on a winning Hunter trace during a run', () => {
  const g = fixture()
  identity(g, 'jesminder_sareen_girl_behind_the_curtain')
  live(g, 'hunter', 'rd')
  startRun(g, 'rd')
  through(g, () => !!g.project(g.actingSeat).traceBid)
  const attacking = g.run!
  answer(g, 0, 0)
  assert.ok(attacking.flags.sareen)
  assert.equal(g.runner.tags, 0)
})

for (const id of [
  'los_data_hijacker',
  'nasir_meidan_cyber_explorer',
  'rielle_kit_peddler_transhuman',
  'quetzal_free_spirit',
])
  test(id + ' reacts to an advanced Ice Wall on approach or encounter', () => {
    const g = fixture()
    const me = identity(g, id)
    identity(g, 'weyland_consortium_builder_of_nations')
    const wall = install(g, 'ice_wall', 'rd')
    wall.counters.advancement = 1
    g.apply('runner', 'stop/encounter-ice/always')
    startRun(g, 'rd')
    through(g, () => actions(g).some(a => a.kind === 'rez'))
    answer(g, wall)
    through(g, () => g.run?.phase === 'encounter-ice')
    if (id.startsWith('los')) assert.equal(g.runner.credits, 7)
    if (id.startsWith('nasir')) assert.equal(g.runner.credits, 1)
    if (id.startsWith('rielle')) assert.ok(g.subtype(wall, 'code gate'))
    if (id.startsWith('quetzal')) {
      const encounter = g.run!
      answer(g, me)
      assert.ok(encounter.subs[0].broken)
    }
    through(g, () => g.runner.hand.length < 5)
    assert.equal(g.runner.hand.length, 4)
  })

test('Spark removes one Runner credit when the Corp rezzes an advertisement', () => {
  const g = fixture()
  identity(g, 'spark_agency_worldswide_reach')
  const ice = install(g, 'pop_up_window', 'rd')
  startRun(g, 'rd')
  through(g, () => actions(g).some(a => a.kind === 'rez'))
  answer(g, ice)
  assert.ok(ice.rezzed)
  assert.equal(g.runner.credits, 4)
})
