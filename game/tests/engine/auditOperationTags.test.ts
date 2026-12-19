import test from 'node:test'
import assert from 'node:assert/strict'
import { add, exercise, fixture, install, pick } from '../rulings/corpRulingsHelpers.ts'

function informer() {
  const g = fixture()
  install(g, 'kati_jones')
  exercise(g.play(add(g, 'mca_informant')))
  g.corp.clicks = 3
  g.corp.credits = 20
  return g
}

test('Shipment and Psychographics count the added tag on a connection, and Mindscaping counts it as damage', () => {
  const g = informer()
  const wall = install(g, 'ice_wall', 'rd')
  g.runner.tags = 1
  exercise(g.play(add(g, 'shipment_from_vladisibirsk')), d => pick(d, wall))
  assert.equal(wall.counters.advancement, 4)
  exercise(g.play(add(g, 'psychographics')), d => d.prompt?.includes('many') ? d.options.length - 1 : pick(d, wall))
  assert.equal(wall.counters.advancement, 6)
  const grip = g.runner.hand.length
  exercise(g.play(add(g, 'mindscaping')), d => pick(d, /Deal 2 net damage/))
  assert.equal(g.runner.hand.length, grip - 2)
  assert.equal(g.runner.tags, 1)
})

test('An additional tag cannot be removed to fund a Corp operation or an advancement from Greasing the Palm', () => {
  const g = informer()
  install(g, 'ice_wall', 'hq')
  for (const id of ['backroom_machinations', 'unleash', 'end_of_the_line']) {
    const op = add(g, id)
    exercise(g.play(op))
    assert.equal(op.zone, 'hand', id)
    g.runner.tags = 1
    assert.ok(g.canPlay(op), id)
    g.runner.tags = 0
  }
  const a = add(g, 'project_atlas')
  exercise(g.play(add(g, 'greasing_the_palm')), d => pick(d, a, 'Yes'))
  assert.equal(a.zone, 'installed')
  assert.equal(a.counters.advancement ?? 0, 0)
})

test('IP Enforcement spends only tag counters but checks tagged status after payment, including Paparazzi', () => {
  for (const source of ['mca', 'paparazzi', 'neither']) {
    const g = source === 'mca' ? informer() : fixture()
    if (source === 'paparazzi') install(g, 'paparazzi')
    const stolen = add(g, 'hostile_takeover')
    g.addToScore(stolen, 'runner')
    g.runner.tags = 1
    exercise(g.play(add(g, 'ip_enforcement')), d =>
      d.prompt?.startsWith('Pay X') ? d.options.length - 1 : pick(d, stolen))
    assert.equal(g.runner.tags, 0)
    assert.equal(stolen.zone, 'installed')
    assert.equal(stolen.counters.advancement ?? 0, source === 'neither' ? 0 : 1)
  }
})

test('Tag-gated operations cannot target an untagged Runner even with legal cards in play', () => {
  for (const id of ['closed_accounts', 'scorched_earth', 'big_brother', 'freelancer', 'bad_times',
    'the_all_seeing_i', 'exchange_of_information', 'subcontract', 'self_growth_program', 'market_forces',
    'high_profile_target', 'retribution', 'trust_operation', 'hypoxia', 'bigger_picture']) {
    const g = fixture()
    g.corp.credits = 20
    g.corp.clicks = 3
    install(g, 'kati_jones')
    install(g, 'cleaver')
    g.addToScore(add(g, 'hostile_takeover'))
    g.addToScore(add(g, 'project_atlas'), 'runner')
    const op = add(g, id)
    exercise(g.play(op))
    assert.equal(op.zone, 'hand', id)
    assert.equal(g.corp.credits, 20, id)
    install(g, 'paparazzi')
    assert.ok(g.canPlay(op), id)
  }
})

test('One tag is insufficient for Traffic Accident, BOOM! or Shipment from Vladisibirsk', () => {
  for (const id of ['traffic_accident', 'boom', 'shipment_from_vladisibirsk']) {
    const g = fixture()
    g.corp.clicks = 3
    g.corp.credits = 20
    const wall = install(g, 'ice_wall', 'rd')
    for (let n = 0; n < 3; n++) add(g, 'sure_gamble')
    const grip = g.runner.hand.length
    const op = add(g, id)
    g.runner.tags = 1
    exercise(g.play(op))
    assert.equal(op.zone, 'hand')
    g.runner.tags++
    exercise(g.play(op), d => pick(d, wall))
    assert.equal(g.runner.hand.length, grip - (id === 'boom' ? 7 : id === 'traffic_accident' ? 2 : 0))
    if (id === 'shipment_from_vladisibirsk') assert.equal(wall.counters.advancement, 4)
  }
})
