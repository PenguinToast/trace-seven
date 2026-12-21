import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, install, live, scored } from '../rulings/corpRulingsHelpers.ts'
import { answer, playOperation } from './choices.ts'
import { actions } from './driver.ts'

for (const [id, type, faceup] of [
  ['rover_algorithm', 'ice_wall', true],
  ['patch', 'ice_wall', true],
  ['sub_boost', 'ice_wall', true],
  ['eavesdrop', 'ice_wall', true],
  ['wetwork_refit', 'eli_1_0', true],
  ['bioroid_efficiency_research', 'eli_1_0', false],
  ['oversight_ai', 'ice_wall', false],
  ['mca_informant', 'film_critic', false],
  ['transparency_initiative', 'offworld_office', false],
] as const)
  test(id + ' attaches to the intended physical host', () => {
    const g = fixture(true)
    const place = faceup ? live : install
    const first = place(g, type, 'new'),
      second = place(g, type, 'new')
    const op = playOperation(g, id)
    answer(g, second)
    assert.equal(op.host, second)
    assert.notEqual(op.host, first)
    if (second.card.type === 'ice') assert.ok(second.rezzed)
  })

for (const [id, sequence, added, transferred] of [
  ['audacity', ['agenda', 'agenda'], 2, 0],
  ['shipment_from_tennin', ['agenda'], 2, 0],
  ['shipment_from_vladisibirsk', ['agenda', 'agenda', 'agenda', 'agenda'], 4, 0],
  ['seamless_launch', ['agenda'], 2, 0],
  ['shipment_from_sansan', [2, 'agenda'], 2, 0],
  ['shipment_from_sansan', [0], 0, 0],
  ['shipment_from_kaguya', ['agenda', 'decline'], 1, 0],
  ['trick_of_light', ['agenda', 'wall', 2], 2, 2],
  ['trick_of_light', ['agenda', 'wall', 0], 0, 0],
  ['trick_of_light', ['agenda', 'decline'], 0, 0],
  ['red_planet_couriers', ['agenda'], 3, 3],
  ['big_deal', ['agenda', 'no'], 4, 0],
  ['big_deal', ['wall'], 0, -4],
  ['dedication_ceremony', ['wall'], 0, -3],
  ['commercialization', ['wall'], 0, 0],
  ['success', ['forfeit', 'agenda'], 4, 0],
] as const)
  test(id + ' counter allocation ' + sequence, () => {
    const g = fixture()
    const agenda = install(g, 'offworld_office', 'new')
    install(g, 'offworld_office', 'new')
    const wall = live(g, 'ice_wall', 'rd')
    live(g, 'ice_wall', 'hq')
    wall.counters.advancement = 3
    g.runner.tags = 2
    scored(g, 'hostile_takeover')
    const forfeited = scored(g, 'offworld_office')
    if (id === 'shipment_from_tennin') g.turn = 1
    const op = playOperation(g, id)
    for (const choice of sequence) {
      answer(g, choice === 'agenda' ? agenda : choice === 'wall' ? wall : choice === 'forfeit' ? forfeited : choice)
      if (choice === 'agenda' && id === 'shipment_from_kaguya')
        assert.equal(g.project('corp').pickProgress?.picked.length, 1)
      if (choice === 'agenda' && id === 'big_deal') assert.equal(agenda.counters.advancement, 4)
      if (choice === 'wall' && id === 'trick_of_light')
        assert.deepEqual(
          actions(g).map(a => a.mode),
          [0, 1, 2],
        )
    }
    assert.equal(agenda.zone, 'installed')
    assert.equal(agenda.counters.advancement || 0, added)
    assert.equal(wall.counters.advancement || 0, 3 - transferred)
    if (['shipment_from_sansan', 'shipment_from_kaguya', 'trick_of_light'].includes(id)) {
      assert.equal(op.zone, 'discard')
      const total = g.installed('corp').reduce((n, card) => n + (card.counters.advancement || 0), 0)
      assert.equal(total, 3 - transferred + added)
    }
    if (id === 'commercialization') assert.equal(g.corp.credits, 33)
    if (id === 'audacity') assert.equal(g.corp.hand.length, 0)
    if (id === 'success') assert.ok(!g.corp.scored.includes(forfeited))
  })

test('Big Deal scores the chosen agenda and resolves its income before ending the phase', () => {
  const g = fixture(true),
    target = install(g, 'offworld_office', 'new')
  install(g, 'offworld_office', 'new')
  playOperation(g, 'big_deal')
  answer(g, target, 'yes')
  assert.ok(g.corp.scored.includes(target))
  assert.equal(g.corp.credits, 20)
  assert.equal(g.corp.clicks, 0)
})

for (const [id, type, pickSite, rezzed, counters] of [
  ['ad_blitz', 'pad_campaign', true, true, 0],
  ['restore', 'pad_campaign', true, true, 0],
  ['casting_call', 'offworld_office', true, false, 0],
  ['building_blocks', 'ice_wall', true, true, 0],
  ['ad_blitz', 'product_placement', true, true, 0],
  ['ad_blitz', 'pop_up_window', true, true, 0],
  ['retirement_plan', 'ice_wall', true, false, 0],
  ['reanimation_protocol', 'grubber', true, true, 0],
  ['reanimation_protocol', 'ice_wall', true, true, 0],
  ['trust_operation', 'offworld_office', true, false, 0],
  ['trust_operation', 'ice_wall', true, true, 0],
  ['restore', 'offworld_office', true, false, 0],
  ['mushin_no_shin', 'offworld_office', false, false, 3],
  ['ip_enforcement', 'offworld_office', true, false, 1],
] as const)
  test(id + ' installs the intended ' + type, () => {
    const g = fixture(true)
    const from = ['retirement_plan', 'restore', 'trust_operation', 'reanimation_protocol'].includes(id)
      ? 'discard'
      : 'hand'
    const target = add(g, type, from),
      other = add(g, type, from)
    install(g, 'ice_wall', 'new')
    const resource = install(g, 'film_critic')
    install(g, 'film_critic')
    g.runner.tags = 3
    if (id === 'ip_enforcement') for (const p of [other, target]) g.addToScore(p, 'runner')
    playOperation(g, id)
    if (id === 'trust_operation') answer(g, resource)
    if (id === 'ad_blitz') answer(g, 1)
    if (id === 'ip_enforcement') answer(g, 2)
    answer(g, target)
    if (pickSite) answer(g, /New remote/i)
    assert.equal(target.zone, 'installed')
    assert.ok(target.server?.startsWith('remote'))
    assert.equal(!!target.rezzed, rezzed)
    assert.equal(target.counters.advancement || 0, counters)
    assert.notEqual(other.zone, 'installed')
    if (id === 'trust_operation') assert.equal(resource.zone, 'discard')
    if (id === 'reanimation_protocol') assert.equal(g.corp.badPub, type === 'grubber' ? 0 : 1)
  })

for (const id of ['greasing_the_palm', 'fast_break', 'priority_construction', 'psychokinesis'])
  test(id + ' keeps the selected remote and install bonus', () => {
    for (const site of ['existing-remote', 'new-remote', 'decline']) {
      if (id === 'priority_construction' && site === 'decline') continue
      const g = fixture(true),
        guard = install(g, id === 'psychokinesis' ? 'ice_wall' : 'nico_campaign', 'new')
      g.runner.tags = 1
      g.addToScore(add(g, 'hostile_takeover'), 'runner')
      const top = id === 'psychokinesis'
      const target = add(g, top ? 'offworld_office' : 'ice_wall', top ? 'deck' : 'hand')
      add(g, top ? 'offworld_office' : 'ice_wall', top ? 'deck' : 'hand')
      const op = playOperation(g, id)
      if (id === 'fast_break') {
        const count = site === 'existing-remote' ? 1 : 0
        const before = g.corp.hand.length
        answer(g, count)
        assert.equal(g.corp.hand.length, before + count)
      }
      answer(g, site === 'decline' ? site : target)
      if (site === 'decline') {
        assert.equal(op.zone, 'discard')
        assert.deepEqual(g.installed('corp'), [guard])
        assert.equal(target.zone, top ? 'deck' : 'hand')
        continue
      }
      const existing = site === 'existing-remote'
      assert.ok(actions(g).some(a => a.server === guard.server || a.mode === guard.server))
      assert.equal(op.zone, 'other')
      if (id === 'greasing_the_palm') {
        answer(g, existing ? guard.server! : /New remote/i, existing ? 'yes' : 'no')
        assert.equal(g.runner.tags, existing ? 0 : 1)
        assert.equal(target.counters.advancement || 0, existing ? 1 : 0)
      } else answer(g, site)
      assert.equal(target.zone, 'installed')
      assert.equal(target.server === guard.server, existing)
      if (id === 'priority_construction') assert.equal(target.counters.advancement, 3)
    }
  })

for (const id of [
  'friends_in_high_places',
  'ultraviolet_clearance',
  'shipment_from_mirrormorph',
  'mitosis',
  'replanting',
])
  test(id + ' installs an agenda and tracks the server through later picks', () => {
    const g = fixture(true)
    const t = add(g, 'offworld_office', id.startsWith('friends') ? 'discard' : 'hand')
    const y = install(g, 'ice_wall', 'hq')
    install(g, 'ice_wall', 'new')
    const op = playOperation(g, id)
    if (id === 'replanting') answer(g, y)
    answer(g, t)
    if (id === 'mitosis') assert.equal(t.zone, 'installed')
    else assert.equal(op.zone, 'other')
    if (id !== 'mitosis') answer(g, /New remote/i)
    if (id === 'replanting') answer(g, y, 'rd')
    if (id === 'mitosis' || id === 'shipment_from_mirrormorph') answer(g, 'decline')
    assert.equal(g.installed('corp').length, 3)
    if (id === 'mitosis') assert.equal(op.zone, 'discard')
    assert.equal(t.zone, 'installed')
    assert.equal(y.server, id === 'replanting' ? 'rd' : 'hq')
    assert.equal(t.counters.advancement || 0, id === 'mitosis' ? 2 : 0)
  })

test('Business as Usual can stop after advancing one card, or also clear one virus', () => {
  for (const clear of [false, true]) {
    const g = fixture()
    scored(g, 'send_a_message')
    const target = install(g, 'ice_wall', 'hq'),
      other = install(g, 'ice_wall', 'rd')
    const leech = install(g, 'leech'),
      keep = install(g, 'leech')
    leech.counters.virus = keep.counters.virus = 2
    const op = playOperation(g, 'business_as_usual')
    answer(g, 'advance')
    assert.ok(actions(g).some(a => a.card === target.uid))
    answer(g, target)
    assert.equal(g.project('corp').pickProgress?.picked.length, 1)
    answer(g, 'decline', clear ? 'yes' : 'no')
    if (clear) {
      assert.ok(actions(g).some(a => a.card === leech.uid))
      answer(g, leech)
    }
    assert.equal(op.zone, 'discard')
    assert.equal(target.counters.advancement, 1)
    assert.ok(!other.counters.advancement)
    assert.equal(leech.counters.virus || 0, clear ? 0 : 2)
    assert.equal(keep.counters.virus, 2)
  }
})

test('Divert Power can decline its discounted rez after one derez', () => {
  for (const rez of [true, false]) {
    const g = fixture(),
      first = live(g, 'ice_wall', 'hq')
    const keep = live(g, 'ice_wall', 'rd'),
      target = install(g, 'rototurret', 'archives')
    playOperation(g, 'divert_power')
    answer(g, first)
    assert.equal(g.project('corp').pickProgress?.picked.length, 1)
    answer(g, 'decline', rez ? target : 'decline')
    assert.ok(keep.rezzed && !first.rezzed)
    assert.equal(!!target.rezzed, rez)
    assert.equal(g.corp.credits, rez ? 27 : 28)
  }
})

for (const id of ['realloc', 'shoot_the_moon'])
  test(id + ' toggles just the chosen ice', () => {
    const g = fixture()
    g.runner.tags = 2
    const derez = id === 'realloc'
    const make = derez ? live : install
    const first = make(g, 'ice_wall', 'hq'),
      keep = make(g, 'ice_wall', 'rd')
    const target = make(g, 'rototurret', 'archives')
    playOperation(g, id)
    answer(g, target, first)
    assert.equal(!!keep.rezzed, derez)
    assert.equal(!!target.rezzed, !derez)
    assert.equal(!!first.rezzed, !derez)
    assert.equal(g.corp.credits, derez ? 35 : 27)
  })

test('Unleash pays a tag and offers Archer income or program trash or no subroutine', () => {
  for (const mode of ['#zero', '#positive', 'decline']) {
    const g = fixture()
    g.runner.tags = 1
    const target = install(g, 'archer', 'rd')
    const cleaver = install(g, 'cleaver')
    install(g, 'ice_wall', 'hq')
    playOperation(g, 'unleash')
    answer(g, target, mode === '#positive' ? /Trash.*program/i : mode)
    assert.equal(g.runner.tags, 0)
    assert.ok(target.rezzed)
    assert.equal(g.corp.credits, mode === '#zero' ? 32 : 30)
    if (mode === '#positive' && cleaver.zone === 'installed') answer(g, cleaver)
    assert.equal(cleaver.zone, mode === '#positive' ? 'discard' : 'installed')
  }
})

test('Next Level Clearance trashes one NEXT and advances another ice', () => {
  const g = fixture(),
    first = live(g, 'next_bronze', 'rd')
  const keep = live(g, 'next_bronze', 'archives'),
    target = install(g, 'ice_wall', 'hq')
  playOperation(g, 'reboot_next_level_clearance')
  answer(g, first)
  assert.equal(g.project('corp').pickProgress?.picked.length, 1)
  answer(g, 'decline', target)
  assert.equal(first.zone, 'discard')
  assert.equal(keep.zone, 'installed')
  assert.equal(target.counters.advancement, 1)
})

test('Mise en Place moves one rezzed ice and pays one credit to purge', () => {
  const g = fixture(),
    first = live(g, 'ice_wall', 'rd')
  const keep = live(g, 'ice_wall', 'archives'),
    leech = install(g, 'leech')
  leech.counters.virus = 1
  playOperation(g, 'reboot_mise_en_place')
  answer(g, /Trash ice/, first, 'hq', /purge/i)
  assert.ok(first.rezzed && first.server === 'hq')
  assert.equal(keep.server, 'archives')
  assert.ok(!leech.counters.virus)
  assert.equal(g.corp.credits, 29)
})

for (const site of ['rd', 'hq', 'archives', 'remote1'])
  test('Sunset exchanges inner and outer ice on ' + site, () => {
    const g = fixture()
    install(g, 'nico_campaign', 'new')
    for (const server of g.servers) {
      install(g, 'ice_wall', server.id)
      install(g, 'rototurret', server.id)
    }
    const server = g.servers.find(s => s.id === site)!
    const expected = [...server.ice].reverse()
    playOperation(g, 'sunset')
    answer(g, site)
    assert.deepEqual(new Set(actions(g).map(a => a.card)), new Set(expected.map(p => p.uid)))
    answer(g, expected[0])
    assert.deepEqual(server.ice, expected)
  })

test('Mutate pays with the chosen ice and rezzes the first one revealed', () => {
  const g = fixture()
  const old = live(g, 'ice_wall', 'hq'),
    keep = live(g, 'ice_wall', 'rd')
  const next = add(g, 'archer', 'deck')
  add(g, 'hedge_fund', 'deck')
  playOperation(g, 'mutate')
  answer(g, old)
  assert.equal(old.zone, 'discard')
  assert.equal(keep.server, 'rd')
  assert.equal(next.server, 'hq')
  assert.ok(next.rezzed)
})
