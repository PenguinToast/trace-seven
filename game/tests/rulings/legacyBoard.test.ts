import test from 'node:test'
import assert from 'node:assert/strict'
import { registry } from '../../registry.ts'
import { forfeit } from '../../engine/agenda.ts'
import {
  add,
  live,
  install,
  agenda,
  scored,
  exercise,
  use,
  run,
  pass,
  pick,
  idx,
  board,
  yes,
} from './legacyBoardHelpers.ts'

test('NRDB 9 · Negative points qualify Iain even at zero Corp points', () => {
  const g = board()
  exercise(g.access(add(g, 'shi_kyu', 'discard')), d => pick(d, '1', /−1 agenda point/))
  assert.equal(g.runner.points, -1)
  exercise(g.emit('turnStart'), pass)
  assert.equal(g.runner.credits, 32)
})
test('NRDB 17 575 576 · Trashing Crisium during a normal breach does not enable Emergency Shutdown', () => {
  const g = board()
  live(g, 'ice_wall', 'rd')
  const grid = live(g, 'crisium_grid', 'hq'),
    a = add(g, 'hostile_takeover')
  exercise(g.makeRun('hq'), d => (d.phase === 'access' ? pick(d, /^Trash/i) : pass(d)))
  assert.equal(grid.zone, 'discard')
  assert.ok(g.runner.scored.includes(a))
  assert.ok(!g.canPlay(add(g, 'emergency_shutdown')))
})
test('NRDB 495 · Crisium stops the Jailbreak access bonus', () => {
  const g = board()
  live(g, 'crisium_grid', 'rd')
  const a = add(g, 'hostile_takeover', 'deck')
  add(g, 'hedge_fund', 'deck')
  exercise(g.play(add(g, 'jailbreak')), d => (idx(d, 'R&D') >= 0 ? pick(d, 'R&D') : pass(d)))
  assert.ok(!g.flags.success)
  assert.equal(a.zone, 'deck')
})
test('NRDB 578 579 · Sneakdoor checks Crisium both before redirection and at the destination', () => {
  for (const server of ['hq', 'archives']) {
    const g = board()
    const hq = add(g, 'hostile_takeover'),
      archives = add(g, 'project_atlas', 'discard')
    live(g, 'crisium_grid', server)
    use(g, install(g, 'sneakdoor_beta'))
    assert.ok(!g.flags.success)
    assert.deepEqual(g.runner.scored, [server === 'hq' ? hq : archives])
  }
})
test('NRDB 20 · DZMZ adds memory to the value set by Ekomind', () => {
  const g = board()
  install(g, 'ekomind')
  install(g, 'dzmz_optimizer')
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  assert.equal(g.maxMemory(), 6)
})
test('NRDB 22 · Glenn Station hosts only for a click and drops its cargo on forfeit', () => {
  const g = board()
  g.active = 'corp'
  const t = add(g, 'hedge_fund'),
    a = agenda(g, 'glenn_station')
  exercise(g.score(a))
  assert.equal(t.zone, 'hand')
  use(g, a, d => pick(d, t))
  assert.equal(t.host, a)
  exercise(forfeit(g, a))
  assert.equal(t.zone, 'discard')
})
test('NRDB 26 · The Twins force Archer before any opportunity to jack out', () => {
  const g = board()
  live(g, 'the_twins', 'rd')
  scored(g, 'hostile_takeover')
  const archer = live(g, 'archer', 'rd'),
    copy = add(g, 'archer')
  const r = run(g)
  r.phase = 'movement'
  exercise(g.emit('passIce', archer), d => {
    assert.ok(!d.options.some(o => o.label === 'Jack out'))
    return idx(d, copy) >= 0 ? pick(d, copy) : pass(d)
  })
  assert.equal(copy.zone, 'discard')
  assert.ok(r.ended)
})
test('NRDB 27 · Edward Kim uses his first operation in Archives', () => {
  const g = board('edward_kim_humanitys_hammer')
  exercise(g.access(add(g, 'hedge_fund', 'discard')), pass)
  const next = add(g, 'hedge_fund')
  exercise(g.access(next), pass)
  assert.equal(next.zone, 'hand')
})
test('NRDB 32 · Turntable leaves counters and hosted cards on an inactive exchanged agenda', () => {
  const g = board(),
    t = install(g, 'turntable')
  const b = scored(g, 'the_basalt_spire', 2),
    cargo = add(g, 'hedge_fund')
  g.host(b, cargo, false)
  exercise(g.access(add(g, 'hostile_takeover')), d => (d.focus === t ? pick(d, b) : pass(d)))
  assert.ok(g.runner.scored.includes(b))
  assert.equal(cargo.host, b)
  assert.equal(b.counters.agenda, 2)
  assert.ok(!g.activeCards('runner').includes(b))
})
test('NRDB 36 · Salsette Slums removes the access, leaving Maw eligible', () => {
  const g = board()
  install(g, 'salsette_slums')
  install(g, 'maw')
  const h = add(g, 'hedge_fund'),
    a = live(g, 'pad_campaign')
  exercise(g.makeRun(a.server!), d => (idx(d, /Remove from game/) >= 0 ? pick(d, /Remove from game/) : pass(d)))
  assert.ok(a.marks.removed)
  assert.equal(h.zone, 'discard')
})
test('NRDB 38 · Both Bifrost and 24/7 repeat NEXT Wave damage', () => {
  const g = board()
  g.active = 'corp'
  const w = scored(g, 'next_wave_2')
  live(g, 'next_bronze', 'rd')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  const b = agenda(g, 'bifrost_array')
  exercise(g.score(b), d => pick(d, w, 'Yes'))
  assert.equal(g.runner.core, 1)
  exercise(g.play(add(g, '24_7_news_cycle')), d => pick(d, b, w, 'Yes'))
  assert.equal(g.runner.core, 2)
})
test('NRDB 56 · Preventing the expose still allows the GPI jack out', () => {
  const g = board(),
    tap = install(g, 'gpi_net_tap')
  const ice = install(g, 'ice_wall', 'rd'),
    loyalty = live(g, 'zaibatsu_loyalty')
  exercise(g.makeRun('rd'), d => (d.focus === loyalty ? 1 : yes(d)))
  assert.equal(loyalty.zone, 'discard')
  assert.ok(!g.flags['exposedBy:' + ice.uid])
  assert.equal(tap.zone, 'discard')
  assert.ok(!g.flags.success)
})
test('NRDB 58 978 · Mirror respects both actual spending and the current capacity of Pheromones', () => {
  const g = board('whizzard_master_gamer'),
    w = g.runner.identity
  const temple = live(g, 'mumba_temple'),
    p = install(g, 'pheromones')
  install(g, 'mirror')
  const r = run(g)
  r.server = 'hq'
  p.counters.virus = p.counters.credit = 1
  exercise(g.fund('runner', 1, { purpose: 'ability', target: p }), d => pick(d, p))
  assert.equal(p.counters.credit, 0)
  p.counters.virus = 0
  r.server = 'rd'
  w.counters.credit = 2
  temple.counters.credit = 1
  exercise(g.emit('success'), d => {
    assert.ok(idx(d, p) < 0)
    return pick(d, temple)
  })
  assert.equal(temple.counters.credit, 2)
  p.counters.virus = 2
  exercise(g.emit('success'), d => pick(d, p))
  assert.equal(p.counters.credit, 1)
  exercise(g.emit('success'), d => {
    assert.ok(idx(d, p) < 0)
    return pick(d, w)
  })
  assert.equal(w.counters.credit, 3)
})
test('NRDB 62 · Georgia moves only to existing servers', () => {
  const g = board(),
    p = live(g, 'georgia_emelyov', 'hq')
  use(g, p, d => {
    assert.ok(!d.options.some(o => /new remote/i.test(o.label)))
    return pick(d, 'R&D')
  })
  assert.equal(p.server, 'rd')
})
test('NRDB 89 · Obelus counts repeated accesses and accesses outside the attacked server', () => {
  const g = board(),
    h = add(g, 'hedge_fund')
  install(g, 'obelus')
  const r = run(g)
  r.server = 'hq'
  r.successful = true
  g.flags['success:hq'] = 1
  for (const p of [h, h, add(g, 'hedge_fund', 'discard')]) exercise(g.access(p), pass)
  exercise(g.emit('runEnd'), pass)
  assert.equal(g.runner.hand.length, 3)
})
test('NRDB 96 · Kusanagi can spend on unrezzed ice even without a rezzed alternative', () => {
  const g = board(),
    k = scored(g, 'project_kusanagi', 1),
    t = install(g, 'ice_wall', 'hq')
  const r = run(g)
  assert.ok(registry[k.id].abilities!(g, k, 'corp', 'action').length)
  use(g, k, d => pick(d, t))
  assert.equal(k.counters.agenda, 0)
  assert.ok(!r.gainedSubs?.[t.uid])
})
test('NRDB 103 · Gauntlet counts derezzed broken ice still protecting HQ', () => {
  const g = board(),
    w = live(g, 'ice_wall', 'hq')
  install(g, 'the_gauntlet')
  const r = run(g)
  r.server = 'hq'
  r.flags['broken:' + w.uid] = 1
  w.rezzed = false
  assert.equal(g.mod('access'), 1)
  exercise(g.trash(w))
  assert.equal(g.mod('access'), 0)
})
test('NRDB 114 · Şifr never raises strength or lowers Lotus Field. Losing Wraparound’s bonus leaves zero', () => {
  const g = board()
  install(g, 'sifr')
  for (const id of ['lotus_field', 'architect', 'wraparound']) {
    const t = live(g, id, 'rd'),
      r = run(g)
    r.ice = t
    if (id === 'architect') r.boosts[t.uid] = -4
    const old = g.strength(t)
    exercise(g.emit('encounter', t), yes)
    if (id === 'wraparound') {
      assert.equal(g.strength(t), 0)
      install(g, 'paperclip')
      assert.equal(g.strength(t), 0)
    } else {
      assert.equal(g.strength(t), old)
      assert.equal(g.handSize('runner'), 5)
    }
  }
})
test('NRDB 971 · Sandburg modifies Bulwark after Şifr sets its strength', () => {
  const g = board()
  install(g, 'faust')
  install(g, 'sifr')
  live(g, 'sandburg')
  const t = live(g, 'bulwark', 'rd')
  g.corp.credits = 14
  run(g).ice = t
  exercise(g.emit('encounter', t), yes)
  assert.equal(g.strength(t), 2)
  exercise(registry[t.id].encounter!(g, t))
  assert.equal(g.corp.credits, 16)
  assert.equal(g.strength(t), 3)
})
