import { reopen } from './restore.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import type { Match } from '../../engine.ts'
import { windowAbilities } from '../../engine/actions.ts'
import { coversTurnPass, turnPassQuote } from '../../engine/turnPass.ts'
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
  return g.apply(v.side, a.key, keep ? { keepTurnPass: true } : {})
}

function finish(g: Match) {
  const side = g.active
  while (g[side].clicks) choose(g, 'credit')
  choose(g, 'end-turn')
  if (side === 'corp' && g.project(side).phase === 'choice') return choose(g, 'select')
}

test('Kept passes repeat by seat and turn owner, still draw, carry to Respond and stay private across restarts', () => {
  const g = opening(), normal = opening()
  let restored = reopen(g)
  const advance = (kind: string, keep = false) => {
    choose(g, kind, keep)
    choose(restored, kind, keep)
    assert.deepEqual(g.frame(), restored.frame())
    restored = reopen(restored)
  }
  assert.ok(!g.project('omni').actions.some(a => a.keepTurnPass))
  assert.ok(!g.project('runner').prepare?.actions.some(a => a.keepTurnPass))
  advance('continue', true)
  choose(normal, 'continue')
  assert.equal(normal.project('corp').turnPasses, undefined)
  for (const seat of ['runner', 'omni', 'spectator'] as const)
    assert.deepEqual(g.project(seat), normal.project(seat))
  assert.deepEqual(g.project('corp').turnPasses, ['corp'])
  advance('continue', true)
  choose(normal, 'continue')
  assert.deepEqual(g.project('spectator'), normal.project('spectator'))
  assert.deepEqual(g.project('omni'), normal.project('omni'))

  for (let i = 0; i < 3; i++) {
    while (g.corp.clicks) advance('credit')
    advance('end-turn')
    advance('select')
    if (!i) {
      assert.equal(g.project('runner').window, 'start-window')
      advance('continue', true)
    }
    assert.deepEqual(g.project('runner').turnPasses, ['corp', 'runner'])
    assert.equal(g.project('runner').phase, 'action')
    while (g.runner.clicks) advance('credit')
    const deck = g.corp.deck.length
    advance('end-turn')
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
  const before = g.frame()
  assert.throws(() => g.apply('corp', rez.key, { keepTurnPass: true }))
  assert.throws(() => g.apply('corp', 'hold', { keepTurnPass: true }))
  assert.throws(() => g.apply('runner', 'forget-turn/corp'))
  assert.deepEqual(g.frame(), before)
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

test('A kept pass survives reordered counter fields but reopens for a changed balance', () => {
  for (const change of ['order', 'balance', 'legacy']) {
    const g = opening('')
    const { counters } = g.rig[0]
    Object.assign(counters, { virus: 1, power: 2 })
    choose(g, 'continue', true)
    finish(g)
    choose(g, 'continue')
    if (change === 'legacy') {
      // A pass saved by the insertion-order writer on this same board.
      g['turnPasses']!.runner!.corp = 'ZDbAxQ9olvSl-yus8p72dQtTwVBrJhh-YkvASobmT8s'
    } else {
      delete counters.virus
      counters.virus = change === 'balance' ? 2 : 1
    }
    finish(g)
    assert.equal(g.project('runner').window === 'start-window', change === 'balance', change)
  }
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
    assert.deepEqual(g.project('corp').turnPasses, ['corp'])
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

test('Grip changes only interrupt a hidden root pass when they cross a scoring threshold', () => {
  for (const root of ['blood_in_the_water', 'nico_campaign']) {
    const g = fixture(true)
    g.corp.credits = 10
    install(g, root, 'new').counters.advancement = 3
    step(g, 'keep')
    step(g, 'keep')
    choose(g, 'continue', true)
    for (const grip of [4, 3]) {
      finish(g)
      g.move(g.runner.hand[0], 'discard')
      finish(g)
      assert.equal(g.runner.hand.length, grip)
      assert.equal(g.project('corp').window === 'start-window', grip === 3)
    }
    assert.equal(g.project('corp').actions.some(a => a.kind === 'score'), root === 'blood_in_the_water')
  }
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
    assert.deepEqual(v.turnPasses, ['corp'])
    assert.ok(v.actions.some(a => a.id === 'self_modifying_code'))
    if (mode === 'manual') assert.ok(!v.actions.some(a => a.keepTurnPass))
    assert.equal(g.corp.hand.length, 5)
  }
})

test('A new paid ability, stack change, spent first use or turn-start danger reopens priority', () => {
  for (const change of ['ability', 'shuffle', 'used', 'damage']) {
    const g = opening('', 'prognostic_q_loop')
    choose(g, 'continue', true)
    finish(g)
    choose(g, 'continue')
    if (change === 'ability') install(g, 'self_modifying_code')
    if (change === 'shuffle') g.shuffle('runner')
    if (change === 'used') g.rig[0].marks.used = g.serial
    if (change === 'damage') live(g, 'reaper_function')
    finish(g)
    if (change === 'damage') choose(g, 'choice')
    assert.equal(g.project('runner').window, 'start-window', change)
    assert.deepEqual(g.project('runner').turnPasses, ['corp'])
    assert.equal(g.corp.hand.length, 5)
  }
})

test('Simulchip keeps its pass through new heap and rig programs but a waived trash cost is a new offer', () => {
  const g = opening('', 'simulchip')
  const options = windowAbilities(g, 'runner', 'start-window')
  const quote = turnPassQuote(g, 'runner', options, 0)
  add(g, 'conduit', 'discard')
  g.flags.trashedProgram = 1
  assert.equal(coversTurnPass(quote, g, 'runner', options, 0), false)
  delete g.flags.trashedProgram
  choose(g, 'continue', true)
  finish(g)
  choose(g, 'continue')
  add(g, 'leech', 'discard')
  install(g, 'unity')
  finish(g)
  assert.equal(g.project('corp').phase, 'action')
  assert.deepEqual(g.project('runner').turnPasses, ['corp'])
})

test('An unchanged stack search stays passed through draws, spending, points and a new opposing root', () => {
  const g = opening('')
  choose(g, 'continue', true)
  finish(g)
  choose(g, 'continue')
  choose(g, 'draw')
  g.corp.credits = 1
  g.addToScore(add(g, 'offworld_office', 'hand'), 'corp')
  install(g, 'nico_campaign', 'new')
  finish(g)
  if (g.project('runner').phase === 'choice') choose(g, 'select')
  assert.equal(g.project('corp').window, 'start-window')
  choose(g, 'continue')
  assert.equal(g.project('corp').phase, 'action')
  assert.deepEqual(g.project('runner').turnPasses, ['corp'])
})

test('A smaller rez offer stays covered and a new slot only interrupts that pass while present', () => {
  const g = opening('nico_campaign', '')
  choose(g, 'continue', true)
  finish(g)
  const slot = install(g, 'offworld_office', 'new')
  finish(g)
  assert.equal(g.project('corp').window, 'start-window')
  choose(g, 'continue')
  finish(g)
  g.move(slot, 'discard')
  g.corp.credits = 1
  finish(g)
  assert.equal(g.project('corp').phase, 'action')
  assert.deepEqual(g.project('corp').turnPasses, ['corp'])
})

test('Keeping a combined turn-start pass covers paid priority only and never answers Clearinghouse', () => {
  const g = fixture()
  g.corp.credits = 10
  install(g, 'nico_campaign', 'new')
  live(g, 'clearinghouse').counters.advancement = 1
  step(g, 'keep')
  step(g, 'keep')
  assert.equal(g.project('corp').earlyChoice?.id, 'clearinghouse')
  choose(g, 'continue', true)
  const v = g.project('corp')
  assert.equal(v.window, undefined)
  assert.equal(v.focus?.id, 'clearinghouse')
  g.apply('corp', v.actions.find(a => a.answer === false)!.key)
  finish(g)
  finish(g)
  const next = g.project('corp')
  assert.deepEqual(next.turnPasses, ['corp'])
  assert.equal(next.earlyChoice, undefined)
  assert.equal(next.window, undefined)
  assert.equal(next.focus?.id, 'clearinghouse')
})
