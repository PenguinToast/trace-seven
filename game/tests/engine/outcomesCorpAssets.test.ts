import test from 'node:test'
import assert from 'node:assert/strict'
import { registry } from '../../registry.ts'
import {
  add, agenda, exercise, fixture, identity, install, live, pass, pick, use,
} from '../rulings/corpRulingsHelpers.ts'

test('Bass buys a second click and Calvin draws twice for one click, once per turn', () => {
  const g = fixture(), bass = live(g, 'bass_ch1r180g4'), calvin = live(g, 'calvin_b4l3y')
  g.corp.clicks = 1
  const top = g.corp.deck.slice(0, 2)
  use(g, bass)
  assert.equal(bass.zone, 'discard')
  assert.equal(g.corp.clicks, 2)
  use(g, calvin)
  assert.equal(g.corp.clicks, 1)
  assert.ok(top.every((p) => g.corp.hand.includes(p)))
  assert.deepEqual(registry[calvin.id].abilities!(g, calvin, 'corp', 'action'), [])
})

test('Regolith takes five clicks to empty and trashes itself only after the final withdrawal', () => {
  const g = fixture(), mine = live(g, 'regolith_mining_license')
  assert.equal(mine.counters.credit, 15)
  const credits = g.corp.credits
  g.corp.clicks = 5
  for (let i = 0; i < 4; i++) use(g, mine)
  assert.equal(mine.counters.credit, 3)
  assert.ok(mine.rezzed)
  use(g, mine)
  assert.equal(g.corp.credits, credits + 15)
  assert.equal(g.corp.clicks, 0)
  assert.equal(mine.zone, 'discard')
})

test('Roughneck can clean up a point of bad publicity for three clicks while earning six credits', () => {
  const g = fixture(), squad = live(g, 'roughneck_repair_squad')
  g.corp.badPub = 2
  g.corp.clicks = 3
  use(g, squad, (d) => pick(d, 'Yes'))
  assert.equal(g.corp.clicks, 0)
  assert.equal(g.corp.credits, 11)
  assert.equal(g.corp.badPub, 1)
})

test('depleting Anthill draws one last card and depleting Otto grants two extra clicks', () => {
  for (const [id, turns, amount] of [
    ['anthill_excavation_contract', 2, 4],
    ['otto_campaign', 3, 2],
  ] as const) {
    const g = fixture(), p = live(g, id)
    for (let i = 1; i <= turns; i++) {
      g.serial += 2
      g.corp.clicks = 3
      exercise(g.emit('turnStart'))
      assert.equal(g.corp.credits, 5 + amount * i)
      assert.equal(g.corp.hand.length, 5 + (id === 'anthill_excavation_contract' ? i : 0))
      assert.equal(p.zone, i < turns ? 'installed' : 'discard')
      assert.equal(g.corp.clicks, id === 'otto_campaign' && i === turns ? 5 : 3)
    }
  }
})

test('Refuge, Vig and Public Access Plaza pay on Corp turns and the Plaza gives a tag at threat 2', () => {
  for (const points of [1, 2]) {
    const g = fixture(), plaza = live(g, 'public_access_plaza')
    live(g, 'refuge_campaign')
    live(g, 'ubiquitous_vig').counters.advancement = 4
    exercise(g.emit('turnStart'))
    assert.equal(g.corp.credits, 5 + 1 + 2 + 4)
    g.active = 'runner'
    g.runner.extraPoints = points
    exercise(g.emit('turnStart'))
    assert.equal(g.corp.credits, 12)
    exercise(g.trashMany([plaza], 'runner'))
    assert.equal(g.runner.tags, points === 2 ? 1 : 0)
  }
})

test('Hyoubu can reveal the top card with Public Health Portal and draw it with CSR Campaign', () => {
  const g = fixture()
  identity(g, 'hyoubu_institute_absolute_clarity')
  const portal = live(g, 'public_health_portal'), top = g.corp.deck[0]
  live(g, 'csr_campaign')
  exercise(g.emit('turnStart'), (d) => pick(d, portal, 'Yes'))
  assert.equal(g.corp.credits, 8)
  assert.ok(g.project('runner').log.includes('corp reveals ' + top.card.title + ' · Public Health Portal'))
  assert.ok(g.corp.hand.includes(top))
})

test('Federal Fundraising can always reorder R&D but can draw only when its own server is bare', () => {
  for (const secure of [false, true]) {
    const g = fixture(), fundraiser = live(g, 'federal_fundraising')
    if (secure) install(g, 'tithe', fundraiser.server)
    const [a, b, c, fourth] = g.corp.deck
    exercise(g.emit('turnStart'), (d) => pick(d, 'Yes', c, a, b))
    assert.equal(g.corp.hand.includes(c), !secure)
    const expected = secure ? [c, a, b, fourth] : [a, b, fourth]
    assert.deepEqual(g.corp.deck.slice(0, expected.length), expected)
  }
})

test('Gaslight self-trashes to find and reveal an operation', () => {
  const g = fixture(), asset = live(g, 'gaslight')
  const op = add(g, 'vulture_fund', 'deck')
  exercise(g.emit('turnStart'), (d) => pick(d, 'Yes', op))
  assert.ok(g.corp.hand.includes(op))
  assert.ok(g.project('runner').log.includes('corp reveals Vulture Fund · Gaslight'))
  assert.equal(asset.zone, 'discard')
})

test('Idiosyncresis and Clearinghouse use their advancement count before trashing themselves', () => {
  for (const id of ['idiosyncresis', 'clearinghouse']) {
    const g = fixture(), asset = live(g, id)
    asset.counters.advancement = 3
    exercise(g.emit('turnStart'), pass)
    assert.equal(asset.zone, 'installed')
    g.serial += 2
    exercise(g.emit('turnStart'))
    assert.equal(asset.zone, 'discard')
    if (id === 'idiosyncresis') {
      assert.equal(g.corp.credits, 14)
      assert.equal(g.runner.credits, 0)
    } else {
      assert.equal(g.runner.hand.length, 2)
      assert.equal(g.runner.core, 0)
    }
  }
})

test('Cerebral Overwriter must be installed but need not be rezzed to do core damage', () => {
  const g = fixture()
  g.active = 'runner'
  exercise(g.access(add(g, 'cerebral_overwriter')))
  assert.equal(g.corp.credits, 5)
  const trap = install(g, 'cerebral_overwriter', 'new')
  trap.counters.advancement = 2
  exercise(g.access(trap))
  assert.equal(g.runner.core, 2)
  assert.equal(g.handSize('runner'), 3)
  assert.equal(g.runner.hand.length, 3)
  assert.equal(g.corp.credits, 2)
})

test('Nihilo removes a tag and publicity at turn start, replaces both at discard and lasts three turns', () => {
  const g = fixture(), agent = live(g, 'nihilo_agent')
  g.runner.tags = 1
  g.corp.badPub = 2
  for (let remaining = 3; remaining; remaining--) {
    g.serial += 2
    assert.equal(agent.counters.power, remaining)
    exercise(g.emit('turnStart'))
    assert.equal(g.runner.tags, 0)
    assert.equal(g.corp.badPub, 1)
    exercise(g.emit('turnEnd'))
    assert.equal(g.runner.tags, 1)
    assert.equal(g.corp.badPub, 2)
  }
  assert.equal(agent.zone, 'discard')
})

test('Superdeep Borehole wins only after the sixth bad publicity counter leaves the asset', () => {
  const g = fixture(), borehole = live(g, 'superdeep_borehole')
  for (let i = 0; i < 5; i++) {
    g.serial += 2
    exercise(g.emit('turnStart'))
  }
  assert.ok(!g.winner)
  assert.equal(g.corp.badPub, 5)
  assert.equal(borehole.counters.badPub, 1)
  g.serial += 2
  assert.throws(() => exercise(g.emit('turnStart')))
  assert.equal(g.winner, 'corp')
  assert.equal(g.reason, borehole.card.title)
  const end = g.project('runner')
  const activations = end.logMessages!.flatMap(({ action, kind }) =>
    kind !== 'result' && action?.uid === borehole.uid ? [action.key] : [])
  assert.equal(new Set(activations).size, 6)
  assert.deepEqual(end.logMessages!.findLast(l => l.kind === 'result')?.cause,
    { kind: 'card', id: borehole.id, uid: borehole.uid })
  assert.equal(end.resultAction?.key, activations.at(-1))
  assert.equal(g.corp.badPub, 6)
})

test('Phật collects power at discard and can spend two counters for three damage on the first score', () => {
  const g = fixture(), phat = live(g, 'phat_gioan_baotixita')
  for (let i = 0; i < 3; i++) {
    exercise(g.emit('turnEnd'))
    g.serial += 2
  }
  assert.equal(phat.counters.power, 3)
  exercise(g.score(agenda(g, 'greenmail')), (d) => pick(d, '2'))
  exercise(g.score(agenda(g, 'greenmail')))
  assert.equal(g.runner.hand.length, 2)
  assert.equal(phat.counters.power, 1)
})

test('Vera can trash a grip card on a steal to charge Storgotic Resonator', () => {
  const g = fixture()
  identity(g, 'rene_loup_arcemont_party_animal')
  live(g, 'vera_ivanovna_shuyskaya')
  const resonator = live(g, 'storgotic_resonator'), cleaver = add(g, 'cleaver')
  g.active = 'runner'
  exercise(g.access(add(g, 'greenmail')), (d) => pick(d, 'Yes', cleaver.card.title))
  assert.equal(cleaver.zone, 'discard')
  assert.ok(g.project('runner').log.includes('Trashed Cleaver · Vera Ivanovna Shuyskaya'))
  assert.equal(resonator.counters.power, 1)
  const before = g.runner.hand.length
  g.serial++
  g.active = 'corp'
  g.corp.clicks = 1
  use(g, resonator)
  assert.equal(g.corp.clicks, 0)
  assert.equal(resonator.counters.power, 0)
  assert.equal(g.runner.hand.length, before - 1)
})

test('The Powers That Be installs outer ice from Archives without paying the install tax', () => {
  const g = fixture(), inner = install(g, 'tithe', 'hq')
  live(g, 'the_powers_that_be')
  const outer = add(g, 'palisade', 'discard')
  g.corp.credits = 0
  exercise(g.score(agenda(g, 'post_truth_dividend')), (d) => pick(d, outer, /^HQ/, 'No', 'Decline'))
  assert.deepEqual(g.servers.find((s) => s.id === 'hq')!.ice, [inner, outer])
  assert.equal(g.corp.credits, 0)
})

test('Daily Quest rewards each success there, while Tiered Subscription pays only at first initiation', () => {
  const g = fixture()
  live(g, 'tiered_subscription')
  g.flags.actionPhase = 1
  const quest = live(g, 'daily_quest')
  exercise(g.emit('turnStart'))
  assert.equal(g.corp.credits, 8)
  g.active = 'runner'
  for (let i = 0; i < 2; i++) exercise(g.makeRun(quest.server!), pass)
  assert.equal(g.runner.credits, 9)
  assert.equal(g.corp.credits, 9)
  g.active = 'corp'
  g.flags['lastSuccess:' + quest.server] = g.flags['success:' + quest.server]
  exercise(g.emit('turnStart'))
  assert.equal(g.corp.credits, 9)
})
