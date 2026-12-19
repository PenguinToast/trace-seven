import test from 'node:test'
import assert from 'node:assert/strict'
import { registry } from '../../registry.ts'
import { resolveTrace } from '../../engine/cards/shared/events.ts'
import { forfeit } from '../../engine/agenda.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import {
  add,
  board,
  exercise,
  fixture,
  install,
  live,
  pass,
  pick,
  run,
  scored,
  start,
  use,
  yes,
} from './legacyBoardHelpers.ts'

test('NRDB 118 · Quarantine zeroes the first trace including hardware link but leaves cloud memory free', () => {
  const g = board('kate_mac_mccaffrey_digital_tinker')
  install(g, 'rabbit_hole')
  install(g, 'zu_13_key_master')
  scored(g, 'net_quarantine')
  for (const link of [0, 2]) {
    const p = add(g, 'sea_source')
    let bids = 0
    exercise(resolveTrace({ print: p.id }, 1)(g, p), d => {
      if (d.traceBid) {
        assert.equal(d.traceBid.link, link)
        assert.equal(g.memory(), 0)
        bids++
      }
      return 0
    })
    assert.equal(bids, 2)
  }
})
test('NRDB 187 · Information Sifting replaces the normal HQ choices even if the Corp wins psi', () => {
  const g = board()
  scored(g, 'dedicated_neural_net')
  const a = add(g, 'hostile_takeover'),
    h = add(g, 'hedge_fund')
  let chose = false
  exercise(g.play(add(g, 'information_sifting')), d => {
    if (d.psiBid) return Number(d.side === 'corp')
    if (d.options.some(o => /Pile 1/.test(o.label))) {
      assert.equal(g.run?.flags.corpChoosesHQ, 1)
      chose = true
    }
    return pick(d, a, /Finish|Decline|Stop/, /Pile 1/)
  })
  assert.ok(chose)
  assert.ok(g.runner.scored.includes(a))
  assert.deepEqual(g.corp.hand, [h])
})
test('NRDB 213 · Brain Rewiring samples the grip without replacement in random bottom order', () => {
  const g = board(),
    p = scored(g, 'brain_rewiring')
  const a = add(g, 'sure_gamble'),
    b = add(g, 'corroder'),
    c = add(g, 'diesel')
  const top = g.runner.deck[0],
    ranges: number[] = []
  g.random = n => {
    ranges.push(n)
    return n === 3 ? 2 : 0
  }
  exercise(registry[p.id].score!(g, p), () => 2)
  assert.deepEqual(ranges, [3, 2])
  assert.deepEqual(g.runner.deck.slice(-2), [a, c])
  assert.deepEqual(new Set(g.runner.hand), new Set([b, top]))
})
test('NRDB 219 · A multi-break can stop after paying Armored Servers for one row', () => {
  const g = board(),
    ice = live(g, 'wall_of_thorns', 'rd'),
    breaker = install(g, 'corroder')
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(sub => new EncounterRow(sub))
  use(g, scored(g, 'armored_servers', 1))
  exercise(g.breakSubs(breaker, 2), d => pick(d, 'Done'))
  assert.equal(r.subs.filter(s => s.broken).length, 1)
  assert.equal(g.runner.hand.length, 3)
})
test('NRDB 242 · Tori cannot replace the Runner’s damage as an Obokata steal cost', () => {
  const g = board()
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  const tori = live(g, 'tori_hanzo', 'rd'),
    p = add(g, 'obokata_protocol', 'deck')
  exercise(g.makeRun('rd'), d => {
    assert.ok(!(d.side === 'corp' && d.focus === tori))
    return d.phase === 'access' ? pick(d, /Steal/, /Leave/) : pass(d)
  })
  assert.ok(g.runner.scored.includes(p))
  assert.equal(g.runner.core, 0)
  assert.equal(g.runner.hand.length, 1)
})
test('NRDB 245 · Reeducation moves no grip cards when the Corp returns more cards than the Runner holds', () => {
  const g = board()
  const a = add(g, 'sure_gamble'),
    b = add(g, 'hedge_fund'),
    c = add(g, 'hostile_takeover')
  const p = scored(g, 'reeducation')
  exercise(registry[p.id].score!(g, p), d => pick(d, b, c))
  assert.deepEqual(g.runner.hand, [a])
  assert.deepEqual(g.corp.deck.slice(-2), [b, c])
  assert.equal(g.corp.hand.length, 2)
})
test('NRDB 283 · Reordering with Bacterial Programming makes a previously accessed top card eligible again', () => {
  const g = board()
  const buried = add(g, 'hostile_takeover', 'deck'),
    b = add(g, 'bacterial_programming', 'deck')
  const top = add(g, 'celebrity_gift', 'deck')
  exercise(g.play(add(g, 'the_makers_eye')), d => (d.side === 'corp' ? pick(d, 'Yes', 'Done', top) : pass(d)))
  assert.ok(g.runner.scored.includes(b))
  assert.equal(buried.zone, 'deck')
  assert.equal(g.project('runner').log.filter(s => s.includes('Access Celebrity Gift')).length, 2)
})
test('NRDB 283 · New HQ candidates use remaining accesses only. New Archives candidates stay facedown', () => {
  for (const server of ['hq', 'archives']) {
    const g = board()
    install(g, 'hq_interface')
    const a = add(g, 'hostile_takeover', 'deck')
    const c = add(g, server === 'hq' ? 'hostile_takeover' : 'celebrity_gift', 'deck')
    const b = add(g, 'bacterial_programming', server === 'hq' ? 'hand' : 'discard')
    exercise(g.makeRun(server), d => {
      if (d.side !== 'corp') return pass(d)
      if (d.prompt?.includes(server === 'hq' ? 'Add to HQ' : 'Trash')) return pick(d, a, c, 'Done')
      return pick(d, 'Yes', 'Done')
    })
    assert.ok(g.runner.scored.includes(b))
    assert.equal(g.runner.scored.length, 2)
    if (server === 'hq') assert.equal(g.corp.hand.length, 1)
    else {
      assert.ok(g.runner.scored.includes(a))
      assert.equal(c.zone, 'discard')
      assert.ok(!c.faceup)
    }
  }
})
test('NRDB 293 · Either choice on Armed Intimidation permits prevention', () => {
  for (const tags of [true, false]) {
    const g = board()
    const tool = install(g, tags ? 'decoy' : 'crash_space')
    for (let i = 0; i < 6; i++) add(g, 'sure_gamble')
    const p = scored(g, 'armed_intimidation')
    exercise(registry[p.id].score!(g, p), d => (d.focus === p ? Number(tags) : tags ? yes(d) : pick(d, /Prevent 3/)))
    assert.equal(tool.zone, 'discard')
    assert.equal(g.runner.tags, tags ? 1 : 0)
    assert.equal(g.runner.hand.length, tags ? 6 : 4)
  }
})
test('NRDB 341 · 24/7 News Cycle repeats Hyperloop’s credits', () => {
  const g = board()
  g.active = 'corp'
  const loop = scored(g, 'hyperloop_extension'),
    other = scored(g, 'hostile_takeover'),
    p = add(g, '24_7_news_cycle')
  const balance = g.corp.credits
  exercise(g.play(p), d => pick(d, other, loop))
  assert.equal(g.corp.credits, balance + 3 - p.card.cost!)
  assert.deepEqual(g.corp.scored, [loop])
})
test('NRDB 509 · Seamless adds two counters to Oaktown without advance income', () => {
  const g = board()
  g.active = 'corp'
  const a = install(g, 'oaktown_renovation', 'new')
  g.serial++
  const op = add(g, 'seamless_launch'),
    balance = g.corp.credits
  exercise(g.play(op), d => pick(d, a))
  assert.equal(a.counters.advancement, 2)
  assert.equal(g.corp.credits, balance - op.card.cost!)
})
test('NRDB 1130 · Preventing all meat damage on the Runner turn preempts The Cleaners', () => {
  for (const active of ['runner', 'corp'] as const) {
    const g = board()
    g.active = active
    scored(g, 'the_cleaners')
    const shelter = install(g, 'crash_space')
    for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
    exercise(g.damage(3, 'meat', add(g, 'scorched_earth')), d => pick(d, /Prevent 3/))
    assert.equal(shelter.zone, 'discard')
    assert.equal(g.runner.hand.length, active === 'runner' ? 5 : 4)
  }
})
test('NRDB 1130 · The Cleaners increases Flare to three unpreventable meat damage', () => {
  const g = board()
  scored(g, 'the_cleaners')
  const shelter = install(g, 'crash_space'),
    ice = live(g, 'flare', 'rd')
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  run(g).ice = ice
  exercise(g.subs(ice)[0].effect(g, ice), d => (d.traceBid ? 0 : yes(d)))
  assert.equal(shelter.zone, 'installed')
  assert.equal(g.runner.hand.length, 1)
})
test('NRDB 1259 · An unpaid NAPD Contract stays private in R&D', () => {
  const g = board(),
    p = add(g, 'napd_contract', 'deck')
  exercise(g.access(p), d => pick(d, /Leave/))
  assert.equal(p.zone, 'deck')
  assert.ok(!g.project('corp').log.some(s => s.includes(p.card.title)))
  const credits = g.runner.credits
  exercise(g.access(p), d => pick(d, /Steal/))
  assert.equal(g.runner.credits, credits - 4)
  assert.ok(g.runner.scored.includes(p))
})
test('NRDB 1387 · Forfeiting Mandatory Upgrades leaves this turn’s allotted clicks intact', () => {
  const g = fixture(),
    p = scored(g, 'mandatory_upgrades')
  start(g)
  assert.equal(g.corp.clicks, 4)
  exercise(forfeit(g, p))
  assert.equal(g.corp.clicks, 4)
  assert.equal(g.mod('clicks', g.corp.identity, 'corp'), 0)
})
