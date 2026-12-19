import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { playedMove, validPlaybackMove } from '../../engine/playbackMove.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import { add, dynamic, fixture, label, next, options, play, put, rez, run, use } from '../rulings/rigCases.ts'
import { reopen } from './restore.ts'

test('Pelangi retains a pending older subtype menu and new matches can choose NEXT for one encounter', () => {
  for (const legacy of [false, true]) {
    const puzzle = {
      ...findPuzzle('pressure-test')!, clicks: 3, runner: { ...findPuzzle('pressure-test')!.runner, credits: 12 },
      rig: [{ id: 'pelangi', counters: { virus: 2 } }, 'sadyojata'],
      servers: [{ id: 'hq', ice: ['eli_1_0'], root: [] }],
    }
    const { corp, runner } = puzzleDecks(puzzle)
    const g = new Match('pelangi-types', corp, runner, undefined, puzzle)
    if (legacy) Object.assign(g, { cardPoolVersion: 4 })
    const actions = () => g.project('runner').actions
    g.apply('runner', actions().find(a => a.kind === 'run' && a.server === 'hq')!.key)
    g.apply('runner', actions().find(a => a.id === 'pelangi')!.key)
    assert.equal(actions().length, legacy ? 11 : 21)
    const back = reopen(g)
    assert.deepEqual(back.project('runner').actions, actions())
    const selected = actions().find(a => a.label === (legacy ? 'sentry' : 'NEXT'))!
    const move = playedMove(back.project('runner'), selected.key)
    assert.ok(validPlaybackMove(move))
    back.apply('runner', selected.key)
    const ice = back.run!.ice!
    assert.ok(back.subtype(ice, legacy ? 'sentry' : 'next'))
    const full = back.project('runner').actions.find(a => a.id === 'sadyojata' && a.dynamic === 'auto-pump-and-break')
    assert.ok(full)
    back.apply('runner', full.key)
    while (back.run?.phase === 'encounter-ice') {
      const seat = back.project('runner').decision
      back.apply(seat, back.project(seat).actions.find(a => a.kind === 'continue')!.key)
    }
    assert.ok(!back.subtype(ice, legacy ? 'sentry' : 'next'))
  }
})

test('Aumakua gains strength from both exposure and a clean breach, but not a stolen agenda', () => {
  const g = fixture(), p = put(g, 'aumakua')
  const asset = put(g, 'pad_campaign', 'new')
  play(g.play(add(g, 'infiltration')), d => {
    const i = label(d, /Expose/)
    return i >= 0 ? i : next(d)
  })
  assert.equal(asset.rezzed, false)
  assert.equal(g.strength(p), 1)
  add(g, 'offworld_office')
  play(g.makeRun('hq'))
  assert.equal(g.runner.points, 2)
  assert.equal(g.strength(p), 1)
  play(g.makeRun('rd'))
  assert.equal(g.strength(p), 2)
})

test('Baba Yaga accepts multiple non-AI breakers and Leprechaun exempts its two hosted programs from memory', () => {
  for (const id of ['baba_yaga', 'leprechaun']) {
    const g = fixture(), daemon = put(g, id)
    for (const program of ['corroder', 'unity', 'crypsis']) {
      const p = add(g, program)
      play(g.install(p), d => {
        const i = d.options.findIndex(o => o.card === daemon.uid)
        return i >= 0 ? i : next(d)
      })
      assert.equal(p.zone, 'installed')
      assert.equal(p.host, program === 'crypsis' ? undefined : daemon)
    }
    assert.equal(g.memory(), id === 'leprechaun' ? 2 : 4)
  }
})

test('Cordyceps may spend the last Hivemind virus to swap two ice without spending its own', () => {
  const g = fixture(), hive = put(g, 'hivemind'), p = put(g, 'cordyceps')
  const a = put(g, 'wall_of_static', 'hq'), b = put(g, 'tithe', 'rd')
  play(g.makeRun('hq'), d => {
    const i = d.focus === p && d.options.findIndex(o => [a.uid, b.uid, hive.uid].includes(o.card!))
    return typeof i === 'number' && i >= 0 ? i : next(d)
  })
  assert.deepEqual([a.server, b.server], ['rd', 'hq'])
  assert.equal(hive.counters.virus, 0)
  assert.equal(p.counters.virus, 2)
})

test('A central success charges Datasucker and Leech. Each weakens ice only for this encounter', () => {
  for (const id of ['datasucker', 'leech']) {
    const g = fixture(), p = put(g, id)
    play(g.makeRun('rd'))
    assert.equal(p.counters.virus, 1)
    const ice = rez(g, 'wall_of_static'), r = run(g, ice)
    r.phase = 'encounter-ice'
    use(g, p, r.phase)
    assert.equal(g.strength(ice), 2)
    assert.equal(p.counters.virus, 0)
    run(g, ice)
    assert.equal(g.strength(ice), 3)
  }
})

test('D4v1d breaks strong ice but is useless if the ice falls below five', () => {
  const g = fixture(), p = put(g, 'd4v1d'), ice = rez(g, 'janus_1_0')
  const r = run(g, ice)
  r.phase = 'encounter-ice'
  assert.equal(p.counters.power, 3)
  r.boosts[ice.uid] = -3 // Printed strength 8.
  use(g, p, r.phase)
  assert.equal(p.counters.power, 2)
  assert.equal(r.subs[0].by, p)
  r.boosts[ice.uid]--
  assert.equal(options(g, p, r.phase).length, 0)
})

test('Deep Thought checks three virus counters and reveals the top card privately without moving it', () => {
  const g = fixture(), p = put(g, 'deep_thought')
  const top = add(g, 'offworld_office', 'deck')
  const peeked = (seat: 'runner' | 'corp') => g.project(seat).events?.some(e => e.kind === 'look' && e.ids.includes(top.id))
  p.counters.virus = 2
  play(g.emit('turnStart'))
  assert.ok(!peeked('runner'))
  p.counters.virus++
  play(g.emit('turnStart'))
  assert.ok(peeked('runner'))
  assert.ok(!peeked('corp'))
  assert.equal(g.corp.deck[0], top)
})

test('Tapwrm and Egret enforce central success and a rezzed ice host, respectively', () => {
  const g = fixture(), worm = add(g, 'tapwrm'), egret = add(g, 'egret')
  const ice = put(g, 'wall_of_static', 'hq')
  assert.ok(!g.canInstall(egret))
  assert.ok(!g.canInstall(worm))
  play(g.rez(ice))
  play(g.makeRun('archives'))
  for (const p of [worm, egret]) {
    assert.ok(g.canInstall(p))
    play(g.install(p))
    assert.equal(p.zone, 'installed')
  }
  assert.equal(egret.host, ice)
})

test('Plague places two virus counters only at the selected server', () => {
  const g = fixture(), p = put(g, 'plague', undefined, d => label(d, /^Archives$/))
  play(g.makeRun('hq'))
  assert.equal(p.counters.virus ?? 0, 0)
  play(g.makeRun('archives'))
  assert.equal(p.counters.virus, 2)
})

test('Trypano also checks counters gained through another virus. Exer leaves on a purge', () => {
  const g = fixture(), ice = rez(g, 'wall_of_static'), p = put(g, 'trypano'), exer = put(g, 'exer')
  p.counters.virus = 4
  play(g.emit('weakHost'))
  assert.equal(ice.zone, 'installed')
  put(g, 'hivemind')
  play(g.emit('weakHost'))
  assert.equal(ice.zone, 'discard')
  assert.equal(p.zone, 'discard')
  play(g.emit('purge'))
  assert.equal(exer.zone, 'discard')
})

test('Multithreader funds program abilities but cannot pay installation or hardware abilities', () => {
  const g = fixture(), bank = put(g, 'multithreader'), p = put(g, 'study_guide'), hw = put(g, 'desperado')
  g.runner.credits = 0
  assert.equal(g.money('runner', 'ability', hw), 0)
  assert.equal(g.money('runner', 'install', p), 0)
  assert.equal(g.money('runner', 'ability', p), 2)
  use(g, p)
  assert.equal(bank.counters.credit, 0)
  assert.equal(g.strength(p), 1)
})

test('Heap breakers only install on the matching encounter, paying the install cost before the combined ability', () => {
  for (const [id, host, other, cost] of [
    ['mkultra', 'cobra', 'ice_wall', 2], ['black_orchestra', 'enigma', 'ice_wall', 3],
    ['paperclip', 'ice_wall', 'enigma', 4],
  ] as const) {
    const g = fixture(), p = add(g, id, 'discard')
    const ice = rez(g, host), wrong = rez(g, other, 'rd')
    run(g, wrong).phase = 'encounter-ice'
    play(g.emit('encounter', wrong))
    assert.equal(p.zone, 'discard', id)
    const r = run(g, ice)
    r.phase = 'encounter-ice'
    play(g.emit('encounter', ice))
    assert.equal(p.zone, 'installed', id)
    assert.equal(g.runner.credits, 30 - cost, id)
    use(g, p, r.phase)
    assert.equal(g.runner.credits, 30 - cost - (id === 'paperclip' ? 1 : 3), id)
    assert.ok(r.subs.every(s => s.by === p), id)
  }
})

test('Crypsis can spend a click to survive one break but trashes itself after the next encounter', () => {
  const g = fixture(), p = put(g, 'crypsis')
  rez(g, 'ice_wall')
  use(g, p)
  assert.equal(g.runner.clicks, 3)
  assert.equal(p.counters.virus, 1)
  play(g.makeRun('hq'), dynamic)
  assert.equal(p.zone, 'installed')
  assert.equal(p.counters.virus, 0)
  play(g.makeRun('hq'), dynamic)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.credits, 26)
})

test('Chameleon applies the chosen subtype, returns to grip, and can choose a different subtype', () => {
  const g = fixture(), ice = rez(g, 'cobra')
  const p = put(g, 'chameleon', undefined, d => label(d, /sentry/i))
  const r = run(g, ice)
  r.phase = 'encounter-ice'
  assert.ok(options(g, p, r.phase).length)
  use(g, p, r.phase)
  assert.equal(r.subs[0].by, p)
  g.run = undefined
  play(g.emit('turnEnd'))
  assert.equal(p.zone, 'hand')
  play(g.install(p), d => label(d, /barrier/i))
  run(g, ice).phase = r.phase
  assert.ok(!options(g, p, r.phase).length)
})

test('A charged breaker and Takobi independently grow after a complete break', () => {
  for (const [id, target, cost] of [['nfr', 'ice_wall', 1], ['sunya', 'tithe', 2]] as const) {
    const g = fixture(), p = put(g, id), other = put(g, 'takobi'), ice = rez(g, target)
    ice.card = { ...ice.card, strength: 1 }
    for (let i = 1; i <= 2; i++) {
      play(g.makeRun('hq'), dynamic)
      assert.equal(p.counters.power, i)
      assert.equal(g.strength(p), 1 + i)
      assert.equal(other.counters.power, i)
    }
    assert.equal(g.runner.credits, 30 - 2 * g.subs(ice).length * cost)
    const r = run(g, ice)
    r.phase = 'encounter-ice'
    use(g, other, r.phase)
    assert.equal(g.strength(p), 6)
    assert.equal(other.counters.power, 0)
  }
})

test('Puffer changes both strength and memory as the Runner adds and removes power', () => {
  const g = fixture(), p = put(g, 'puffer')
  use(g, p)
  assert.deepEqual([g.strength(p), g.memory(), g.runner.clicks], [3, 2, 3])
  use(g, p, 'action', () => 1)
  assert.deepEqual([g.strength(p), g.memory(), g.runner.clicks], [2, 1, 2])
})

test('The program lock from Vikram blocks Deus X from preventing subsequent net damage', () => {
  const g = fixture(), p = put(g, 'deus_x'), ice = rez(g, 'vikram_1_0')
  const grip = add(g, 'sure_gamble')
  run(g, ice).phase = 'encounter-ice'
  play(g.fireSub(ice, g.subs(ice)[0]))
  play(g.damage(1, 'net', ice), d => d.options.length - 1)
  assert.equal(p.zone, 'installed')
  assert.equal(grip.zone, 'discard')
})

test('Mū Safecracker can spend two stealth on a successful R&D run, but never pool credits', () => {
  for (const stealth of [1, 2]) {
    const g = fixture()
    put(g, 'mu_safecracker')
    const toolkit = put(g, 'penumbral_toolkit')
    toolkit.counters.credit = stealth
    const r = run(g, undefined, 'rd')
    play(g.emit('success'))
    assert.equal(r.flags['bonus:rd'] ?? 0, stealth === 2 ? 1 : 0)
    assert.equal(toolkit.counters.credit ?? 0, stealth === 2 ? 0 : 1)
    assert.equal(g.runner.credits, 30)
  }
})

test('Malandragem spends at most one counter per turn, or leaves to bypass stronger ice at Threat 4', () => {
  for (const threat of [false, true]) {
    const g = fixture(), p = put(g, 'malandragem'), ice = rez(g, 'wall_of_static')
    function trigger() {
      const r = run(g, ice)
      r.phase = 'encounter-ice'
      play(g.emit('encounter', ice), d => {
        const i = label(d, /^(Spend|Remove)/)
        return i < 0 ? next(d) : i
      })
      return !!r.flags.bypass
    }
    assert.ok(trigger())
    assert.equal(p.counters.power, 1)
    assert.ok(!trigger())
    if (threat) {
      ice.card = { ...ice.card, strength: 7 }
      g.corp.points = 4
    } else g.serial++
    assert.ok(trigger())
    assert.equal(p.marks.removed, 1)
  }
})

function babaRun(version: number, ice: string, hosted: string[]) {
  const base = findPuzzle('pressure-test')!
  const puzzle = {
    ...base, clicks: 3, runner: { ...base.runner, credits: 8 },
    rig: [{ id: 'baba_yaga', hosted }],
    servers: [{ id: 'hq', ice: [ice], root: [] }],
  }
  const { corp, runner } = puzzleDecks(puzzle)
  const g = new Match('baba-options', corp, runner, undefined, puzzle)
  Object.assign(g, { cardPoolVersion: version })
  g.upgradeMenu('baba-options', 0)
  const actions = () => g.project('runner').actions
  g.apply('runner', actions().find(a => a.kind === 'run' && a.server === 'hq')!.key)
  return { g, actions }
}

test('Baba Yaga distinguishes equal-price boosts with different duration after reopening the run', () => {
  for (const version of [4, 5]) {
    const { g, actions } = babaRun(version, 'ice_wall', ['corroder', 'gordian_blade'])
    const grants = actions().filter(a => a.id === 'baba_yaga')
    assert.equal(grants.length, 2)
    assert.notEqual(grants[0].key, grants[1].key)
    const strengths = grants.map(offer => {
      const back = reopen(g)
      assert.deepEqual(back.menu(), g.menu())
      back.apply('runner', offer.key)
      const p = back.rig.find(p => p.id === 'baba_yaga')!
      assert.equal(back.runner.credits, 7)
      return back.strength(p)
    })
    assert.deepEqual(strengths.sort(), [0, 1])
  }
})

test('A copied strength boost cannot stand in for the same breaker’s trash-to-bypass ability', () => {
  for (const version of [4, 5]) {
    const { g, actions } = babaRun(version, 'enigma', ['abagnale'])
    while (g.run?.phase === 'initiation' || g.run?.phase === 'approach-ice')
      g.apply('runner', actions().find(a => a.kind === 'continue')!.key)
    const grants = actions().filter(a => a.id === 'baba_yaga')
    assert.equal(grants.length, 2)
    assert.deepEqual(reopen(g).menu(), g.menu())
    const boost = grants.find(a => a.creditCost === 2)!
    g.apply('runner', boost.key)
    const p = g.rig.find(p => p.id === 'baba_yaga')!
    assert.equal(g.strength(p), 2)
    assert.equal(g.runner.credits, 6)
    const bypass = actions().find(a => a.id === p.id && /bypass/i.test(a.label))
    assert.ok(bypass)
    g.apply('runner', bypass.key)
    assert.equal(p.zone, 'discard')
    assert.equal(g.runner.credits, 6)
  }
})
