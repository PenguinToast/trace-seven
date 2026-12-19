import test from 'node:test'
import assert from 'node:assert/strict'
import { canRez } from '../../engine/rez.ts'
import {
  fixture,
  install,
  add,
  start,
  step,
  exercise,
  live,
  pick,
  idx,
  pass,
  use,
} from '../rulings/corpRulingsHelpers.ts'

// Accessing from the deck is normally private even if the Corp knows
// which print is on top. Check the other seat's actual transcript.
for (const id of [
  'breached_dome',
  'honeyfarm',
  'news_team',
  'shock',
  'snare',
  'space_camp',
  'esca',
  'byte',
  'behold',
  'nightmare_archive',
  'pad_campaign',
]) {
  test(id + ' R&D access disclosure', () => {
    const g = fixture(),
      a = add(g, id, 'deck')
    exercise(g.access(a), pass)
    const line = 'Access ' + a.card.title
    assert.ok(g.project('runner').log.includes(line))
    assert.equal(g.project('corp').log.includes(line), id !== 'pad_campaign')
  })
}

test('Franchise City reveals an agenda in R&D to the Corp before entering its score area', () => {
  const g = fixture(),
    p = live(g, 'franchise_city'),
    agenda = add(g, 'project_atlas', 'deck')
  exercise(g.access(agenda))
  assert.ok(g.project('corp').log.includes('Access Project Atlas'))
  assert.equal(g.corp.points, 1)
  assert.equal(g.runner.points, 2)
  assert.equal(p.zone, 'scored')
})

test('Amani traces on theft using the agenda requirement and returns an installed card only on success', () => {
  for (const bid of [2, 3]) {
    const g = fixture(),
      mimic = install(g, 'mimic')
    live(g, 'amani_senai')
    exercise(g.access(add(g, 'project_atlas', 'deck')), d => pick(d, d.side === 'corp' ? '0₡' : bid + '₡'))
    assert.equal(g.runner.points, 2)
    assert.equal(mimic.zone, bid === 2 ? 'hand' : 'installed')
  }
})

test('Chief Slee spends exactly five power and a click to deal five meat damage', () => {
  const g = fixture(),
    slee = live(g, 'chief_slee')
  slee.counters.power = 6
  start(g)
  step(g, 'ability', slee)
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.corp.clicks, 2)
  assert.equal(slee.counters.power, 1)
  assert.ok(!g.project('corp').actions.some(a => a.card === slee.uid))
})

for (const id of ['corporate_town', 'ibrahim_salem']) {
  test(id + ' requires and forfeits a specific agenda in addition to paying credits to rez', () => {
    const g = fixture(),
      p = install(g, id, 'new')
    g.corp.credits = 15
    assert.ok(!canRez(g, p))
    const main = add(g, 'project_atlas'),
      spare = add(g, 'hostile_takeover')
    g.addToScore(main, 'corp')
    g.addToScore(spare, 'corp')
    exercise(g.rez(p), d => pick(d, spare))
    assert.ok(p.rezzed)
    assert.ok(g.corp.scored.includes(main))
    assert.ok(!g.corp.scored.includes(spare))
    g.check()

    assert.equal(g.corp.points, 2)
    assert.equal(g.corp.credits, 15 - p.card.cost!)
  })
}

test('Kala Ghoda shows the stack top only to the Corp before the optional mill', () => {
  const g = fixture(),
    tv = live(g, 'kala_ghoda_real_tv'),
    top = g.runner.deck[0]
  exercise(g.emit('turnStart'), d => pick(d, 'Yes'))
  assert.ok(g.project('corp').log.some(s => s.includes(top.card.title)))
  assert.ok(!g.project('runner').log.some(s => s.includes(top.card.title)))
  assert.equal(top.zone, 'deck')
  use(g, tv)
  assert.equal(top.zone, 'discard')
})

test('Lady Liberty counts turns and adds an agenda worth exactly that many points without scoring it', () => {
  const g = fixture(),
    lib = live(g, 'lady_liberty'),
    small = add(g, 'hostile_takeover'),
    big = add(g, 'offworld_office')
  exercise(g.emit('turnStart'))
  assert.equal(lib.counters.power, 1)
  g.corp.clicks = 3
  use(g, lib, d => {
    assert.equal(idx(d, big), -1)
    return pick(d, small)
  })
  g.check()

  assert.equal(g.corp.points, 1)
  assert.equal(g.corp.badPub, 0)
  assert.equal(g.corp.clicks, 0)
  assert.equal(big.zone, 'hand')
})

test('Lily draws the top three when rezzed, Assembly Lines grants 3 credits', () => {
  const g = fixture(),
    lily = install(g, 'lily_lockwell', 'new'),
    line = install(g, 'advanced_assembly_lines', 'new')
  const top = g.corp.deck.slice(0, 3),
    before = g.corp.credits
  exercise(g.rez(line))
  assert.equal(g.corp.credits, before - line.card.cost! + 3)
  exercise(g.rez(lily, Infinity))
  assert.ok(top.every(card => g.corp.hand.includes(card)))
})

for (const [id, n] of [
  ['mental_health_clinic', 1],
  ['nasx', 1],
  ['server_diagnostics', 2],
] as const) {
  test(id + ' gives its own turn-start income', () => {
    const g = fixture(),
      p = live(g, id)
    const before = g.corp.credits
    exercise(g.emit('turnStart'))
    exercise(g.payments.settle(g), d => pick(d, '1'))
    assert.equal(g.corp.credits, before + n)
    assert.ok(!p.counters.power)
    g.active = 'runner'
    exercise(g.emit('turnStart'))
    assert.equal(g.corp.credits, before + n)
  })
}

test('Palana Agroplex draws for each seat on Corp turns only', () => {
  const g = fixture()
  live(g, 'palana_agroplex')
  const corp = g.corp.deck[0],
    runner = g.runner.deck[0]
  g.active = 'runner'
  exercise(g.emit('turnStart'))
  assert.equal(corp.zone, 'deck')
  assert.equal(runner.zone, 'deck')
  g.active = 'corp'
  exercise(g.emit('turnStart'))
  assert.equal(corp.zone, 'hand')
  assert.equal(runner.zone, 'hand')
})

test('Net Analytics lets the Corp draw on avoidance even if the Runner never gained a tag', () => {
  const g = fixture(),
    forger = install(g, 'forger'),
    top = g.corp.deck[0]
  live(g, 'net_analytics')
  exercise(g.tag(1), d => pick(d, 'Yes'))
  assert.equal(forger.zone, 'discard')
  assert.equal(g.runner.tags, 0)
  assert.equal(top.zone, 'hand')
})

test('Net Police pays into a trace from its link-based allowance after SEA Source empties the pool', () => {
  const g = fixture()
  install(g, 'access_to_globalsec')
  const police = live(g, 'net_police')
  g.flags.lastSuccess = 1
  g.corp.clicks = 3
  g.corp.credits = 2
  g.runner.credits = 2
  exercise(g.play(add(g, 'sea_source')), d => pick(d, d.side === 'corp' ? '1₡' : '2₡'))
  assert.equal(police.counters.credit, 0)
  assert.equal(g.corp.credits, 0)
  assert.equal(g.runner.tags, 1)
})

for (const id of ['urban_renewal', 'public_support']) {
  test(id + ' pays out on the third Corp turn after rez', () => {
    const g = fixture(),
      p = live(g, id)
    for (let n = 3; n > 0; n--) {
      assert.equal(p.counters.power, n)
      assert.equal(p.zone, 'installed')
      exercise(g.emit('turnStart'))
    }
    assert.equal(p.zone, id === 'public_support' ? 'scored' : 'discard')
    assert.equal(g.corp.points, id === 'public_support' ? 1 : 0)
    assert.equal(g.runner.hand.length, id === 'public_support' ? 5 : 1)
  })
}

test('B-1001 ends a run on another server for one tag but cannot stop a run on itself', () => {
  const g = fixture(), b = live(g, 'b_1001')
  g.runner.tags = 2
  let paid = false
  exercise(g.makeRun('rd'), d => {
    if (d.side === 'corp' && !paid && idx(d, b) >= 0) {
      paid = true
      return idx(d, b)
    }
    return pass(d)
  })
  assert.equal(g.runner.tags, 1)
  assert.ok(!g.flags.success)
  exercise(g.makeRun(b.server!), d => {
    assert.ok(!d.options.some(o => o.kind === 'ability' && o.card === b.uid))
    return pass(d)
  })
  assert.equal(g.runner.tags, 1)
  assert.ok(g.flags.success)
})

test('Installing Lady Liberty replaces a Region upgrade in the same root', () => {
  const g = fixture(), grid = install(g, 'crisium_grid', 'new')
  const other = install(g, 'red_herrings', grid.server)
  const liberty = add(g, 'lady_liberty')
  exercise(g.install(liberty, grid.server), pass)
  assert.equal(liberty.zone, 'installed')
  assert.equal(grid.zone, 'discard')
  assert.equal(other.zone, 'installed')
})
