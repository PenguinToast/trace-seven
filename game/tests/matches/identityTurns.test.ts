import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { add, fixture, identity, install, live, scored, start } from '../rulings/corpRulingsHelpers.ts'
import { answer, prompt, startRun, through, turn } from './choices.ts'
import { actions, move, ruleAt } from './driver.ts'

for (const id of [
  'au_co_the_gold_standard_in_clones',
  'tennin_institute_the_secrets_within',
  'next_design_guarding_the_net',
  'blue_sun_powering_the_future',
  'apex_invasive_predator',
])
  test(id + ' can take or decline the opening ability', () => {
    for (const accept of [true, false]) {
      const g = fixture(true)
      const me = identity(g, id)
      const wall = live(g, 'ice_wall', 'rd')
      const card = add(g, me.owner === 'corp' ? 'ice_wall' : 'sure_gamble')
      if (id.startsWith('au_co')) me.counters.power = 2
      g.active = me.owner
      prompt(g, id)
      if (id.startsWith('au_co')) {
        const top = g.corp.deck.slice(0, 3)
        answer(g, accept ? 'yes' : 'no')
        assert.equal(me.counters.power, accept ? 0 : 2)
        if (accept) answer(g, top[2])
        assert.equal(top[2].zone, accept ? 'discard' : 'deck')
      } else if (id.startsWith('tennin')) {
        answer(g, accept ? wall : 'decline')
        assert.equal(wall.counters.advancement || 0, Number(accept))
      } else if (id.startsWith('blue_sun')) {
        const before = g.corp.credits
        answer(g, accept ? wall : 'decline')
        assert.equal(g.corp.credits, before + Number(accept))
        assert.equal(wall.zone, accept ? 'hand' : 'installed')
      } else {
        answer(g, accept ? card : 'decline')
        if (id.startsWith('next')) {
          if (accept) {
            assert.equal(ruleAt(g), id + '/server')
            answer(g, 'hq', 'decline')
          }
          assert.equal(g.decisionState().choice.choose, 'action')
          assert.equal(g.corp.clicks, 3)
          assert.deepEqual(g.servers.find(s => s.id === 'hq')!.ice, accept ? [card] : [])
        }
        assert.equal(card.zone, accept ? 'installed' : 'hand')
      }
    }
  })

test('Azmari observes the actual installed card type and can decline to name one', () => {
  const id = 'azmari_edtech_shaping_the_future'
  for (const type of [
    'agenda',
    'asset',
    'decline',
    'event',
    'hardware',
    'ice',
    'identity',
    'operation',
    'program',
    'resource',
    'upgrade',
  ]) {
    const g = fixture()
    identity(g, id)
    const target = add(g, 'cleaver')
    prompt(g, id)
    answer(g, type)
    turn(g, 'runner')
    const bank = g.corp.credits
    move(g, a => a.kind === 'play' && a.card === target.uid)
    assert.equal(target.zone, 'installed')
    assert.equal(g.corp.credits, bank + (type === 'program' ? 2 : 0))
  }
})

for (const id of ['pt_untaian_lifes_building_blocks', 'sso_industries_fueling_innovation'])
  test(id + ' can advance an ice at the end of the turn', () => {
    for (const accept of [true, false]) {
      const g = fixture()
      const wall = install(g, 'ice_wall', 'hq')
      const faceup = install(g, 'oaktown_renovation', 'new')
      assert.ok(faceup.faceup)
      for (const p of [...g.corp.hand]) g.move(p, 'deck')
      identity(g, id)
      start(g)
      prompt(g, id)
      const credits = g.corp.credits
      answer(g, accept ? wall : 'decline')
      assert.equal(wall.counters.advancement || 0, !accept ? 0 : id.startsWith('pt') ? 1 : 2)
      assert.equal(g.corp.credits, credits - Number(accept && id.startsWith('pt')))
    }
  })

for (const id of ['magdalene_keino_chemutai_cryptarchitect', 'lat_ethical_freelancer'])
  for (const take of [true, false])
    test(id + (take ? ' accepts' : ' declines') + ' after reaching the hand limit', () => {
      const g = fixture(),
        t = add(g, 'cleaver')
      identity(g, id)
      g.active = 'runner'
      start(g)
      through(g, () => ruleAt(g) === '/discard-to-hand-size')
      answer(g, t)
      prompt(g, id)
      answer(g, id.startsWith('lat') ? (take ? 'yes' : 'no') : take ? t : 'decline')
      assert.equal(t.zone, take && !id.startsWith('lat') ? 'installed' : 'discard')
      assert.equal(g.runner.hand.length, 5 + Number(take && id.startsWith('lat')))
    })

test('Muslihat reveals the top breaker only when taking it', () => {
  for (const draw of [true, false]) {
    const g = fixture(true),
      id = 'muslihat_multifarious_marketeer'
    identity(g, id)
    g.active = 'runner'
    const t = add(g, 'cleaver', 'deck')
    prompt(g, id)
    answer(g, draw ? 'yes' : 'no')
    assert.equal(t.zone, draw ? 'hand' : 'deck')
  }
})

test('Ayla retrieves a specific set-aside copy after shuffling two away', () => {
  const g = new Match('ayla', decks['starter-corp'], {
    ...decks['starter-runner'],
    identity: 'ayla_bios_rahim_simulant_specialist',
  })
  for (let i = 0; i < 2; i++) move(g, actions(g)[0])
  g.active = 'runner'
  start(g)
  const me = g.runner.identity,
    t = g.hosted(me)[1]
  answer(g, me, t)
  assert.equal(t.zone, 'hand')
  assert.equal(g.hosted(me).length, 3)
})

test('Mako can spend the fourth counter for Market Disruption or retain all five events', () => {
  for (const play of [true, false]) {
    const g = new Match('mako', decks['starter-corp'], {
      ...decks['starter-runner'],
      format: 'history:reboot-new_normal:',
      identity: 'reboot_mako_shuusei_black_sheep',
    })
    move(g, a => a.id === 'reboot_market_disruption')
    for (let i = 0; i < 4; i++) move(g, actions(g)[0])
    const me = g.runner.identity
    const t = g.hosted(me).find(t => t.id === 'reboot_market_disruption')!
    me.counters.virus = 3
    startRun(g, 'archives')
    prompt(g, me.id)
    const credits = g.corp.credits
    answer(g, play ? t : 'decline')
    assert.equal(g.hosted(me).length, play ? 4 : 5)
    assert.equal(me.counters.virus, play ? 0 : 4)
    assert.equal(g.corp.credits, credits - (play ? 2 : 0))
  }
})

test('Adam excludes the chosen directive before installing the other three', () => {
  const g = new Match('adam', decks['starter-corp'], {
    ...decks['starter-runner'],
    identity: 'adam_compulsive_hacker',
  })
  answer(g, /Neutralize All Threats/)
  turn(g, 'corp')
  assert.equal(g.rig.length, 3)
  assert.ok(g.rig.every(p => p.id !== 'neutralize_all_threats'))
})

test('Biotech keeps each facility secret until the flip, then resolves the selected facility', () => {
  for (const n of [0, 1, 2]) {
    const g = fixture(true)
    const t = install(g, 'offworld_office', 'new')
    install(g, 'ice_wall', 'rd')
    const old = add(g, 'hedge_fund', 'discard')
    const me = identity(g, 'jinteki_biotech_life_imagined')
    prompt(g, me.id)
    answer(g, '#' + n)
    turn(g, 'corp')
    assert.ok(!g.project('runner').corp.identity.face)
    answer(g, me)
    assert.equal(me.marks.face, n + 1)
    if (n === 2) answer(g, t)
    assert.equal(g.runner.hand.length, n === 0 ? 3 : 5)
    assert.equal(old.zone, n === 1 ? 'deck' : 'discard')
    assert.equal(t.counters.advancement || 0, n === 2 ? 4 : 0)
  }
})

test('GRNDL and Valencia put their starting bad publicity on the Corp', () => {
  const g = fixture()
  identity(g, 'grndl_power_unleashed')
  identity(g, 'valencia_estevez_the_angel_of_cayambe')
  turn(g, 'corp')
  assert.equal(g.corp.badPub, 2)
  assert.equal(g.corp.credits, 10)
})

for (const id of [
  'maxx_maximum_punk_rock',
  'nyusha_sable_sintashta_symphonic_prodigy',
  'nathaniel_gnat_hall_one_of_a_kind',
  'iain_stirling_retired_spook',
])
  test(id + ' applies its start-of-turn bonus', () => {
    const g = fixture()
    identity(g, id)
    g.active = 'runner'
    if (id.startsWith('iain')) scored(g, 'offworld_office')
    if (id.startsWith('nathaniel'))
      g.runner.deck.push(
        ...g.runner.hand.splice(2).map(p => {
          p.zone = 'deck'
          return p
        }),
      )
    const top = g.runner.deck.slice(0, 3)
    turn(g, 'runner')
    if (id.startsWith('maxx'))
      assert.deepEqual(
        top.map(p => p.zone),
        ['discard', 'discard', 'hand'],
      )
    else if (id.startsWith('nyusha')) {
      const site = ['archives', 'hq', 'rd'].find(s => g.flags['mark:' + s])
      assert.ok(site)
      move(g, a => a.kind === 'run' && a.server === site)
      through(g, () => !!g.flags['success:' + site])
      assert.equal(g.runner.clicks, 4)
    } else assert.equal(g.runner.credits, id.startsWith('iain') ? 7 : 6)
  })

test('Earth Station flips back on HQ success while SYNC can spend a click to flip back', () => {
  for (const id of ['earth_station_sea_headquarters', 'sync_everything_everywhere']) {
    const g = fixture(),
      me = identity(g, id)
    start(g)
    answer(g, me)
    assert.ok(me.marks.face)
    assert.equal(g.corp.clicks, 2)
    if (id.startsWith('sync')) {
      answer(g, me)
      assert.equal(g.corp.clicks, 1)
    } else {
      turn(g, 'runner')
      move(g, a => a.kind === 'run' && a.server === 'hq')
      through(g, () => !!g.flags['success:hq'])
      assert.equal(g.runner.credits, 5)
    }
    assert.ok(!me.marks.face)
  }
})

test('Restoring Humanity and Hoshiko use different end-of-turn conditions', () => {
  const g = fixture()
  identity(g, 'jinteki_restoring_humanity')
  const runner = identity(g, 'hoshiko_shiro_untold_protagonist')
  add(g, 'hedge_fund', 'deck')
  startRun(g, 'rd')
  turn(g, 'corp')
  assert.ok(runner.marks.face)
  assert.equal(g.runner.credits, 10)
  turn(g, 'runner')
  assert.ok(g.corp.discard.some(p => !p.faceup))
  assert.equal(g.corp.credits, 9)
  assert.equal(g.runner.hand.length, 6)
  assert.equal(g.runner.credits, 9)
})

test('Nebula earns a credit, refunds the next operation click and flips back on HQ success', () => {
  const g = fixture(),
    me = identity(g, 'nebula_talent_management_making_stars')
  const second = add(g, 'hedge_fund', 'deck')
  const first = add(g, 'hedge_fund', 'deck')
  start(g)
  answer(g, first)
  turn(g, 'runner')
  assert.ok(me.marks.face)
  assert.equal(g.corp.credits, 12)
  turn(g, 'corp')
  answer(g, second)
  assert.equal(g.corp.clicks, 3)
  turn(g, 'runner')
  move(g, a => a.kind === 'run' && a.server === 'hq')
  through(g, () => !!g.flags['success:hq'])
  assert.ok(!me.marks.face)
})
