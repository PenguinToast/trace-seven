import test from 'node:test'
import assert from 'node:assert/strict'
import { add, exercise, fixture, install, live, pass, pick } from '../rulings/corpRulingsHelpers.ts'

test('The Corp can choose both resource gains on Red Level Clearance or gain and advance with KPI', () => {
  const g = fixture()
  const wall = install(g, 'ice_wall', 'hq')
  const clicks = g.corp.clicks
  const credits = g.corp.credits
  const red = add(g, 'red_level_clearance')
  exercise(g.play(red), d => pick(d, /Gain 1 click/, /Gain 2/))
  assert.equal(g.corp.clicks, clicks + 1)
  assert.equal(g.corp.credits, credits + 2 - red.card.cost!)
  const kpi = add(g, 'key_performance_indicators')
  exercise(g.play(kpi), d => pick(d, /Gain 2/, /Place 1 advancement/, wall))
  assert.equal(g.corp.credits, credits + 4 - red.card.cost! - kpi.card.cost!)
  assert.equal(wall.counters.advancement, 1)
})

test('Fully Operational can repeat the gain, but counts neither undefended roots nor empty defended remotes', () => {
  const g = fixture()
  const full = install(g, 'hostile_takeover', 'new')
  install(g, 'ice_wall', full.server)
  install(g, 'pad_campaign', 'new')
  install(g, 'ice_wall', 'new')
  const credits = g.corp.credits
  const hand = g.corp.hand.length
  const op = add(g, 'fully_operational')
  exercise(g.play(op), d => pick(d, /Gain 2/))
  assert.equal(g.corp.hand.length, hand)
  assert.equal(g.corp.credits, credits + 4 - op.card.cost!)
})

test('Scapegoat lets the Runner preserve bad publicity but the Corp selects the card for the stack', () => {
  const g = fixture()
  const chosen = install(g, 'kati_jones')
  const safe = install(g, 'cleaver')
  const uid = chosen.uid
  g.corp.badPub = 2
  exercise(g.play(add(g, 'scapegoat')), d => d.side === 'runner' ? pick(d, /shuffle/i) : pick(d, chosen))
  assert.equal(g.corp.badPub, 2)
  assert.equal(chosen.zone, 'deck')
  assert.notEqual(chosen.uid, uid)
  assert.equal(safe.zone, 'installed')
})

test('Taking the income from Reverse Infection leaves virus counters and the stack untouched', () => {
  const g = fixture()
  const consume = install(g, 'consume')
  consume.counters.virus = 5
  const deck = g.runner.deck.length
  const credits = g.corp.credits
  const op = add(g, 'reverse_infection')
  exercise(g.play(op), d => pick(d, /Gain 2/))
  assert.equal(g.corp.credits, credits + 2 - op.card.cost!)
  assert.equal(consume.counters.virus, 5)
  assert.equal(g.runner.deck.length, deck)
})

test('Matching Cerebral Cast bids avoid both consequences. Different bids also let the Runner choose core damage', () => {
  for (const equal of [true, false]) {
    const g = fixture()
    g.flags.lastSuccess = 1
    const op = add(g, 'cerebral_cast')
    exercise(g.play(op), d => d.psiBid ? d.side === 'runner' || equal ? 1 : 0 : pick(d, /damage/i))
    assert.equal(g.runner.credits, 4)
    assert.equal(g.corp.credits, 5 - op.card.cost! - (equal ? 1 : 0))
    assert.equal(g.runner.tags, 0)
    assert.equal(g.runner.core, equal ? 0 : 1)
  }
})

test('Paying eight for Public Trail avoids a tag. Threat Level Alpha gives the untagged Runner their first tag', () => {
  const g = fixture()
  g.corp.clicks = 3
  g.corp.credits = 15
  g.flags.lastSuccess = 1
  g.runner.credits = 8
  exercise(g.play(add(g, 'public_trail')), d => pick(d, 'Yes', /Pay 8/))
  assert.equal(g.runner.credits, 0)
  assert.equal(g.runner.tags, 0)
  exercise(g.play(add(g, 'threat_level_alpha')))
  assert.equal(g.runner.tags, 1)
})

test('The Runner can lose a connection to Snatch and Grab instead of taking a tag', () => {
  const g = fixture()
  const res = install(g, 'kati_jones')
  const safe = install(g, 'daily_casts')
  g.runner.credits = 0
  exercise(g.play(add(g, 'snatch_and_grab')), pass)
  assert.equal(g.runner.tags, 0)
  assert.equal(res.zone, 'discard')
  assert.equal(safe.zone, 'installed')
})

test('Trashing a grip card to O₂ Shortage denies both clicks. With an empty grip the Corp gains both', () => {
  const g = fixture()
  g.corp.credits = 15
  const grip = g.runner.hand.length
  const clicks = g.corp.clicks
  exercise(g.play(add(g, 'o_shortage')), d => pick(d, 'Yes'))
  assert.equal(g.runner.hand.length, grip - 1)
  assert.equal(g.corp.clicks, clicks)
  for (const t of [...g.runner.hand]) g.move(t, 'discard')
  exercise(g.play(add(g, 'o_shortage')))
  assert.equal(g.corp.clicks, clicks + 2)
})

test('Kill Switch reveals an agenda in R&D even if the Runner cannot steal it and evades the trace', () => {
  const g = fixture()
  g.corp.credits = 10
  const k = add(g, 'kill_switch')
  exercise(g.play(k))
  const agenda = add(g, 'napd_contract', 'deck')
  g.runner.credits = 3
  exercise(g.access(agenda), d => d.side === 'runner' && d.options.length === 4 ? 3 : pass(d))
  assert.equal(g.runner.core, 0)
  assert.equal(g.runner.credits, 0)
  assert.equal(agenda.zone, 'deck')
  assert.ok(g.project('corp').log.some(line => line.includes('NAPD Contract')))
  assert.equal(k.zone, 'other')
})

test('Lockdowns block one another until the beginning of the next Corp turn', () => {
  const names = ['next_activation_command', 'hyoubu_precog_manifold', 'sync_rerouting', 'argus_crackdown', 'napd_cordon']
  for (const [i, name] of names.entries()) {
    const g = fixture()
    live(g, 'ice_wall', 'rd')
    const current = add(g, name)
    const next = add(g, names[(i + 1) % names.length])
    g.corp.credits = 20
    exercise(g.play(current))
    g.active = 'runner'
    exercise(g.beginTurn('runner', g.runner), pass)
    exercise(g.play(next))
    assert.equal(current.zone, 'other', name)
    assert.equal(next.zone, 'hand', name)
    g.active = 'corp'
    exercise(g.beginTurn('corp', g.corp), pass)
    assert.equal(current.zone, 'discard', name)
    exercise(g.play(next))
    assert.equal(next.zone, 'other', name)
  }
})

for (const id of ['enhanced_login_protocol', 'cerebral_static', 'targeted_marketing', 'paywall_implementation',
  'lag_time', 'manhunt', 'housekeeping', 'predictive_algorithm', 'defective_brainchips', 'media_blitz',
  'surveillance_sweep', 'clones_are_not_people', 'service_outage', 'door_to_door', 'scarcity_of_resources',
  'enforced_curfew', 'rolling_brownout', 'death_and_taxes', 'kill_switch']) {
  test(id + ' expires on agenda theft and current replacement', () => {
    const g = fixture()
    g.corp.credits = 20
    g.runner.credits = 10
    const first = add(g, id)
    exercise(g.play(first))
    assert.equal(first.zone, 'other', id)
    const next = add(g, id)
    exercise(g.play(next))
    assert.equal(first.zone, 'discard', id)
    assert.equal(next.zone, 'other', id)
    const agenda = add(g, 'hostile_takeover', 'deck')
    exercise(g.access(agenda), d => pick(d, /Steal/i, 'Yes'))
    assert.ok(g.runner.scored.includes(agenda), id)
    assert.equal(next.zone, 'discard', id)
  })
}

test('Matching Voter Intimidation bids leave resources installed', () => {
  const g = fixture()
  g.addToScore(add(g, 'hostile_takeover'), 'runner')
  const target = install(g, 'kati_jones')
  const op = add(g, 'voter_intimidation')
  const credits = g.runner.credits
  exercise(g.play(op), d => d.psiBid ? 1 : pick(d, target))
  assert.equal(g.runner.credits, credits - 1)
  assert.equal(target.zone, 'installed')
  assert.equal(op.zone, 'discard')
})

test('Below threat, Business as Usual removes all viruses on one card or advances two distinct cards', () => {
  const g = fixture()
  const ice = install(g, 'ice_wall', 'hq')
  const second = install(g, 'ice_wall', 'rd')
  const virus = install(g, 'consume')
  ice.counters.virus = 1
  virus.counters.virus = 3
  exercise(g.play(add(g, 'business_as_usual')), d => pick(d, /Remove/i, virus))
  assert.equal(ice.counters.advancement ?? 0, 0)
  assert.equal(ice.counters.virus, 1)
  assert.equal(virus.counters.virus ?? 0, 0)
  exercise(g.play(add(g, 'business_as_usual')), d => pick(d, /advancement/i, ice, second))
  assert.equal(ice.counters.advancement, 1)
  assert.equal(second.counters.advancement, 1)
  assert.equal(ice.counters.virus, 1)
})

test('Pivot can search for an agenda and then install a different card from HQ only at threat three', () => {
  for (const points of [2, 3]) {
    const g = fixture()
    const target = add(g, 'hostile_takeover', 'deck')
    const other = add(g, 'ice_wall')
    g.runner.extraPoints = g.runner.points = points
    g.corp.clicks = 3
    exercise(g.play(add(g, 'pivot')), d => pick(d, other, target, 'HQ'))
    assert.equal(target.zone, 'hand')
    assert.equal(other.zone, points === 3 ? 'installed' : 'hand')
  }
})

test('Mindscaping pays its income, draws two and can return an earlier HQ card instead of either draw', () => {
  const g = fixture()
  const before = g.corp.credits
  const top = g.corp.deck.slice(0, 2)
  const old = g.corp.hand[0]
  const op = add(g, 'mindscaping')
  exercise(g.play(op), d => pick(d, /Gain 4/, old))
  assert.equal(g.corp.credits, before + 4 - op.card.cost!)
  assert.equal(g.corp.deck[0], old)
  assert.ok(top.every(t => g.corp.hand.includes(t)))
})

test('Biased Reporting never pays the Runner for a prevented trash', () => {
  for (const [second, legacy] of [[false, false], [true, false], [true, true]]) {
    const g = fixture()
    if (legacy) Object.assign(g, { cardPoolVersion: 4 })
    const guard = install(g, 'sacrificial_construct')
    const safe = install(g, 'cleaver')
    const surrendered = second ? install(g, 'consume') : undefined
    const runner = g.runner.credits
    const corp = g.corp.credits
    const op = add(g, 'biased_reporting')
    exercise(g.play(op), d => pick(d, 'Program', safe, surrendered ?? safe, /Done|Decline|Stop/))
    assert.equal(guard.zone, 'discard')
    assert.equal(safe.zone, 'installed')
    if (surrendered) assert.equal(surrendered.zone, 'discard')
    assert.equal(g.corp.credits, corp - op.card.cost! + 2)
    assert.equal(g.runner.credits, runner + Number(second) + Number(legacy))
  }
})
