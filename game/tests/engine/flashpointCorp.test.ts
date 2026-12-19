import assert from 'node:assert/strict'
import test from 'node:test'
import {
  add,
  exercise,
  fixture,
  identity,
  install,
  live,
  pass,
  pick,
  run,
  start,
  step,
  use,
} from '../rulings/corpRulingsHelpers.ts'
import { psi } from '../../engine/cards/shared/events.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { def } from '../../engine/pieces.ts'

test('Secret bids refund Hyoubu once and Fumiko punishes different bids', () => {
  const g = fixture()
  live(g, 'hyoubu_research_facility')
  live(g, 'fumiko_yamamori')
  const caprice = live(g, 'caprice_nisei', 'rd')
  const credits = g.corp.credits,
    hand = g.runner.hand.length
  for (let n = 0; n < 2; n++) {
    run(g)
    exercise(psi('caprice_nisei')(g, caprice), d => (d.side === 'corp' ? pick(d, /^2/) : pass(d)))
    assert.equal(g.corp.credits, credits - n * 2)
    assert.equal(g.runner.hand.length, hand - n - 1)
  }
})
test('Georgia moves before an unsuccessful run ends and Potential Unleashed mills once per net damage instance', () => {
  const g = fixture()
  identity(g, 'jinteki_potential_unleashed')
  const x = live(g, 'georgia_emelyov', 'hq')
  use(g, x, d => pick(d, /R&D/))
  assert.equal(x.server, 'rd')
  run(g)
  const top = g.runner.deck[0],
    hand = g.runner.hand.length
  exercise(g.emit('runEnd'))
  assert.equal(top.zone, 'discard')
  assert.equal(g.runner.hand.length, hand - 1)
  const next = g.runner.deck[0]
  exercise(g.damage(1, 'meat', x))
  assert.equal(next.zone, 'deck')
})
test('The first installed trash triggers CTM and Hard-Hitting News punishes a prior run', () => {
  const g = fixture()
  identity(g, 'nbn_controlling_the_message')
  for (const x of ['pad_campaign', 'pad_campaign'])
    exercise(g.trashMany([install(g, x, 'new')], 'runner'), d => pick(d, 'Yes'))
  assert.equal(g.runner.tags, 1)
  const news = add(g, 'hard_hitting_news')
  assert.ok(def(news).playRestriction!(g, news))
  g.flags.lastRuns = 1
  exercise(g.play(news))
  assert.equal(g.runner.tags, 5)
})
test('Architects rezzes a second bioroid, and Wetwork puts core damage before native subroutines', () => {
  const g = fixture()
  identity(g, 'haas_bioroid_architects_of_tomorrow')
  const a = live(g, 'eli_1_0', 'rd'),
    b = install(g, 'eli_1_0', 'rd')
  const credits = g.corp.credits
  exercise(g.emit('passIce', a), d => pick(d, b))
  assert.equal(b.rezzed, true)
  assert.equal(g.corp.credits, credits)
  exercise(g.play(add(g, 'wetwork_refit')), d => pick(d, b))
  const r = run(g)
  r.ice = b
  r.subs = g.subs(b).map(s => new EncounterRow(s))
  assert.equal(r.subs.length, 3)
  assert.match(r.subs[0].label, /core/)
})
test('Advanced ice triggers Builder of Nations once, while Slee counts every unbroken subroutine', () => {
  const g = fixture()
  identity(g, 'weyland_consortium_builder_of_nations')
  const rose = live(g, 'anson_rose'),
    slee = live(g, 'chief_slee')
  exercise(g.emit('turnStart'))
  const a = install(g, 'eli_1_0', 'rd')
  exercise(g.rez(a, Infinity), d => pick(d, '1'))
  assert.equal(a.counters.advancement, 1)
  assert.equal(rose.counters.advancement || 0, 0)
  const r = run(g)
  r.ice = a
  r.subs = g.subs(a).map(s => new EncounterRow(s))
  const hand = g.runner.hand.length
  exercise(g.emit('encounterEnd', a))
  r.subs[0].broken = true
  exercise(g.emit('encounterEnd', a))
  assert.equal(g.runner.hand.length, hand - 1)
  assert.equal(slee.counters.power, 3)
})
test('Watchdog applies only to the first ice, Sandburg scales only above the threshold', () => {
  const g = fixture()
  live(g, 'watchdog')
  live(g, 'sandburg')
  const a = install(g, 'eli_1_0', 'hq')
  g.runner.tags = 2
  g.corp.credits = 10
  assert.equal(g.mod('strength', a), 2)
  assert.equal(g.mod('rezCost', a), -2)
  exercise(g.rez(a))
  assert.equal(g.corp.credits, 9)
  assert.equal(g.mod('strength', a), 0)
  assert.equal(g.mod('rezCost', a), 0)
})
test('Financial Collapse accepts a resource, Hatchet Job returns hardware and Enforcing Loyalty trashes an out-of-faction card', () => {
  const g = fixture()
  g.corp.clicks = 3
  g.corp.credits = 30
  identity(g, 'kate_mac_mccaffrey_digital_tinker')
  const cash = install(g, 'armitage_codebusting'),
    a = install(g, 'akamatsu_mem_chip')
  const b = install(g, 'daily_casts')
  g.runner.credits = 6
  exercise(g.play(add(g, 'financial_collapse')), d => pick(d, cash))
  assert.equal(cash.zone, 'discard')
  assert.equal(g.runner.credits, 6)
  exercise(g.play(add(g, 'hatchet_job')), d => pick(d, a))
  assert.equal(a.zone, 'hand')
  live(g, 'pad_campaign')
  exercise(g.play(add(g, 'enforcing_loyalty')), d => pick(d, b))
  assert.equal(b.zone, 'discard')
})
test('Hellion trashes non-program cards and Ark Lockdown removes all matching copies', () => {
  const g = fixture()
  g.corp.credits = 20
  g.flags.lastAccessTrash = 1
  const first = install(g, 'daily_casts'),
    second = install(g, 'daily_casts')
  install(g, 'armitage_codebusting')
  exercise(g.play(add(g, 'hellion_beta_test')), d => pick(d, first, second))
  assert.equal(first.zone, 'discard')
  assert.equal(second.zone, 'discard')
  exercise(g.play(add(g, 'ark_lockdown')), d => pick(d, /Daily Casts/))
  assert.ok(!g.runner.discard.includes(first) && !g.runner.discard.includes(second))
})
test('Observe spends a tag, Best Defense checks printed cost, Boom needs two tags', () => {
  const g = fixture()
  g.corp.clicks = 3
  g.corp.credits = 25
  g.runner.tags = 3
  const a = install(g, 'daily_casts'),
    b = install(g, 'armitage_codebusting')
  install(g, 'armitage_codebusting')
  g.runner.credits = 5
  exercise(g.play(add(g, 'observe_and_destroy')), d => pick(d, a))
  assert.equal(g.runner.tags, 2)
  assert.equal(a.zone, 'discard')
  exercise(g.play(add(g, 'best_defense')), d => pick(d, b))
  assert.equal(b.zone, 'discard')
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  const hand = g.runner.hand.length
  exercise(g.play(add(g, 'boom')))
  assert.equal(g.runner.hand.length, hand - 7)
})
test('Service Outage and Scarcity expire when replaced and Door to Door changes effect after tagging', () => {
  const g = fixture()
  g.corp.credits = 20
  const outage = add(g, 'service_outage')
  exercise(g.play(outage))
  g.active = 'runner'
  assert.equal(def(outage).runCost!(g, outage, 'rd'), 1)
  g.active = 'corp'
  exercise(g.play(add(g, 'scarcity_of_resources')))
  const a = add(g, 'daily_casts')
  assert.equal(g.mod('installCost', a), 2)
  exercise(g.play(add(g, 'enforced_curfew')))
  assert.equal(g.mod('installCost', a), 0)
  assert.equal(g.mod('opposingHandSize'), -1)
  exercise(g.play(add(g, 'door_to_door')))
  g.active = 'runner'
  exercise(g.emit('turnStart'))
  const hand = g.runner.hand.length
  assert.equal(g.runner.tags, 1)
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.hand.length, hand - 1)
})
test('CI grows after the sixth deposit and Liquidation converts rezzed assets to income', () => {
  const g = fixture(),
    p = live(g, 'c_i_fund')
  g.corp.credits = 10
  g.corp.clicks = 3
  for (let i = 0; i < 2; i++) exercise(g.emit('turnStart'), d => pick(d, '3'))
  assert.equal(p.counters.credit, 8)
  use(g, p)
  assert.equal(g.corp.credits, 10)
  const a = live(g, 'pad_campaign'),
    b = live(g, 'watchdog')
  const op = add(g, 'liquidation')
  exercise(g.play(op), d => pick(d, a, b))
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'discard')
  assert.equal(g.corp.credits, 16 - (op.card.cost ?? 0))
})
test('Belsky randomly leaves one card for each two credits spent', () => {
  const g = fixture(),
    x = live(g, 'alexa_belsky')
  g.runner.credits = 5
  use(g, x, d => pick(d, '5'))
  assert.equal(g.corp.hand.length, 2)
  assert.equal(g.runner.credits, 0)
})
test('Prisec tags before doing damage and a tagged run against Drone Screen bypasses protection', () => {
  const g = fixture(),
    x = install(g, 'prisec', 'rd')
  run(g)
  const h = g.runner.hand.length
  exercise(g.access(x), d => (d.side === 'corp' ? pick(d, 'Yes') : pass(d)))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.hand.length, h - 1)
  live(g, 'drone_screen', 'rd')
  const coat = install(g, 'plascrete_carapace')
  exercise(g.emit('runStart'))
  assert.equal(coat.zone, 'installed')
  assert.equal(g.runner.hand.length, h - 2)
})
test('Manta rewards a poor successful run and Nihongai swaps at the selected deck index', () => {
  const g = fixture(),
    x = live(g, 'nihongai_grid', 'rd')
  const r = run(g)
  r.successful = true
  g.runner.credits = 5
  const t = g.corp.deck[3],
    q = g.corp.hand[0]
  exercise(g.emit('success'), d => pick(d, 'Yes', t, q))
  assert.equal(g.corp.deck[3], q)
  assert.equal(t.zone, 'hand')
  exercise(g.trash(x))
  live(g, 'manta_grid', 'rd')
  exercise(g.emit('runEnd'))
  assert.equal(g.flags.nextClicks, 1)
})
test('Special Report replaces selected HQ cards; Preemptive Action recycles Archives and leaves the game', () => {
  const g = fixture()
  g.corp.credits = 10
  const report = add(g, 'special_report'),
    old = g.corp.hand.length
  exercise(g.play(report), d => pick(d, g.corp.hand[0], /Done/))
  assert.equal(g.corp.hand.length, old - 1)
  const x = add(g, 'hedge_fund', 'discard'),
    y = add(g, 'pad_campaign', 'discard'),
    z = add(g, 'pad_campaign', 'discard')
  const p = add(g, 'preemptive_action')
  exercise(g.play(p), d => pick(d, x, y, z))
  assert.equal(x.zone, 'deck')
  assert.equal(y.zone, 'deck')
  assert.equal(z.zone, 'deck')
  assert.ok(!g.corp.discard.includes(p))
})
test('Hasty Relocation orders three cards and pays the deck trash first', () => {
  const g = fixture(),
    p = add(g, 'hasty_relocation')
  start(g)
  const top = g.corp.deck[0],
    targets = g.corp.hand.filter(q => q !== p).slice(0, 3)
  step(g, 'play', p)
  for (let i = 0; i < 10 && g.project('corp').phase !== 'action'; i++) {
    const v = g.project(g.project('corp').decision)
    const chosen = targets.map(q => v.actions.find(a => a.card === q.uid)).find(Boolean)
    g.apply(v.side, (chosen || v.actions[0]).key)
  }
  assert.equal(top.zone, 'discard')
  assert.deepEqual(
    g.corp.deck.slice(0, 3).map(q => q.uid),
    targets.map(q => q.uid),
  )
})
test('Friends installs twice from Archives before ending the action phase', () => {
  const g = fixture(),
    p = add(g, 'friends_in_high_places')
  const a = add(g, 'watchdog', 'discard'),
    b = add(g, 'eli_1_0', 'discard')
  start(g)
  step(g, 'play', p)
  for (let i = 0; i < 10 && b.zone !== 'installed'; i++) {
    const v = g.project(g.project('corp').decision)
    const choice = v.actions.find(q => q.card === a.uid) || v.actions.find(q => q.card === b.uid || q.server === 'new')
    g.apply(v.side, (choice || v.actions[0]).key)
  }
  assert.equal(a.zone, 'installed')
  assert.equal(b.zone, 'installed')
})
test('Psychokinesis only installs remote roots; Violet pays eight and draws four', () => {
  const g = fixture()
  g.corp.credits = 25
  live(g, 'pad_campaign')
  const u = add(g, 'drone_screen', 'deck')
  exercise(g.play(add(g, 'psychokinesis')), d => pick(d, u, /New/))
  assert.equal(u.zone, 'installed')
  assert.ok(u.server && !['rd', 'hq', 'archives'].includes(u.server))
  const credits = g.corp.credits,
    hand = g.corp.hand.length,
    v = add(g, 'violet_level_clearance')
  exercise(g.play(v))
  assert.equal(g.corp.credits, credits + 8 - (v.card.cost ?? 0))
  assert.equal(g.corp.hand.length, hand + 4)
})
test('Stinson waives transaction cost and removes it, NASX invests part of the income', () => {
  const g = fixture(),
    p = live(g, 'bryan_stinson'),
    n = live(g, 'nasx')
  const a = add(g, 'hedge_fund', 'discard')
  add(g, 'hedge_fund', 'discard')
  g.corp.clicks = 3
  g.corp.credits = 0
  g.runner.credits = 5
  use(g, p, d => pick(d, a, '2'))
  exercise(g.payments.settle(g), d => pick(d, '2'))
  assert.equal(g.corp.credits, 7)
  assert.equal(n.counters.power, 2)
  assert.ok(!g.corp.discard.includes(a))
  use(g, n)
  assert.equal(g.corp.credits, 11)
})

test('NRDB 119 · Bryan keeps a Transaction current active and removes it on expiry even after leaving play', () => {
  const g = fixture(),
    bryan = live(g, 'bryan_stinson')
  g.corp.clicks = 2
  g.runner.credits = 5
  const paywall = add(g, 'paywall_implementation', 'discard')
  use(g, bryan, d => pick(d, paywall))
  assert.ok(g.activeCards('corp').includes(paywall))
  exercise(g.trash(bryan))
  exercise(g.access(add(g, 'hostile_takeover')), d => pick(d, /Steal/))
  assert.equal(paywall.marks.removed, 1)
  assert.ok(!g.activeCards('corp').includes(paywall))
})
