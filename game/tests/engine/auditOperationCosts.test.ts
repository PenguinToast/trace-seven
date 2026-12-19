import test from 'node:test'
import assert from 'node:assert/strict'
import { add, exercise, fixture, install, live, pass, pick, scored } from '../rulings/corpRulingsHelpers.ts'

const doubles = [
  'celebrity_gift', 'invasion_of_privacy', 'shipment_from_sansan', 'interns', 'blue_level_clearance',
  'reclamation_order', 'corporate_shuffle', 'witness_tampering', 'mushin_no_shin', 'reuse',
  'shoot_the_moon', 'ad_blitz', 'consulting_visit', 'enforcing_loyalty', 'hatchet_job', 'liquidation',
  'boom', 'replanting', 'threat_level_alpha', 'priority_construction', 'hunter_seeker',
  'secure_and_protect', 'mitosis', 'distributed_tracing', 'pivot', 'corporate_hospitality', 'touch_ups',
  'realloc', 'retirement_plan', 'flood_the_market',
]
const triples = ['red_planet_couriers', 'success', 'ultraviolet_clearance', 'kakurenbo', 'mutually_assured_destruction']

for (const [cost, list] of [[1, doubles], [2, triples]] as const) {
  for (const id of list) {
    test(id + ' requires its full additional click cost even when played without a basic action', () => {
      const g = fixture()
      g.runner.tags = 2
      g.flags.lastSteal = 1
      for (let n = 0; n < 3; n++) add(g, 'sure_gamble')
      install(g, 'kati_jones')
      scored(g, 'hostile_takeover')
      live(g, 'ice_wall', 'rd')
      live(g, 'palisade', 'hq')
      add(g, 'ice_wall')
      add(g, 'ice_wall', 'discard')
      g.corp.credits = 20
      g.corp.clicks = cost - 1
      const op = add(g, id)
      exercise(g.play(op))
      assert.equal(op.zone, 'hand', id)
      assert.equal(g.corp.credits, 20, id)
      g.corp.clicks++
      exercise(g.play(op), pass)
      assert.notEqual(op.zone, 'hand', id)
      assert.equal(g.corp.clicks, 0, id)
    })
  }
}

test('Accelerated Diagnostics waives tag costs, keeping printed play restrictions and credit costs', () => {
  for (const rich of [false, true]) {
    const g = fixture()
    g.corp.credits = 10
    g.runner.credits = rich ? 6 : 5
    const jones = install(g, 'kati_jones')
    const remove = add(g, 'observe_and_destroy', 'deck')
    const burn = add(g, 'scorched_earth', 'deck')
    const score = add(g, 'backroom_machinations', 'deck')
    const diagnostics = add(g, 'accelerated_diagnostics')
    const expected = 10 - diagnostics.card.cost! - score.card.cost! - (rich ? 0 : remove.card.cost!)
    exercise(g.play(diagnostics), d => {
      assert.ok(!d.options.some(o => o.card === burn.uid))
      return pick(d, score, remove, jones)
    })
    assert.equal(g.runner.tags, 0)
    assert.equal(jones.zone, rich ? 'installed' : 'discard')
    assert.equal(burn.zone, 'discard')
    assert.equal(score.zone, 'scored')
    assert.equal(g.corp.credits, expected)
  }
})

test('Accelerated Diagnostics can pay X for IP Enforcement without removing X tags', () => {
  const g = fixture()
  g.corp.credits = 10
  g.runner.tags = 1
  const target = add(g, 'offworld_office')
  g.addToScore(target, 'runner')
  add(g, 'ice_wall', 'deck')
  add(g, 'ice_wall', 'deck')
  const ip = add(g, 'ip_enforcement', 'deck')
  const diagnostics = add(g, 'accelerated_diagnostics')
  exercise(g.play(diagnostics), d => d.prompt?.includes('how many') ? 2 : pick(d, ip, target))
  assert.equal(g.corp.credits, 10 - diagnostics.card.cost! - 2)
  assert.equal(g.runner.tags, 1)
  assert.equal(target.zone, 'installed')
  assert.equal(target.counters.advancement, 1)
})

test('With no forfeiture via Accelerated Diagnostics, Sacrifice removes zero publicity and Success advances zero times', () => {
  const g = fixture()
  g.corp.credits = 20
  g.corp.badPub = 3
  const goal = scored(g, 'hostile_takeover')
  const wall = install(g, 'ice_wall', 'hq')
  add(g, 'ice_wall', 'deck')
  const success = add(g, 'success', 'deck')
  const sacrifice = add(g, 'sacrifice', 'deck')
  const diagnostics = add(g, 'accelerated_diagnostics')
  const expected = 20 - diagnostics.card.cost! - sacrifice.card.cost! - success.card.cost!
  exercise(g.play(diagnostics), d => pick(d, success, sacrifice, wall))
  assert.equal(g.corp.credits, expected)
  assert.equal(g.corp.badPub, 3)
  assert.equal(goal.zone, 'scored')
  assert.ok(!wall.counters.advancement)
})

test('With Accelerated Diagnostics, 24/7 resolves the single scored agenda again and leaves it scored', () => {
  const g = fixture()
  const takeover = scored(g, 'hostile_takeover')
  add(g, 'ice_wall', 'deck')
  add(g, 'ice_wall', 'deck')
  const op = add(g, '24_7_news_cycle', 'deck')
  const diagnostics = add(g, 'accelerated_diagnostics')
  const expected = g.corp.credits + 7 - op.card.cost! - diagnostics.card.cost!
  const badPub = g.corp.badPub
  exercise(g.play(diagnostics), d => pick(d, op, takeover))
  assert.equal(takeover.zone, 'scored')
  assert.equal(g.corp.credits, expected)
  assert.equal(g.corp.badPub, badPub + 1)
})

test('Ad Blitz cannot install an advertisement it cannot afford to rez', () => {
  const g = fixture()
  g.corp.clicks = 3
  const expensive = add(g, 'adonis_campaign', 'discard')
  const cheap = add(g, 'pad_campaign')
  g.corp.credits = 2 + cheap.card.cost!
  exercise(g.play(add(g, 'ad_blitz')), d => {
    assert.ok(!d.options.some(o => o.card === expensive.uid))
    return d.prompt?.includes('how many') ? 2 : pick(d, cheap, /New remote/)
  })
  assert.equal(g.corp.credits, 0)
  assert.equal(expensive.zone, 'discard')
  assert.ok(cheap.rezzed)
})

for (const id of ['hard_hitting_news', 'stock_buy_back', 'preemptive_action', 'friends_in_high_places',
  'violet_level_clearance', 'psychokinesis', 'mca_informant', 'ipo', 'complete_image', 'big_deal',
  'oppo_research', 'active_policing', 'bring_them_home']) {
  test(id + ' ends the action phase even when hosted or removed from the game', () => {
    const g = fixture()
    const connection = install(g, 'kati_jones')
    install(g, 'project_atlas', 'new')
    g.addToScore(add(g, 'priority_requisition'), 'runner')
    g.runner.points = 3
    g.corp.credits = 30
    g.corp.clicks = 3
    g.flags.lastRuns = g.flags.lastSuccess = g.flags.lastSteal = 1
    const op = add(g, id)
    exercise(g.play(op), pass)
    assert.equal(g.flags.terminal, 1, id)
    assert.equal(g.corp.clicks, 0, id)
    if (id === 'mca_informant') assert.equal(op.host, connection)
    if (id === 'preemptive_action') assert.ok(op.marks.removed)
  })
}
