import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  fixture,
  identity,
  run,
  install,
  live,
  exercise,
  pick,
  pass,
  idx,
  add,
  start,
  step,
} from '../rulings/corpRulingsHelpers.ts'

test('CR 8.5.6-8 · replacing a root combines mandatory and optional trashes and preserves Archives visibility', () => {
  const g = fixture()
  const old = live(g, 'nico_campaign')
  const upgrade = install(g, 'manegarm_skunkworks', old.server)
  const next = add(g, 'offworld_office')
  const server = old.server
  exercise(g.install(next, server), (d) => {
    assert.equal(old.zone, 'installed')
    assert.equal(idx(d, old), -1)
    return idx(d, upgrade)
  })
  assert.ok(old.marks.trashBatch)
  assert.equal(old.marks.trashBatch, upgrade.marks.trashBatch)
  assert.equal(old.faceup, true)
  assert.equal(upgrade.faceup, false)
  assert.deepEqual(g.servers.find((s) => s.id === server)?.root, [next])
})

test('CR 8.5.6b · removing several ice together reduces the cost and preserves the declared position', () => {
  const g = fixture()
  const first = install(g, 'tithe', 'hq')
  const middle = install(g, 'palisade', 'hq')
  const last = install(g, 'tithe', 'hq')
  const ice = add(g, 'ansel_1_0')
  g.corp.credits = 1
  exercise(g.install(ice, 'hq', 0, 1), (d) => pick(d, last, first, 'Decline'))
  assert.deepEqual(g.servers.find((s) => s.id === 'hq')?.ice, [ice, middle])
  assert.equal(first.marks.trashBatch, last.marks.trashBatch)
  assert.equal(g.corp.credits, 0)
})

test('CR 8.5.6c · making room for a program trashes the Runner’s choices together', () => {
  const g = fixture()
  const a = install(g, 'cleaver')
  const b = install(g, 'unity')
  install(g, 'carmen')
  install(g, 'leech')
  const p = add(g, 'stargate')
  exercise(g.install(p, undefined, Infinity), (d) => pick(d, a, b, 'Decline'))
  assert.equal(a.zone, 'discard')
  assert.equal(a.marks.trashBatch, b.marks.trashBatch)
  assert.ok(!a.marks.byGame && !a.marks.byCorp)
  assert.equal(g.memory(), 4)
})

test('CR 10.3.1d-e · a new console provides its memory when the old console leaves', () => {
  const g = fixture()
  const old = install(g, 'keiko')
  const programs = ['cleaver', 'unity', 'carmen', 'leech', 'stargate'].map((id) => install(g, id))
  const next = install(g, 'lilypad')
  assert.equal(g.memory(), 6)
  assert.equal(g.maxMemory(), 6)
  assert.ok(old.marks.byGame)
  assert.deepEqual(g.rig, [...programs, next])
})

test('CR 10.3.1e · Ansel 2.0 removes memory before its heap subroutine and only permits minimal sets', () => {
  const g = fixture()
  live(g, 'ansel_2_0', 'hq')
  const console = install(g, 'keiko')
  const [a, b, , , large] = ['cleaver', 'unity', 'carmen', 'leech', 'stargate'].map((id) => install(g, id))
  g.active = 'runner'
  let freed = 0,
    sawHeap = false
  exercise(g.makeRun('hq'), (d) => {
    if (d.prompt?.startsWith('Free memory')) {
      assert.equal(d.side, 'runner')
      assert.equal(idx(d, large) !== -1, freed === 0)
      return idx(d, freed++ === 0 ? a : b)
    }
    if (d.prompt?.includes('heap')) {
      sawHeap = true
      assert.equal(freed, 2)
      assert.equal(g.memory(), 4)
      assert.equal(a.marks.trashBatch, b.marks.trashBatch)
      assert.ok(a.marks.byGame && b.marks.byGame)
      assert.ok(!g.flags.trashedOwn)
      return idx(d, a)
    }
    if (d.side === 'corp' && idx(d, console) >= 0) return idx(d, console)
    return pass(d)
  })
  assert.ok(sawHeap)
  assert.equal(a.zone, 'other')
  assert.equal(b.zone, 'discard')
  assert.equal(large.zone, 'installed')
})

test('CR 5.4.3 · declining Big Deal’s score goes straight to discard without another scoring window', () => {
  const g = fixture()
  const q = install(g, 'offworld_office', 'new'),
    op = add(g, 'big_deal')
  g.corp.credits = 17
  start(g)
  step(g, 'play', op)
  // The only legal target resolves automatically. Scoring remains optional.
  assert.equal(q.counters.advancement, 4)
  const decline = g.project('corp').actions.find((o) => o.label === 'No')!
  g.apply('corp', decline.key)
  assert.equal(q.zone, 'installed')
  assert.equal(q.counters.advancement, 4)
  assert.equal(g.flags.actionPhase, 0)
  assert.ok(!g.project('corp').actions.some((o) => o.kind === 'score'))
})

test('CR 1.10.5b · Cezve has its recurring credits before Lilypad reacts to the install', () => {
  const g = fixture()
  install(g, 'lilypad')
  const cezve = add(g, 'cezve')
  let draws = 0
  exercise(g.install(cezve), (d) => {
    assert.equal(cezve.counters.credit, 2)
    assert.match(d.prompt!, /draw/i)
    draws++
    return idx(d, 'Yes')
  })
  assert.equal(draws, 1)
})

test('CR 9.2.8d · manual timing distinguishes two Nico Campaigns even on a routine payout', () => {
  const g = fixture()
  g.manualWindows.corp = true
  const a = live(g, 'nico_campaign'),
    b = live(g, 'nico_campaign')
  b.counters.credit = 3
  let ordered = false
  exercise(g.emit('turnStart'), (d) => {
    if (d.prompt === 'Resolve which ability first?') {
      ordered = true
      assert.match(d.options[idx(d, a)].label, /Server 1/)
      assert.match(d.options[idx(d, b)].label, /Server 2/)
      return idx(d, b)
    }
    return pass(d)
  })
  assert.ok(ordered)
  assert.equal(b.zone, 'discard')
  assert.equal(a.zone, 'installed')
})

test('CR 8.5.16, 9.2.8, 10.3.4 · on a Baz install the Runner orders payment reactions before Shackleton Grid damages the grip', () => {
  for (const emptyFirst of [true, false]) {
    const g = fixture()
    identity(g, 'barry_baz_wong_tri_maf_veteran')
    live(g, 'shackleton_grid', 'hq')
    const ice = install(g, 'palisade', 'hq')
    const toolkit = install(g, 'penumbral_toolkit')
    const twinning = install(g, 'the_twinning')
    const next = add(g, 'lilypad')
    g.active = 'runner'
    g.runner.credits = 0
    let ordered = false,
      damage = false
    exercise(g.makeRun('hq'), (d) => {
      if (d.prompt === 'Resolve which ability first?') {
        assert.equal(d.side, 'runner')
        assert.ok(idx(d, toolkit) >= 0 && idx(d, twinning) >= 0)
        ordered = true
        return idx(d, emptyFirst ? toolkit : twinning)
      }
      if (d.prompt?.includes('4 meat')) {
        damage = true
        assert.equal(toolkit.zone, 'discard')
        assert.equal(twinning.counters.power, 1)
        assert.ok(!g.runner.hand.includes(next))
        assert.ok(!g.activeCards('runner').includes(next))
        return idx(d, 'Yes')
      }
      if (idx(d, ice) >= 0) return idx(d, ice)
      if (idx(d, next) >= 0) return idx(d, next)
      return pass(d)
    })
    assert.ok(ordered && damage)
    assert.equal(g.runner.hand.length, 1)
    assert.equal(next.zone, 'installed')
  }
})

test('CR 1.16, 10.3.4 · spending from two companions for one install rewards Keiko once', () => {
  const g = fixture()
  const a = install(g, 'fencer_fueno'),
    b = install(g, 'paladin_poemu')
  install(g, 'keiko')
  g.serial++
  g.active = 'runner'
  g.flags.companion = 0
  a.counters.credit = b.counters.credit = 1
  g.runner.credits = 0
  run(g).successful = true
  const t = add(g, 'cezve')
  exercise(g.install(t), pass)
  assert.equal(t.zone, 'installed')
  assert.equal(a.counters.credit + b.counters.credit, 0)
  assert.equal(g.runner.credits, 1)
})

test('CR 9.2.4e, 10.3.1 · Aniccam sees Bling’s lost event before Environmental Testing resolves its install trigger', () => {
  const g = fixture()
  g.serial++
  g.active = 'runner'
  const testing = install(g, 'environmental_testing')
  install(g, 'the_class_act')
  const event = add(g, 'sure_gamble', 'deck')
  const bling = install(g, 'bling')
  assert.equal(event.host, bling)
  const aniccam = add(g, 'aniccam')
  const prior = testing.counters.power
  let drew = false
  exercise(g.install(aniccam), (d) => {
    if (d.prompt?.includes('bottom of the stack')) {
      drew = true
      assert.equal(aniccam.installed, g.serial)
      assert.equal(event.zone, 'discard')
      assert.ok(event.marks.byGame)
      assert.equal(testing.counters.power, prior)
    }
    return pass(d)
  })
  assert.ok(drew)
  assert.equal(testing.counters.power, prior + 1)
})

test('Padma and Into the Depths charge Environmental Testing in time to pay for Bellona on the same run', () => {
  const g = fixture()
  g.active = 'runner'
  identity(g, 'captain_padma_isbister_intrepid_explorer')
  const testing = install(g, 'environmental_testing')
  install(g, 'cleaver')
  install(g, 'unity')
  assert.equal(testing.counters.power, 2)
  live(g, 'palisade', 'rd')
  const bellona = add(g, 'bellona', 'deck')
  g.runner.credits = 2 // One for the event, one for Cleaver.
  exercise(g.play(add(g, 'into_the_depths')), (d) =>
    pick(d, 'R&D', testing, /^Fully break/, /^Approach/, /^Charge/, /^Steal Bellona/),
  )
  assert.equal(testing.zone, 'discard')
  assert.ok(g.runner.scored.includes(bellona))
  assert.equal(g.runner.credits, 4)
})
