import assert from 'node:assert/strict'
import test from 'node:test'
import { printedBreak } from '../../engine/breakRequirements.ts'
import { movementOptions, runCosts } from '../../engine/run.ts'
import { registry } from '../../engine/api.ts'
import { Match } from '../../engine.ts'
import { decks } from '../../catalog.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { add, agenda, exercise, fixture, identity, install, live, pass, pick, run, start, step, use } from '../rulings/corpRulingsHelpers.ts'

test('A current lasts across Corp scores, but expires on replacement or a Runner steal', () => {
  const g = fixture()
  const runner = identity(g, 'chaos_theory_wunderkind')
  const staticCard = add(g, 'cerebral_static')
  exercise(g.play(staticCard))
  assert.ok(!g.activeCards().includes(runner))
  assert.equal(g.project('runner').runner.identity.suppressed?.source, 'cerebral_static')
  exercise(g.score(agenda(g, 'hostile_takeover')))
  assert.ok(!g.activeCards().includes(runner))
  const lag = add(g, 'lag_time')
  const ice = live(g, 'ice_wall', 'rd')
  exercise(g.play(lag))
  assert.ok(g.activeCards().includes(runner))
  assert.equal(g.strength(ice), 2)
  exercise(g.access(add(g, 'hostile_takeover')))
  assert.equal(lag.zone, 'discard')
  assert.equal(g.strength(ice), 1)
})

test('Enhanced Login taxes only basic runs; Crisium still allows a breach without success income', () => {
  const corp = decks['starter-corp']
  const g = new Match('login', { ...corp, cards: { ...corp.cards, enhanced_login_protocol: 1 } }, decks['starter-runner'])
  exercise(g.play(add(g, 'enhanced_login_protocol')))
  assert.equal(runCosts(g, 'rd', undefined, true).clicks, 1)
  assert.equal(runCosts(g, 'rd').clicks, 0)
  g.runner.clicks = 4
  exercise(g.makeRun('archives'), pass)
  assert.equal(runCosts(g, 'rd', undefined, true).clicks, 0)
  exercise(g.play(add(g, 'paywall_implementation')))
  live(g, 'crisium_grid', 'rd')
  const start = g.corp.credits
  const prize = add(g, 'hostile_takeover', 'deck')
  exercise(g.makeRun('rd'), pass)
  assert.equal(prize.zone, 'scored')
  assert.equal(g.corp.credits, start)
})

test('Targeted Marketing rewards every copy and replacement by Manhunt changes the success effect', () => {
  const g = fixture()
  exercise(g.play(add(g, 'targeted_marketing')), d => pick(d, 'Sure Gamble'))
  exercise(g.play(add(g, 'sure_gamble')))
  assert.equal(g.corp.credits, 15)
  exercise(g.play(add(g, 'manhunt')))
  g.flags.success = 1
  exercise(g.emit('success'))
  assert.equal(g.runner.tags, 1)
  g.flags.success = 2
  exercise(g.emit('success'))
  assert.equal(g.runner.tags, 1)
})

test('Mutate reveals until ice and replaces its chosen rezzed ice at the same position', () => {
  const g = fixture()
  const inner = live(g, 'ice_wall', 'rd')
  const outer = live(g, 'ice_wall', 'rd')
  const target = add(g, 'viktor_1_0', 'deck')
  add(g, 'hedge_fund', 'deck')
  exercise(g.play(add(g, 'mutate')), d => pick(d, inner, 'Decline'))
  assert.equal(inner.zone, 'discard')
  assert.ok(target.rezzed)
  assert.deepEqual(g.servers.find(s => s.id === 'rd')!.ice, [target, outer])
})

test('Turtlebacks pays for each new server, but Near-Earth Hub draws only for the first', () => {
  const g = fixture()
  identity(g, 'near_earth_hub_broadcast_center')
  const n = g.corp.hand.length
  const turtle = live(g, 'turtlebacks')
  assert.equal(g.corp.hand.length, n + 1)
  install(g, 'ice_wall', turtle.server)
  const start = g.corp.credits
  install(g, 'ice_wall', 'new')
  install(g, 'ice_wall', 'new')
  assert.equal(g.corp.credits, start + 2)
  assert.equal(g.corp.hand.length, n + 1)
})

test('Toybox rezzes ice for free, and Foundry retrieves only the first rezzed ice this turn', () => {
  const g = fixture()
  identity(g, 'the_foundry_refining_the_process')
  const toy = live(g, 'elizas_toybox')
  const ice = install(g, 'ice_wall', 'rd')
  const copy = add(g, 'ice_wall', 'deck')
  const another = add(g, 'ice_wall', 'deck')
  g.corp.clicks = 3
  g.corp.credits = 0
  use(g, toy, d => pick(d, ice, 'Yes', copy))
  assert.equal(copy.zone, 'hand')
  exercise(g.install(copy, 'hq'))
  exercise(g.rez(copy, Infinity))
  assert.equal(another.zone, 'deck')
  assert.equal(g.corp.credits, 0)
})

test('Midway charges per activation and Will-o’-the-Wisp sinks a breaker actually used', () => {
  const corp = decks['starter-corp']
  const g = new Match('midway', { ...corp, cards: { ...corp.cards, will_o_the_wisp: 1 } }, decks['starter-runner'])
  live(g, 'midway_station_grid', 'rd')
  const wisp = live(g, 'will_o_the_wisp', 'rd')
  const ice = live(g, 'ice_wall', 'rd')
  const breaker = install(g, 'corroder')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  const fee = printedBreak(g, breaker, registry[breaker.id].breaker!, 'encounter-ice')!.price
  assert.equal(fee, 2)
  exercise(g.breakSubs(breaker, 1, true))
  exercise(g.emit('success'), d => pick(d, 'Yes', breaker))
  assert.equal(g.runner.deck.at(-1), breaker)
  assert.equal(wisp.zone, 'discard')
})

test('Port Anson demands an installed program; Heinlein clears the pool on click loss', () => {
  const g = fixture()
  live(g, 'port_anson_grid', 'rd')
  live(g, 'heinlein_grid', 'hq')
  const r = run(g)
  assert.equal(movementOptions(g).length, 1)
  const a = install(g, 'corroder')
  install(g, 'mimic')
  assert.equal(movementOptions(g).length, 2)
  exercise(g.jackOut(), d => pick(d, a))
  assert.ok(r.ended)
  assert.equal(a.zone, 'discard')
  run(g).server = 'hq'
  g.runner.clicks = 2
  g.changeClicks('runner', -1)
  assert.equal(g.runner.credits, 0)
})

test('Shattered Remains can only trash hardware and hostile infrastructure fires on its own trash', () => {
  const g = fixture()
  const trap = install(g, 'shattered_remains', 'new')
  trap.counters.advancement = 1
  const rig = install(g, 'corroder')
  const chip = install(g, 'akamatsu_mem_chip')
  exercise(g.access(trap), d => d.side === 'corp' ? pick(d, 'Yes', chip) : pass(d))
  assert.equal(chip.zone, 'discard')
  assert.equal(rig.zone, 'installed')
  const host = live(g, 'hostile_infrastructure')
  const grip = g.runner.hand.length
  exercise(g.trashMany([trap, host], 'runner'))
  assert.equal(g.runner.hand.length, grip - 2)
})

test('Sealed Vault stores and retrieves partial amounts, and Shell limits use to once per turn', () => {
  const g = fixture()
  const v = live(g, 'sealed_vault')
  g.corp.clicks = 3
  g.corp.credits = 6
  g.serial = 1
  use(g, v, d => pick(d, '4'))
  assert.equal(g.corp.credits, 1)
  use(g, v, d => pick(d, '2'), 1)
  assert.equal(g.corp.credits, 3)
  use(g, v, d => pick(d, '2'), 2)
  assert.equal(g.corp.credits, 5)
  assert.equal(v.zone, 'discard')
  const shell = live(g, 'shell_corporation')
  use(g, shell)
  assert.equal(registry[shell.id].abilities!(g, shell, 'corp', 'action').length, 0)
  g.serial += 2
  use(g, shell, pass, 1)
  assert.equal(g.corp.credits, 8)
})

test('NRDB 19 · Multiple Daily Business Shows bottom only cards in the first draw each turn', () => {
  const g = fixture()
  g.serial = 1
  live(g, 'daily_business_show')
  live(g, 'daily_business_show')
  const original = g.corp.hand.slice()
  const [a, b, c, d, e] = g.corp.deck
  exercise(g.draw('corp', 2), q => pick(q, original[0], b, d))
  assert.deepEqual(g.corp.deck.slice(-2), [b, d])
  assert.ok([a, c, ...original].every(t => t.zone === 'hand'))
  exercise(g.draw('corp', 1))
  assert.equal(e.zone, 'hand')
})

test('Boot Camp discounts the first rez, Blue Sun returns the full value, and Reuse converts surplus HQ cards', () => {
  const g = fixture()
  g.serial = 1
  const camp = live(g, 'executive_boot_camp')
  const wall = install(g, 'ice_wall', 'hq')
  exercise(g.emit('turnStart'), d => pick(d, wall))
  assert.ok(wall.rezzed)
  assert.equal(g.corp.credits, 5)
  const target = add(g, 'reversed_accounts', 'deck')
  use(g, camp, d => pick(d, target))
  assert.equal(target.zone, 'hand')
  identity(g, 'blue_sun_powering_the_future')
  exercise(g.emit('turnStart'), d => pick(d, wall))
  assert.equal(wall.zone, 'hand')
  assert.equal(g.corp.credits, 5)
  g.corp.clicks = 3
  exercise(g.install(target, 'new'))
  exercise(g.rez(target))
  target.counters.advancement = 2
  use(g, target)
  assert.equal(g.runner.credits, 0)
  exercise(g.play(add(g, 'reuse')), d => pick(d, wall, /Done|Decline/))
  assert.ok(g.corp.credits >= 7)
})

test('Snatch and Grab tags to save a connection, enabling Shoot the Moon and Bad Times', () => {
  const g = fixture()
  const link = install(g, 'armitage_codebusting')
  const friend = install(g, 'kati_jones')
  exercise(g.play(add(g, 'snatch_and_grab')), d => pick(d, friend, 'Yes'))
  assert.equal(g.runner.tags, 1)
  assert.equal(link.zone, 'installed')
  const wall = install(g, 'ice_wall', 'rd')
  const v = install(g, 'viktor_1_0', 'hq')
  g.corp.clicks = 2
  exercise(g.play(add(g, 'shoot_the_moon')), d => pick(d, v))
  assert.ok(v.rezzed)
  assert.ok(!wall.rezzed)
  g.corp.credits = 5
  const a = install(g, 'mimic')
  install(g, 'corroder')
  install(g, 'gordian_blade')
  exercise(g.play(add(g, 'bad_times')), d => pick(d, a))
  assert.equal(a.zone, 'discard')
})

test('IT Department counts the spent power and expires its boost, then Self-Destruct traces for the other cards', () => {
  const g = fixture()
  const tech = live(g, 'it_department')
  const wall = live(g, 'ice_wall', tech.server)
  const boom = live(g, 'self_destruct', tech.server)
  g.corp.clicks = 3
  use(g, tech)
  use(g, tech)
  use(g, tech, d => pick(d, wall), 1)
  assert.equal(g.strength(wall), 3)
  g.serial++
  assert.equal(g.strength(wall), 1)
  run(g).server = boom.server!
  const count = g.runner.hand.length
  use(g, boom, () => 0)
  assert.equal(g.runner.hand.length, count - 3)
  assert.ok([tech, wall, boom].every(t => t.zone === 'discard'))
})

test('Mutate lets the Corp decline voluntary trashing while replacing the outer ice', () => {
  const g = fixture()
  const a = live(g, 'ice_wall', 'hq')
  const b = live(g, 'ice_wall', 'hq')
  const op = add(g, 'mutate')
  start(g)
  const next = add(g, 'viktor_1_0', 'deck')
  step(g, 'play', op)
  const select = g.project('corp').actions.find(o => o.card === b.uid)!
  g.apply('corp', select.key)
  const decline = g.project('corp').actions.find(o => o.mode === 'decline')!
  g.apply('corp', decline.key)
  assert.deepEqual(g.servers.find(s => s.id === 'hq')!.ice, [a, next])
  assert.equal(next.rezzed, true)
})

test('NRDB 1108 · IT Department tracks remaining counters across activations and keeps each base boost after leaving play', () => {
  const g = fixture(), dept = live(g, 'it_department'), wall = live(g, 'ice_wall', 'hq')
  g.corp.clicks = 3
  dept.counters.power = 5
  const base = g.strength(wall)
  for (const increase of [5, 8, 9]) {
    use(g, dept, d => pick(d, wall), 1)
    assert.equal(g.strength(wall), base + increase)
  }
  exercise(g.trashMany([dept], 'runner'))
  assert.equal(g.strength(wall), base + 3)
  g.serial++
  assert.equal(g.strength(wall), base)
})

test('Transmission Dish and The Root fund different costs, and Peak Efficiency counts only rezzed ice', () => {
  const g = fixture()
  live(g, 'primary_transmission_dish')
  live(g, 'the_root')
  const before = g.corp.credits
  assert.equal(g.money('corp', 'trace'), before + 3)
  assert.equal(g.money('corp', 'advance'), before + 3)
  assert.equal(g.money('corp', 'play'), before)
  live(g, 'ice_wall', 'rd')
  live(g, 'ice_wall', 'hq')
  install(g, 'ice_wall', 'archives')
  const op = add(g, 'peak_efficiency')
  exercise(g.play(op))
  assert.equal(g.corp.credits, before - op.card.cost! + 2)
})

test('Docklands charges only the first install and News Now blocks a current only while active', () => {
  const g = fixture(), dock = live(g, 'docklands_crackdown')
  const hour = live(g, 'the_news_now_hour')
  const strike = add(g, 'employee_strike')
  assert.equal(g.canPlay(strike), false)
  exercise(g.trash(hour))
  assert.equal(g.canPlay(strike), true)
  g.corp.clicks = 2
  use(g, dock)
  const imp = add(g, 'imp')
  assert.equal(g.mod('installCost', imp), 1)
  exercise(g.install(imp))
  assert.equal(g.mod('installCost', add(g, 'personal_workshop')), 0)
})

test('Industrial Genomics counts facedown Archives cards until the Runner breaches Archives', () => {
  const g = fixture()
  identity(g, 'industrial_genomics_growing_solutions')
  add(g, 'hedge_fund', 'discard').faceup = false
  add(g, 'hedge_fund', 'discard').faceup = true
  const target = install(g, 'pad_campaign', 'new')
  assert.equal(g.mod('trashCost', target), 1)
  run(g).server = 'archives'
  exercise(g.breach('archives'))
  assert.equal(g.mod('trashCost', target), 0)
})
