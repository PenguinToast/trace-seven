import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, next, play, put, rez, use } from '../rulings/rigCases.ts'
import { agenda, pick } from '../rulings/corpRulingsHelpers.ts'

test('Hansei Review and Corporate Hospitality move a chosen card out of HQ and back', () => {
  const g = fixture(), target = add(g, 'greenmail')
  play(g.play(add(g, 'hansei_review')), d => pick(d, target))
  assert.equal(g.corp.credits, 35)
  assert.equal(target.zone, 'discard')
  play(g.play(add(g, 'corporate_hospitality')), d => pick(d, target))
  assert.equal(g.corp.credits, 37)
  assert.ok(g.corp.hand.includes(target))
  assert.equal(g.corp.hand.length, 3)
})

test('Sudden Commandment can play a Government Subsidy just drawn from R&D', () => {
  const g = fixture(), subsidy = add(g, 'government_subsidy', 'deck')
  play(g.play(add(g, 'sudden_commandment')), d => pick(d, subsidy))
  const [parent, child] = g.moveOutcomes.filter(e => e.kind === 'play')
  assert.equal(parent.action?.id, 'sudden_commandment')
  assert.equal(child.action?.uid, subsidy.uid)
  assert.deepEqual(child.grantedBy, parent.action)
  assert.notEqual(child.action?.key, parent.action?.key)
  assert.equal(subsidy.zone, 'discard')
  assert.equal(g.corp.hand.length, 1)
  assert.equal(g.corp.credits, 34)
})

test('Flipped Nebula adds a click for the first operation only, in addition to Nanomanagement', () => {
  const g = fixture('nebula_talent_management_making_stars')
  g.active = 'corp'
  g.corp.identity.marks.face = 1
  play(g.play(add(g, 'nanomanagement')))
  assert.equal(g.corp.clicks, 7)
  assert.ok(g.project('runner').log.includes('corp gains 1 click · Gemilang Arena: Burning Bright'))
  play(g.play(add(g, 'hedge_fund')))
  assert.equal(g.corp.clicks, 7)
})

test('Nebula’s credit receipt keeps the face that paid it before the identity flipped', () => {
  const g = fixture('nebula_talent_management_making_stars')
  g.active = 'corp'
  play(g.play(add(g, 'hedge_fund')))
  play(g.emit('actionEnd'))
  const view = g.project('runner')
  assert.equal(view.corp.identity.face, 1)
  const credit = view.resources?.find(r => r.identity === g.corp.identity.id)
  assert.equal(credit?.source, g.corp.identity.card.title)
  assert.ok(view.log.includes('corp gains 1 credit · ' + credit.source))
})

test('Bring Them Home returns two cards to the top of the stack and ends the action phase', () => {
  const g = fixture()
  g.active = 'corp'
  g.flags.lastSteal = 1
  const hand = [add(g, 'unity'), add(g, 'cleaver'), add(g, 'carmen')]
  play(g.play(add(g, 'bring_them_home')))
  assert.equal(g.runner.hand.length, 1)
  assert.deepEqual(new Set([...g.runner.deck.slice(0, 2), ...g.runner.hand]), new Set(hand))
  assert.equal(g.corp.clicks, 0)
})

test('SYNC Rerouting charges the Runner on every run or gives a tag', () => {
  const g = fixture()
  g.active = 'corp'
  play(g.play(add(g, 'sync_rerouting')))
  g.active = 'runner'
  g.runner.credits = 4
  play(g.makeRun('hq'))
  assert.equal(g.runner.credits, 0)
  assert.equal(g.runner.tags, 0)
  play(g.makeRun('hq'))
  assert.equal(g.runner.tags, 1)
})

test('Shipment splits four advancements, and Charlotte can cash in one by trashing herself', () => {
  const g = fixture(), p = rez(g, 'charlotte_cacador', 'new'), q = put(g, 'offworld_office', 'new')
  const op = add(g, 'shipment_from_vladisibirsk')
  g.runner.tags = 1
  assert.ok(!g.canPlay(op))
  g.runner.tags = 2
  play(g.play(op), d => pick(d, p.counters.advancement ? q : p))
  assert.equal(p.counters.advancement, 1)
  assert.equal(q.counters.advancement, 3)
  use(g, p)
  assert.equal(p.zone, 'discard')
  assert.equal(g.corp.credits, 32)
})

test('Realloc refunds printed costs even when the selected ice was free to rez', () => {
  const g = fixture(), a = rez(g, 'palisade'), b = rez(g, 'diviner', 'rd')
  play(g.play(add(g, 'realloc')))
  assert.ok(!a.rezzed && !b.rezzed)
  assert.equal(g.corp.credits, 35)
})

test('Hype Machine trashes itself to advance an agenda in its own root', () => {
  const g = fixture(), target = put(g, 'offworld_office', 'new')
  const hype = rez(g, 'hype_machine', target.server!)
  use(g, hype)
  assert.equal(hype.zone, 'discard')
  assert.equal(target.counters.advancement, 1)
})

test('Working Prototype counts its own rez and the next ice, then cashes in a counter', () => {
  const g = fixture(), p = rez(g, 'working_prototype', 'new')
  assert.equal(p.counters.power, 1)
  rez(g, 'tithe')
  assert.equal(p.counters.power, 2)
  use(g, p)
  assert.equal(p.counters.power, 1)
  assert.equal(g.corp.credits, 33)
})

test('Reduced Service buys four counters and a successful run on another central removes one', () => {
  const g = fixture(), p = rez(g, 'reduced_service', 'rd', d => pick(d, /^4/))
  assert.equal(p.counters.power, 4)
  assert.equal(g.corp.credits, 26)
  play(g.makeRun('archives'))
  assert.equal(p.counters.power, 3)
  assert.deepEqual(g.project('runner').boardReceipts!.flatMap(r => r.kind === 'counter'
    && r.uid === p.uid && r.counter === 'power' ? [r.amount] : []), [4, -1])
})

test('Mercia installs a second ice for free at action end and follows it to HQ', () => {
  const g = fixture(), p = rez(g, 'mercia_b4ll4rd', 'rd')
  g.active = 'corp'
  put(g, 'palisade', 'hq')
  const ice = add(g, 'tithe')
  play(g.emit('actionEnd'), d => pick(d, ice, /^HQ/, 'Decline'))
  assert.equal(p.server, 'hq')
  assert.equal(ice.server, 'hq')
  assert.equal(g.corp.credits, 30)
})

test('Byte in HQ can tag and damage the Runner but is harmless in Archives', () => {
  for (const active of [true, false]) {
    const g = fixture()
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    add(g, 'byte', active ? 'hand' : 'discard')
    play(g.makeRun(active ? 'hq' : 'archives'))
    assert.equal(g.runner.hand.length, active ? 0 : 3)
    assert.equal(g.runner.tags, Number(active))
    assert.equal(g.corp.credits, active ? 26 : 30)
  }
})

test('Kingmaking can add a newly drawn Greenmail without triggering its score income', () => {
  const g = fixture(), target = add(g, 'greenmail', 'deck')
  play(g.score(agenda(g, 'kingmaking')), d => pick(d, '3', target))
  assert.ok(g.corp.scored.includes(target))
  assert.ok(g.project('runner').log.includes('Corp adds Greenmail to the score area · 1 point · Kingmaking'))
  assert.equal(g.corp.hand.length, 2)
  assert.equal(g.corp.credits, 30)
  play(g.score(agenda(g, 'greenmail')))
  assert.equal(g.corp.credits, 32)
})

test('Superconducting Hub lets the Corp decline both draws on score', () => {
  for (const draw of [true, false]) {
    const g = fixture()
    play(g.score(agenda(g, 'superconducting_hub')), d => pick(d, draw ? 'Yes' : 'No'))
    assert.equal(g.corp.hand.length, draw ? 2 : 0)
  }
})

test('Fujii Asset Retrieval on score empties a two-card grip without flatlining', () => {
  const g = fixture()
  add(g, 'unity')
  add(g, 'cleaver')
  play(g.score(agenda(g, 'fujii_asset_retrieval')))
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.runner.discard.length, 2)
  assert.ok(!g.winner)
})

test('Stealing SDS Drone Deployment trashes one installed program as a cost', () => {
  const g = fixture(), p = put(g, 'leech'), target = add(g, 'sds_drone_deployment')
  play(g.makeRun('hq'))
  assert.equal(p.zone, 'discard')
  assert.ok(g.runner.scored.includes(target))
})

test('Stealing Send a Message turns on an ice for free and lets Tāo swap it', () => {
  const g = fixture(undefined, 'tao_salonga_telepresence_magician')
  const a = put(g, 'palisade', 'rd'), b = put(g, 'tithe', 'archives')
  g.corp.credits = 0
  const target = add(g, 'send_a_message')
  play(g.makeRun('hq'), d => d.options.some(o => o.card === a.uid || o.card === b.uid)
    ? pick(d, a, b) : next(d))
  assert.ok(g.runner.scored.includes(target))
  assert.ok(a.rezzed)
  assert.ok(g.project('runner').log.includes('Corp rezzes Palisade for 0 credits · Send a Message'))
  assert.ok(g.project('runner').log.includes('Runner swaps ice between R&D and Archives · ' + g.runner.identity.card.title))
  assert.equal(a.server, 'archives')
  assert.equal(b.server, 'rd')
})
