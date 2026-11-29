import test from 'node:test'
import assert from 'node:assert/strict'
import { purge } from '../../engine/cards/shared/ice.ts'
import { add, fixture, next, options, play, put, rez, run, use } from '../rulings/rigCases.ts'

test('Paywall takes its encounter credit before the Runner can pay the subroutine', () => {
  for (const pool of [1, 2]) {
    const g = fixture()
    rez(g, 'paywall')
    g.runner.credits = pool
    play(g.makeRun('hq'))
    assert.equal(g.runner.credits, 0)
    assert.equal(!!g.flags.success, pool === 2)
  }
})

test('Vertigo locks stealing and trashing on the last click. The lock expires after the run', () => {
  const g = fixture()
  rez(g, 'vertigo')
  const agenda = add(g, 'offworld_office')
  const upgrade = put(g, 'manegarm_skunkworks', 'hq')
  g.runner.clicks = 1
  play(g.makeRun('hq'))
  assert.equal(g.runner.clicks, 0)
  assert.equal(agenda.zone, 'hand')
  assert.equal(upgrade.zone, 'installed')
  g.runner.clicks = 2
  play(g.makeRun('hq'), d => {
    const trash = d.options.findIndex(o => o.label.startsWith('Trash ·'))
    return trash >= 0 ? trash : next(d)
  })
  assert.equal(agenda.zone, 'scored')
  assert.equal(upgrade.zone, 'discard')
})

test('Congratulations pays both players on firing and only the Corp on passing', () => {
  const g = fixture()
  rez(g, 'congratulations')
  play(g.makeRun('hq'))
  assert.equal(g.corp.credits, 33)
  assert.equal(g.runner.credits, 31)
  play(g.play(add(g, 's_dobrado')))
  assert.equal(g.corp.credits, 34)
})

test('Phoneutria checks the grip after its two damage subroutines', () => {
  for (const size of [5, 6]) {
    const g = fixture()
    rez(g, 'phoneutria')
    for (let i = 0; i < size; i++) add(g, 'sure_gamble')
    play(g.makeRun('hq'))
    assert.equal(g.runner.hand.length, size - 2)
    assert.equal(g.runner.tags, size === 6 ? 1 : 0)
  }
})

test('Sandstone weakens on each encounter and recovers after a purge', () => {
  const g = fixture()
  const ice = rez(g, 'sandstone')
  const before = g.strength(ice)
  for (let i = 1; i <= 2; i++) {
    play(g.makeRun('hq'))
    assert.equal(ice.counters.virus, i)
    assert.equal(g.strength(ice), before - i)
  }
  play(purge(g, ice))
  assert.equal(g.strength(ice), before)
})

test('Attini forbids spending on all three subroutines at threat 3', () => {
  for (const points of [2, 3]) {
    const g = fixture()
    g.runner.points = g.runner.extraPoints = points
    rez(g, 'attini')
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    play(g.makeRun('hq'))
    assert.equal(g.runner.hand.length, points === 3 ? 0 : 3)
    assert.equal(g.money('runner'), points === 3 ? 30 : 24)
  }
})

test('Rezzing Pulse feeds Echo. Pulse counts both harmonic ice before Echo ends the run', () => {
  const g = fixture()
  const echo = rez(g, 'echo')
  const pulse = put(g, 'pulse', 'hq')
  put(g, 'echo', 'rd')
  play(g.makeRun('hq'), d => {
    const i = d.options.findIndex(o => o.kind === 'rez' && o.card === pulse.uid)
    return i >= 0 ? i : next(d)
  })
  assert.ok(pulse.rezzed)
  assert.equal(echo.counters.power, 2)
  assert.equal(g.subs(echo).length, 2)
  assert.equal(g.runner.credits, 28)
  assert.equal(g.runner.clicks, 2)
  assert.equal(g.flags.encounters, 2)
  assert.ok(!g.flags.success)
})

test('M.I.C. removes the last two clicks before ending the run', () => {
  const g = fixture()
  rez(g, 'm_i_c')
  g.runner.clicks = 2
  play(g.makeRun('hq'))
  assert.equal(g.runner.clicks, 0)
  assert.ok(!g.flags.success)
})

test('Grubber gives bad publicity only on a central. That credit can pay toward either toll', () => {
  const g = fixture()
  rez(g, 'grubber', 'new')
  assert.equal(g.corp.badPub, 0)
  rez(g, 'grubber')
  assert.equal(g.corp.badPub, 1)
  g.runner.credits = 5
  play(g.makeRun('hq'))
  assert.equal(g.flags.success, 1)
  assert.equal(g.runner.credits, 0)
})

test('Refusing Loot Box’s toll ends the run before the payout or self-trash', () => {
  const g = fixture()
  const ice = rez(g, 'loot_box')
  play(g.makeRun('hq'), d => d.prompt === 'Loot Box' ? 1 : next(d))
  assert.ok(!g.flags.success)
  assert.equal(ice.zone, 'installed')
  assert.equal(g.corp.credits, 30)
  assert.equal(g.runner.hand.length, 0)
})

test('Jaguarundi taxes a click at threat 4, then its tag enables core damage', () => {
  for (const points of [3, 4]) {
    const g = fixture()
    g.corp.points = g.corp.extraPoints = points
    rez(g, 'jaguarundi')
    add(g, 'sure_gamble')
    play(g.makeRun('hq'))
    assert.equal(g.runner.clicks, points === 4 ? 3 : 4)
    assert.equal(g.runner.tags, 1)
    assert.equal(g.runner.core, 1)
    assert.equal(g.runner.hand.length, 0)
  }
})

test('AirbladeX can interrupt a Threat 4 encounter ability only once it is active', () => {
  for (const id of ['jaguarundi', 'starlit_knight']) {
    for (const points of [3, 4]) {
      const g = fixture()
      const shield = put(g, 'airbladex_jsrf_ed')
      g.corp.points = g.corp.extraPoints = points
      g.runner.tags = 1
      rez(g, id)
      add(g, 'sure_gamble')
      play(g.makeRun('hq'))
      assert.equal(shield.counters.power, points === 4 ? 2 : 3)
      assert.equal(g.runner.clicks, 4)
      assert.equal(g.flags['success:hq'], 1)
    }
  }
})

test('Lamplighter can end the run with its own tag. Only the scored server loses its ice', () => {
  const g = fixture()
  const agenda = put(g, 'offworld_office', 'new')
  const ice = rez(g, 'lamplighter', agenda.server)
  const other = rez(g, 'lamplighter', 'hq')
  g.runner.credits = 2
  play(g.makeRun(agenda.server!))
  assert.equal(g.runner.tags, 1)
  assert.ok(!g.flags.success)
  g.active = 'corp'
  agenda.counters.advancement = g.advancement(agenda)
  play(g.score(agenda))
  assert.equal(ice.zone, 'discard')
  assert.equal(other.zone, 'installed')
})

test('Détente stealing from HQ outside a run also trashes the defending Lamplighter', () => {
  const g = fixture()
  const ice = rez(g, 'lamplighter')
  const console = put(g, 'detente')
  for (let i = 0; i < 2; i++) g.host(console, add(g, 'offworld_office'))
  use(g, console)
  assert.equal(g.runner.points, 2)
  assert.equal(ice.zone, 'discard')
})

test('Lethe gives one tag when the second break completes the encounter’s set of subroutines', () => {
  const g = fixture()
  const ice = rez(g, 'lethe')
  const breaker = put(g, 'mayfly')
  const r = run(g, ice)
  r.phase = 'encounter-ice'
  play(g.breakSubs(breaker, 1, true))
  assert.equal(g.runner.tags, 0)
  play(g.breakSubs(breaker, 1, true))
  assert.equal(g.runner.tags, 1)
})

test('Event Horizon can end the run on its own server even after both tolls have been paid', () => {
  const g = fixture()
  const ice = rez(g, 'event_horizon')
  const program = put(g, 'cleaver')
  run(g, undefined, 'rd')
  assert.equal(options(g, ice, 'approach-server').length, 0)
  const r = run(g, ice)
  play(g.encounterIce(ice))
  assert.equal(g.runner.credits, 24)
  assert.equal(program.zone, 'installed')
  assert.ok(!r.ended)
  r.phase = 'approach-server'
  use(g, ice, r.phase)
  assert.ok(r.ended)
  assert.equal(ice.zone, 'discard')
})

test('Lionsmane allows payment for the second hit and jacking out to avoid the third', () => {
  const g = fixture()
  rez(g, 'lionsmane')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  play(g.makeRun('hq'))
  assert.equal(g.runner.hand.length, 1)
  assert.equal(g.runner.credits, 27)
  assert.ok(!g.flags.success)
})

test('Envelopment loses a stop only on each Corp turn and trashes itself once empty', () => {
  const g = fixture()
  const ice = rez(g, 'envelopment')
  play(g.emit('turnStart'))
  assert.equal(g.subs(ice).length, 5)
  g.active = 'corp'
  for (let i = 1; i <= 4; i++) {
    play(g.emit('turnStart'))
    assert.equal(g.subs(ice).length, 5 - i)
  }
  g.active = 'runner'
  play(g.makeRun('hq'))
  assert.equal(ice.zone, 'discard')
  assert.equal(g.flags.success, 1)
})
