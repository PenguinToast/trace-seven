import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, install, live, scored, start } from '../rulings/corpRulingsHelpers.ts'
import { answer, playOperation } from './choices.ts'
import { actions, move } from './driver.ts'

for (const [id, before, after, income] of [
  ['attitude_adjustment', 'hand', 'deck', 2],
  ['reuse', 'hand', 'discard', 2],
  ['celebrity_gift', 'hand', 'hand', 2],
  ['special_report', 'hand', 'redrawn', 0],
  ['liquidation', 'installed', 'discard', 3],
  ['mutually_assured_destruction', 'installed', 'discard', 0],
  ['genotyping', 'discard', 'deck', 0],
  ['reclamation_order', 'discard', 'hand', 0],
  ['invasion_of_privacy', 'grip', 'discard', 0],
] as const)
  test(id + ' can finish its selection after one copy', () => {
    const g = fixture(true)
    const obtain = () =>
      before === 'installed'
        ? live(g, 'ice_wall')
        : before === 'grip'
        ? add(g, 'sure_gamble')
        : add(g, 'offworld_office', before)
    const one = obtain(),
      two = obtain(),
      oldId = one.uid
    const original = one.zone
    const op = playOperation(g, id)
    if (id === 'invasion_of_privacy') answer(g, 0, 0)
    if (id === 'reclamation_order') answer(g, 'Offworld Office')
    answer(g, one)
    assert.equal(g.project(g.actingSeat).pickProgress?.picked.length, 1)
    answer(g, 'decline')
    if (after === 'redrawn') assert.notEqual(one.uid, oldId)
    else assert.equal(one.zone, after)
    assert.equal(two.zone, original)
    assert.equal(g.corp.credits, 30 - op.card.cost! + income)
    if (id === 'mutually_assured_destruction') assert.equal(g.runner.tags, 1)
  })

for (const id of [
  'digital_rights_management',
  'fast_track',
  'localized_product_line',
  'recruiting_trip',
  'pivot',
  'reboot_crunch_time',
  'reboot_due_diligence',
  'secure_and_protect',
])
  test(id + ' can find a specific card or fail to find', () => {
    for (const find of [false, true]) {
      const g = fixture(true)
      g.runner.tags = 2
      scored(g, 'send_a_message')
      const name =
        id === 'recruiting_trip'
          ? 'bernice_mai'
          : id === 'reboot_due_diligence'
          ? 'closed_accounts'
          : id === 'reboot_crunch_time' || id === 'secure_and_protect'
          ? 'ice_wall'
          : 'offworld_office'
      if (id === 'digital_rights_management') g.serial = 2
      const target = add(g, name, find && id === 'reboot_crunch_time' ? 'discard' : 'deck')
      const other = add(g, name, 'deck')
      if (id === 'recruiting_trip') add(g, 'keegan_lane', 'deck')
      add(g, 'ice_wall', 'discard')
      const hedge = add(g, 'hedge_fund')
      add(g, 'hedge_fund', 'deck')
      const op = playOperation(g, id)
      const deckSize = g.corp.deck.length
      if (id === 'recruiting_trip') answer(g, 2)
      if (id === 'reboot_crunch_time') {
        answer(g, find ? 'discard' : 'deck')
        assert.equal(
          actions(g).some(a => a.card === other.uid),
          !find,
        )
      }
      if (id === 'localized_product_line' && find) {
        answer(g, other)
        assert.ok(actions(g).some(a => a.card === target.uid))
      }
      answer(g, find ? target : 'decline')
      if (find && ['localized_product_line', 'recruiting_trip'].includes(id)) {
        assert.equal(g.project('corp').pickProgress?.picked.length, 1)
        answer(g, 'decline')
      }
      if (id === 'digital_rights_management') answer(g, 'decline')
      if (id === 'pivot') {
        answer(g, find ? hedge : 'decline')
        assert.equal(hedge.zone, find ? 'discard' : 'hand')
      }
      if (find && id === 'secure_and_protect') {
        answer(g, 'archives')
        assert.equal(target.server, 'archives')
      }
      assert.equal(op.zone, 'discard')
      const takeBoth = find && id === 'localized_product_line'
      assert.equal(other.zone, takeBoth ? 'hand' : 'deck')
      assert.equal(g.corp.deck.length, deckSize - Number(find && id !== 'reboot_crunch_time') - Number(takeBoth))
      assert.equal(
        target.zone,
        !find ? 'deck' : id === 'secure_and_protect' ? 'installed' : id === 'reboot_due_diligence' ? 'discard' : 'hand',
      )
      if (find && id === 'reboot_due_diligence') assert.equal(g.runner.credits, 0)
    }
  })

for (const site of ['rd', 'hq'])
  test('Secure and Protect installs on ' + site, () => {
    const g = fixture(),
      ice = add(g, 'ice_wall', 'deck')
    add(g, 'hedge_fund', 'deck')
    playOperation(g, 'secure_and_protect')
    answer(g, ice, site)
    assert.equal(ice.server, site)
    assert.equal(g.corp.credits, 29)
  })

for (const id of ['aggressive_negotiation', 'reboot_aggressive_negotiation'])
  test(id + ' searches after scoring', () => {
    const g = fixture(),
      agenda = install(g, 'offworld_office', 'new')
    const op = add(g, id)
    agenda.counters.advancement = 4
    start(g)
    move(g, a => a.kind === 'score' && a.card === agenda.uid)
    const expected = g.corp.deck.slice(0, id.startsWith('reboot') ? 2 : 1)
    move(g, a => a.kind === 'play' && a.card === op.uid)
    answer(g, ...expected)
    for (const p of expected) assert.equal(p.zone, 'hand')
  })

for (const [id, from, destination, count] of [
  ['heritage_committee', 'hand', 'deck', 1],
  ['hansei_review', 'hand', 'discard', 1],
  ['rework', 'hand', 'deck', 1],
  ['sprint', 'hand', 'deck', 2],
  ['peer_review', 'hand', 'hand', 1],
  ['archived_memories', 'discard', 'hand', 1],
  ['preemptive_action', 'discard', 'deck', 3],
] as const)
  test(id + ' keeps track of each selected copy through recovery', () => {
    const g = fixture(true),
      leave = add(g, 'offworld_office', from)
    const cards = Array.from({ length: count }, () => add(g, 'hedge_fund', from))
    playOperation(g, id)
    answer(g, ...cards)
    if (id === 'peer_review') {
      answer(g, 'decline')
      assert.equal(g.corp.credits, 33)
    }
    assert.equal(leave.zone, from)
    for (const p of cards) assert.equal(p.zone, destination)
    if (id === 'heritage_committee') assert.equal(g.corp.deck[0], cards[0])
  })

for (const id of ['simulation_reset', 'kakurenbo', 'distract_the_masses'])
  test(id + ' keeps optional HQ trashes separate from Archives selection', () => {
    const g = fixture(true)
    const trash = add(g, 'hedge_fund')
    const saved = add(g, 'ice_wall', 'discard')
    add(g, 'offworld_office', 'discard')
    const op = playOperation(g, id)
    const before = g.corp.hand.length
    answer(g, trash)
    assert.equal(g.project('corp').pickProgress?.picked.length, 1)
    answer(g, 'decline')
    assert.equal(g.corp.hand.length, before - 1)
    answer(g, id === 'simulation_reset' ? saved : 'decline')
    assert.ok(op.marks.removed)
    assert.equal(trash.zone, 'discard')
    assert.equal(saved.zone === 'discard', id !== 'simulation_reset')
  })

for (const id of ['corporate_hospitality', 'distract_the_masses'])
  test(id + ' recovers a specific card from Archives', () => {
    const g = fixture()
    const keep = add(g, 'ice_wall', 'discard'),
      target = add(g, 'ice_wall', 'discard')
    playOperation(g, id)
    const hand = id === 'corporate_hospitality'
    if (hand) answer(g, target)
    else {
      answer(g, 'decline')
      assert.ok(actions(g).some(a => a.card === target.uid))
      answer(g, target)
      assert.equal(g.project('corp').pickProgress?.picked.length, 1)
      answer(g, 'decline')
    }
    assert.equal(keep.zone, 'discard')
    assert.equal(target.zone, hand ? 'hand' : 'deck')
  })

for (const id of ['precognition', 'cultivate'])
  test(id + ' preserves the private R&D order across each pick', () => {
    const g = fixture(true)
    playOperation(g, id)
    const order = g.corp.deck.slice(0, 5)
    if (id === 'cultivate') {
      const [trash, take] = order.splice(0, 2)
      answer(g, trash, take)
      assert.equal(trash.zone, 'discard')
      assert.equal(take.zone, 'hand')
    }
    order.reverse()
    answer(g, ...order.slice(0, -1))
    assert.deepEqual(g.corp.deck.slice(0, order.length), order)
  })

test('Hasty Relocation returns the ordered private cards to R&D', () => {
  const g = fixture(true),
    trash = g.corp.deck[1],
    order = g.corp.hand.slice(0, 3)
  playOperation(g, 'hasty_relocation')
  answer(g, ...order)
  assert.equal(trash.zone, 'discard')
  assert.deepEqual(g.corp.deck.slice(0, 3), order)
})

test('Mise en Place can draw, recycle and reorder the resulting R&D', () => {
  const g = fixture(true),
    t = add(g, 'hedge_fund')
  playOperation(g, 'reboot_mise_en_place')
  answer(g, /Draw 1/, t, 'arrange')
  const [a, b, c] = g.corp.deck
  answer(g, b, c)
  assert.deepEqual(g.corp.deck.slice(0, 3), [b, c, a])
  assert.equal(t.zone, 'deck')
})

test('Rate Hike can take a free search at zero', () => {
  const g = fixture()
  playOperation(g, 'reboot_rate_hike')
  const t = g.corp.deck[3]
  answer(g, 0, 'yes')
  assert.ok(actions(g).some(a => a.card === t.uid))
  answer(g, t)
  assert.equal(t.zone, 'hand')
  assert.equal(g.corp.credits, 30)
})

for (const id of [
  'ultraviolet_clearance',
  'friends_in_high_places',
  'shipment_from_mirrormorph',
  'subcontract',
  'accelerated_diagnostics',
])
  test(id + ' can stop without using another card', () => {
    const g = fixture(true)
    g.runner.tags = 1
    const p = add(g, 'hedge_fund')
    const ice = add(g, 'ice_wall', 'discard')
    for (let i = 0; i < 4; i++) add(g, 'hedge_fund', 'deck')
    const op = playOperation(g, id)
    answer(g, 'decline')
    assert.ok(!g.installed('corp').length)
    assert.equal(p.zone, 'hand')
    assert.equal(ice.zone, 'discard')
    assert.equal(op.zone, 'discard')
    assert.equal(g.corp.credits, 30 - op.card.cost! + (id === 'ultraviolet_clearance' ? 10 : 0))
  })

for (const id of ['accelerated_diagnostics', 'consulting_visit', 'subcontract', 'sudden_commandment'])
  test(id + ' actually plays the selected Hedge Fund', () => {
    const g = fixture(true)
    const zone = id.startsWith('s') ? 'hand' : 'deck'
    g.runner.tags = 1
    const t = add(g, 'hedge_fund', zone)
    add(g, 'hedge_fund', 'deck')
    playOperation(g, id)
    const credits = g.corp.credits
    answer(g, t)
    assert.equal(g.corp.credits, credits + 4)
    assert.equal(t.zone, 'discard')
  })

for (const id of ['key_performance_indicators', 'red_level_clearance'])
  test(id + ' resolves both the economic and install modes', () => {
    for (const place of [true, false]) {
      const g = fixture()
      const target = add(g, 'ice_wall')
      add(g, 'rototurret')
      playOperation(g, id)
      const count = g.corp.hand.length
      if (id === 'key_performance_indicators') {
        if (place) {
          answer(g, 'install-ice-for-free')
          assert.equal(g.corp.hand.length, count)
          assert.ok(actions(g).some(a => a.card === target.uid))
          answer(g, target, 'hq', 'place-1-advancement-counter')
          assert.equal(target.counters.advancement, 1)
        } else {
          answer(g, 'gain-2-credits', 'draw-and-shuffle', target)
          assert.equal(target.zone, 'deck')
        }
      } else {
        answer(g, 'draw-2-cards')
        if (place) answer(g, 'install-a-non-agenda', target, 'hq')
        else answer(g, 'gain-2-credits')
        assert.equal(g.corp.hand.length, count + (place ? 1 : 2))
      }
      assert.equal(target.server === 'hq', place)
      assert.equal(g.corp.credits, place ? 29 : 31)
    }
  })

test('Red Level Clearance gains a click and two credits', () => {
  const g = fixture()
  playOperation(g, 'red_level_clearance')
  answer(g, 'gain-1-click', 'gain-2-credits')
  assert.equal(g.corp.clicks, 3)
  assert.equal(g.corp.credits, 31)
})

test('Fully Operational repeats once for a protected occupied remote', () => {
  const g = fixture()
  const asset = install(g, 'nico_campaign', 'new')
  install(g, 'ice_wall', asset.server)
  playOperation(g, 'fully_operational')
  const before = g.corp.hand.length
  answer(g, 'draw-2-cards', 'gain-2-credits')
  assert.equal(g.corp.hand.length, before + 2)
  assert.equal(g.corp.credits, 31)
})

test('Predictive Planogram lets Corp draw before gaining credits, or only draw', () => {
  for (const mode of ['gain', 'draw', 'gain-draw', 'draw-gain']) {
    const g = fixture()
    g.runner.tags = 1
    playOperation(g, 'predictive_planogram')
    const before = g.corp.hand.length
    answer(g, mode)
    assert.equal(g.corp.hand.length, before + (mode === 'gain' ? 0 : 3))
    assert.equal(g.corp.credits, mode === 'draw' ? 30 : 33)
  }
})
