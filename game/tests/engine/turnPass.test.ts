import assert from 'node:assert/strict'
import test from 'node:test'
import type { Match } from '../../engine.ts'
import { add, fixture, install, live, step } from '../rulings/corpRulingsHelpers.ts'

function opening(root = 'nico_campaign', tool = 'self_modifying_code', credits = 10) {
  const g = fixture(true)
  g.corp.credits = credits
  if (root) install(g, root, 'new')
  if (tool) install(g, tool)
  if (tool === 'simulchip') install(g, 'rezeki')
  step(g, 'keep')
  step(g, 'keep')
  return g
}

function choose(g: Match, kind: string, keep = false) {
  const v = g.project(g.actingSeat)
  const a = v.actions.find(a => a.kind === kind)
  assert.ok(a, kind + ' at ' + v.side + ' ' + v.phase)
  if (keep) assert.equal(a.keepTurnPass, true)
  return g.record(v.side, a.key, keep ? { keepTurnPass: true } : {})
}

function finish(g: Match) {
  const side = g.active
  while (g[side].clicks) choose(g, 'credit')
  const input = choose(g, 'end-turn')
  if (side === 'corp' && g.project(side).phase === 'choice') return choose(g, 'select')
  return input
}

test('Kept passes repeat by seat and turn owner, still draw, carry to Respond and replay privately', () => {
  const g = opening(), restored = opening(), normal = opening()
  const replay = (kind: string, keep = false) => {
    const side = g.actingSeat, input = choose(g, kind, keep)
    restored.resume(side, JSON.parse(JSON.stringify(input)))
    assert.equal(g.recoveryDigest(), restored.recoveryDigest())
    return input
  }
  assert.ok(!g.project('omni').actions.some(a => a.keepTurnPass))
  assert.ok(!g.project('runner').prepare?.actions.some(a => a.keepTurnPass))
  replay('continue', true)
  assert.ok(!choose(normal, 'continue').route.some(([site]) => site === 'keep/turn'))
  for (const seat of ['runner', 'omni', 'spectator'] as const)
    assert.deepEqual(g.project(seat), normal.project(seat))
  assert.deepEqual(g.project('corp').turnPasses, ['corp'])
  replay('continue', true)
  choose(normal, 'continue')
  assert.deepEqual(g.project('spectator'), normal.project('spectator'))
  assert.deepEqual(g.project('omni'), normal.project('omni'))

  for (let i = 0; i < 3; i++) {
    while (g.corp.clicks) replay('credit')
    replay('end-turn')
    replay('select')
    if (!i) {
      assert.equal(g.project('runner').window, 'start-window')
      replay('continue', true)
    }
    assert.deepEqual(g.project('runner').turnPasses, ['corp', 'runner'])
    assert.equal(g.project('runner').phase, 'action')
    while (g.runner.clicks) replay('credit')
    const deck = g.corp.deck.length
    const input = replay('end-turn')
    assert.equal(input.route.filter(([site, kept]) => site === 'pass/turn' && kept).length, 2)
    assert.equal(g.frame().reversible, false)
    assert.equal(g.corp.deck.length, deck - 1)
    assert.equal(g.project('corp').phase, 'action')
    assert.deepEqual(g.project('corp').turnPasses, ['corp'])
    assert.ok(g.project('runner').responses?.some(a => a.id === 'self_modifying_code'))
  }
})

test('Only an eligible pass opts in, and either seat can forget it between turns without creating another', () => {
  const g = opening()
  const rez = g.project('corp').actions.find(a => a.kind === 'rez')!
  const before = g.recoveryDigest()
  assert.throws(() => g.record('corp', rez.key, { keepTurnPass: true }))
  assert.throws(() => g.record('corp', 'hold', { keepTurnPass: true }))
  assert.throws(() => g.record('runner', 'forget-turn/corp'))
  assert.equal(g.recoveryDigest(), before)
  choose(g, 'continue', true)
  choose(g, 'continue', true)
  const menu = g.menu()
  g.applyTiming({ side: 'runner', settings: {}, forget: { corp: ['corp'] } })
  assert.deepEqual(g.menu(), menu)
  assert.equal(g.project('corp').turnPasses, undefined)
  assert.deepEqual(g.project('runner').turnPasses, ['corp'])
  g.applyTiming({ side: 'runner', settings: {}, forget: { runner: ['corp'] } })
  assert.equal(g.project('runner').turnPasses, undefined)
  finish(g)
  choose(g, 'continue')
  finish(g)
  assert.equal(g.project('corp').window, 'start-window')
  choose(g, 'continue')
  assert.equal(g.project('runner').window, 'start-window')
})

test('A facedown agenda and Nico renew the same bluff at a new public rez price', () => {
  for (const root of ['offworld_office', 'nico_campaign']) {
    const g = opening(root, '', 0)
    assert.deepEqual(g.project('corp').actions.map(a => a.kind), ['continue'])
    choose(g, 'continue', true)
    finish(g)
    finish(g)
    assert.equal(g.actingSeat, 'corp')
    assert.equal(g.project('corp').window, 'start-window')
    assert.equal(g.project('corp').turnPasses, undefined)
    assert.equal(g.project('corp').actions.some(a => a.kind === 'rez'), root === 'nico_campaign')
  }
})

test('New bad publicity can open a score without another advancement', () => {
  const g = fixture(true)
  g.corp.credits = 10
  install(g, 'regulatory_capture', 'new').counters.advancement = 5
  step(g, 'keep')
  step(g, 'keep')
  assert.ok(!g.project('corp').actions.some(a => a.kind === 'score'))
  choose(g, 'continue', true)
  finish(g)
  g.corp.badPub++
  finish(g)
  assert.equal(g.project('corp').window, 'start-window')
  assert.ok(g.project('corp').actions.some(a => a.kind === 'score'))
})

test('A queued Ask, manual timing, Hold or an intervening Corp rez overrides an otherwise identical pass', () => {
  for (const mode of ['ask', 'manual', 'hold', 'rez']) {
    const g = opening()
    choose(g, 'continue')
    choose(g, 'continue', true)
    finish(g)
    choose(g, 'continue')
    finish(g)
    assert.equal(g.actingSeat, 'corp')
    assert.deepEqual(g.project('runner').turnPasses, ['corp'])
    const ask = g.project('runner').prepare!.actions.find(a => a.kind === 'ask')!
    if (mode !== 'rez') g.applyTiming({ side: 'runner', settings:
      mode === 'ask' ? { prepared: ask.key } : mode === 'manual' ? { manualWindows: true } : { holding: true },
    })
    choose(g, mode === 'rez' ? 'rez' : 'continue')
    assert.equal(g.actingSeat, 'runner', mode)
    const v = g.project('runner')
    assert.equal(v.window, 'start-window', mode)
    assert.equal(v.turnPasses, undefined)
    assert.ok(v.actions.some(a => a.id === 'self_modifying_code'))
    if (mode === 'manual') assert.ok(!v.actions.some(a => a.keepTurnPass))
    assert.equal(g.corp.hand.length, 5)
  }
})

test('A new public installation target, stack change, spent first use or turn-start danger reopens priority', () => {
  for (const change of ['target', 'shuffle', 'used', 'damage']) {
    const g = opening('', change === 'target' ? 'simulchip' : 'prognostic_q_loop')
    choose(g, 'continue', true)
    finish(g)
    choose(g, 'continue')
    if (change === 'target') add(g, 'leech', 'discard')
    if (change === 'shuffle') g.shuffle('runner')
    if (change === 'used') g.rig[0].marks.used = g.serial
    if (change === 'damage') live(g, 'reaper_function')
    finish(g)
    assert.equal(g.project('runner').window, 'start-window', change)
    assert.equal(g.project('runner').turnPasses, undefined)
    assert.equal(g.corp.hand.length, 5)
  }
})
