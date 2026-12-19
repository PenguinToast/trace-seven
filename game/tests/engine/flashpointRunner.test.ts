import test from 'node:test'
import assert from 'node:assert/strict'
import type { Decision } from '../../engine/api.ts'
import { add, activate, exercise, fixture, identity, install, pass, pick, use } from '../rulings/corpRulingsHelpers.ts'

function runner() {
  const g = fixture()
  g.serial = 7
  g.active = 'runner'
  g.runner.credits = 30
  g.runner.clicks = 4
  g.runner.hand = []
  g.corp.hand = []
  g.corp.deck = []
  for (let i = 0; i < 10; i++) add(g, 'hedge_fund', 'deck')
  identity(g, 'iain_stirling_retired_spook')
  return g
}
const yes = (d: Decision) => (d.options.some(o => o.answer) ? d.options.findIndex(o => o.answer) : pass(d))
import { registry } from '../../engine/api.ts'
import { run } from '../rulings/corpRulingsHelpers.ts'
import { canRez } from '../../engine/rez.ts'
import { purge } from '../../engine/purge.ts'

test('System Outage charges once per draw after the first and is replaced by an interdiction', () => {
  const g = runner()
  const asset = install(g, 'pad_campaign', 'new')
  const credits = g.corp.credits
  exercise(g.play(add(g, 'system_outage')))
  exercise(g.draw('corp', 2))
  exercise(g.draw('corp', 2))
  assert.equal(g.corp.credits, credits - 1)
  exercise(g.play(add(g, 'interdiction')))
  assert.equal(canRez(g, asset), false)
  g.active = 'corp'
  assert.equal(canRez(g, asset), true)
})
test('Null weakens ice for the run, while Sifr zeroes it for this encounter and reduces hand size', () => {
  const g = runner()
  identity(g, 'null_whistleblower')
  const t = install(g, 'wall_of_thorns', 'rd')
  activate(g, t)
  run(g).ice = t
  const before = g.strength(t),
    card = add(g, 'sure_gamble')
  exercise(g.emit('encounter', t), d => pick(d, card))
  assert.equal(g.strength(t), before - 2)
  install(g, 'sifr')
  exercise(g.emit('encounter', t), yes)
  assert.equal(g.strength(t), 0)
  g.run = undefined
  assert.equal(g.strength(t), before)
  assert.equal(g.handSize('runner'), 4)
})
test('GPI Net Tap exposes approaching ice and can pay to jack out', () => {
  const g = runner()
  const tap = install(g, 'gpi_net_tap')
  install(g, 'ice_wall', 'rd')
  exercise(g.makeRun('rd'), yes)
  assert.equal(tap.zone, 'discard')
  assert.ok(!g.flags.success)
})
test('Hernando adds one credit per subroutine when the Corp has ten credits', () => {
  const g = runner()
  install(g, 'hernando_cortez')
  const t = install(g, 'ice_wall', 'rd')
  g.corp.credits = 10
  exercise(g.rez(t))
  assert.equal(g.corp.credits, 8)
})
test('Smoke spends a recurring credit and triggers Net Mercur, then Mirror replaces the spent credit', () => {
  const g = runner()
  const id = identity(g, 'ele_smoke_scovak_cynosure_of_the_net')
  install(g, 'mirror')
  const net = install(g, 'net_mercur'),
    b = install(g, 'corroder')
  id.counters.credit = 1
  run(g)
  exercise(g.fund('runner', 1, { purpose: 'stealth', target: b }), pass)
  exercise(g.payments.settle(g), pass)
  assert.equal(net.counters.credit, 1)
  exercise(g.emit('success'), d => pick(d, id))
  assert.equal(id.counters.credit, 1)
})
test('Another Paycheck gives credits on failed trace; Aaron pays to remove a tag and draw', () => {
  const g = runner()
  g.addToScore(add(g, 'project_atlas'), 'corp')
  const a = install(g, 'aaron_marron')
  exercise(g.play(add(g, 'another_day_another_paycheck')))
  const credits = g.runner.credits
  exercise(g.access(add(g, 'hostile_takeover')), pass)
  assert.equal(g.runner.credits, credits + 3)
  assert.equal(a.counters.power, 2)
  g.runner.tags = 1
  use(g, a)
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.hand.length, 1)
})
test('Deuces Wild exposes ice then runs and chooses another mode', () => {
  const g = runner()
  install(g, 'ice_wall', 'rd')
  exercise(g.play(add(g, 'deuces_wild')), d => pick(d, /Expose/, /Draw 2/, 'HQ'))
  assert.equal(g.flags.success, 1)
  assert.equal(g.runner.hand.length, 2)
})
test('Injection Attack boosts the chosen breaker. Khan installs a second after the first pass and the Gauntlet adds an HQ access', () => {
  const g = runner()
  identity(g, 'khan_savvy_skiptracer')
  const w = install(g, 'ice_wall', 'hq')
  activate(g, w)
  const b = install(g, 'corroder')
  install(g, 'the_gauntlet')
  const t = add(g, 'mimic')
  add(g, 'hostile_takeover')
  add(g, 'hostile_takeover')
  exercise(g.play(add(g, 'injection_attack')), d =>
    d.options.some(o => o.label.includes('Fully break'))
      ? pick(d, /Fully break/)
      : d.phase === 'choice'
        ? pick(d, t, b, 'HQ')
        : pass(d),
  )
  assert.equal(t.zone, 'installed')
  assert.equal(g.runner.scored.length, 2)
})
test('Credit Crash trashes an operation when the Corp declines to pay', () => {
  const g = runner(),
    t = add(g, 'hedge_fund')
  exercise(g.play(add(g, 'credit_crash')), pass)
  assert.equal(t.zone, 'discard')
})
test('Two R&D runs from Data Breach pay Temüjin twice but Obelus draws just once', () => {
  const g = runner()
  install(g, 'obelus')
  const t = add(g, 'temujin_contract')
  exercise(g.install(t), d => pick(d, 'R&D'))
  exercise(g.play(add(g, 'data_breach')), yes)
  assert.equal(g.flags.success, 2)
  assert.equal(t.counters.credit, 12)
  assert.equal(g.runner.hand.length, 1)
})
test('NRDB 81 · Algo Trading checks its balance when interest resolves, before or after a deposit', () => {
  for (const first of ['fundDeposit', 'fundInterest']) {
    const g = runner()
    const t = install(g, 'algo_trading')
    exercise(g.emit('turnStart'), () => 3)
    assert.equal(t.counters.credit, 3)
    exercise(g.emit('turnStart'), d => {
      const i = d.options.findIndex(o => o.trigger === first)
      return i >= 0 ? i : 3
    })
    const interest = first === 'fundDeposit' ? 2 : 0
    assert.equal(t.counters.credit, 6 + interest)
    assert.equal(g.runner.credits, 24)
    use(g, t)
    assert.equal(g.runner.credits, 30 + interest)
    assert.equal(t.zone, 'discard')
  }
})
test('Beth grants an extra click at fifteen Corp credits', () => {
  const g = runner()
  install(g, 'beth_kilrain_chang')
  g.corp.credits = 15
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.clicks, 5)
})
test('NRDB 90 104 977 · Omar reaches Archives but redirects the success to R&D, where Top Hat selects position three', () => {
  const g = runner()
  const id = identity(g, 'omar_keung_conspiracy_theorist')
  install(g, 'top_hat')
  const a = add(g, 'hostile_takeover', 'deck')
  add(g, 'hedge_fund', 'deck')
  add(g, 'hedge_fund', 'deck')
  const skunkworks = install(g, 'manegarm_skunkworks', 'rd')
  activate(g, skunkworks)
  use(g, id, d => {
    if (d.options.some(o => o.label === 'Position 3')) {
      assert.ok(d.options.every(o => !o.card && !o.label.includes(a.card.title)))
    }
    if (d.options.some(o => o.label === 'R&D')) assert.equal(g.run?.server, 'archives')
    assert.ok(!d.options.some(o => o.label.includes('2 clicks')))
    return pick(d, 'R&D', 'Position 3')
  })
  assert.equal(g.flags['success:rd'], 1)
  assert.ok(g.runner.scored.includes(a))
})
test('En Passant targets only unrezzed ice passed during the last run', () => {
  const g = runner()
  const a = install(g, 'ice_wall', 'rd'),
    b = install(g, 'ice_wall', 'hq')
  const p = add(g, 'en_passant')
  exercise(g.makeRun('rd'), pass)
  exercise(g.makeRun('hq'), pass)
  exercise(g.play(p))
  assert.equal(b.zone, 'discard')
  assert.equal(a.zone, 'installed')
})
test('Frantic Coding installs a discounted program and trashes the rest before Blockade Runner cycles the grip', () => {
  const g = runner(),
    b = add(g, 'corroder', 'deck')
  const n = g.runner.deck.length
  exercise(g.play(add(g, 'frantic_coding')), d => pick(d, b))
  assert.equal(b.zone, 'installed')
  assert.equal(g.runner.deck.length, n - 10)
  const r = install(g, 'blockade_runner')
  use(g, r)
  assert.equal(g.runner.hand.length, 2)
})
test('Citadel traces at turn end, On the Lam stops three tags and Misdirection clears the remainder', () => {
  const g = runner()
  identity(g, 'sunny_lebeau_security_specialist')
  const safe = install(g, 'citadel_sanctuary')
  g.runner.tags = 1
  exercise(g.emit('turnEnd'), pass)
  assert.equal(g.runner.tags, 0)
  exercise(g.play(add(g, 'on_the_lam')), d => pick(d, safe))
  exercise(g.tag(5), () => 3)
  assert.equal(g.runner.tags, 2)
  use(g, install(g, 'misdirection'), () => 2)
  assert.equal(g.runner.tags, 0)
})
test('Cold Read requires an unpreventable program trash. Reaver draws and First Responders can pay for Corp damage', () => {
  const g = runner()
  const b = install(g, 'corroder')
  install(g, 'reaver')
  install(g, 'sacrificial_construct')
  const a = install(g, 'first_responders')
  const w = install(g, 'ice_wall', 'hq')
  activate(g, w)
  exercise(g.play(add(g, 'cold_read')), d =>
    d.options.some(o => o.label.includes('Fully break')) ? pick(d, /Fully break/) : pass(d),
  )
  assert.equal(b.zone, 'discard')
  assert.equal(g.runner.hand.length, 1)
  exercise(g.damage(1, 'net', w))
  use(g, a)
  assert.equal(g.runner.hand.length, 1)
})
test('Tracker suppresses the first resolving subroutine; Equivocation reveals and draws the top card before breach', () => {
  const g = runner()
  const r = install(g, 'tracker')
  exercise(g.emit('turnStart'), d => pick(d, 'R&D'))
  install(g, 'equivocation')
  const w = install(g, 'ice_wall', 'rd')
  activate(g, w)
  const t = g.corp.deck[0]
  use(g, r, yes)
  assert.equal(g.flags['success:rd'], 1)
  assert.equal(t.zone, 'hand')
})
test('Peace forbids running, Encore queues an extra turn and Tapwrm pays in full fives until purge', () => {
  const g = runner()
  exercise(g.play(add(g, 'peace_in_our_time')))
  assert.equal(g.flags.noMoreRuns, 1)
  const h = runner()
  for (const s of ['rd', 'hq', 'archives']) exercise(h.makeRun(s), pass)
  const p = add(h, 'encore')
  exercise(h.play(p))
  assert.ok(p.marks.removed)
  assert.equal(h.flags.additionalRunnerTurns, 1)
  const t = install(h, 'tapwrm')
  h.corp.credits = 14
  const credits = h.runner.credits
  exercise(h.emit('turnStart'))
  assert.equal(h.runner.credits, credits + 2)
  exercise(purge(h))
  assert.equal(t.zone, 'discard')
})
test('Rumor Mill blanks unique non-region assets and Government Investigations removes the secret bid of two', () => {
  const g = runner(),
    a = install(g, 'jackson_howard', 'new')
  activate(g, a)
  exercise(g.play(add(g, 'rumor_mill')))
  assert.deepEqual(g.abilitiesOf(a), {})
  exercise(g.play(add(g, 'government_investigations')))
  const step = registry.rigged_results.play!(g, add(g, 'rigged_results')).next()
  assert.ok(!step.done)
  assert.equal(step.value.options.length, 2)
})
