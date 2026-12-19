import assert from 'node:assert/strict'
import test from 'node:test'
import type { Match } from '../../engine.ts'
import type { Side } from '../../types.ts'
import { add, fixture, identity, install, live, scored, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

function lastClick(side: Side) {
  const g = fixture(true)
  g.active = side
  start(g)
  while (g[side].hand.length > g.handSize(side)) g.move(g[side].hand.at(-1)!, 'deck')
  g[side].clicks = 1
  return g
}

function answer(g: Match, value: string | boolean) {
  const v = g.project(g.actingSeat)
  const o = v.actions.find(a => a.kind === 'choice' && (a.mode === value || a.answer === value))
  assert.ok(o, v.prompt)
  return g.apply(v.side, o.key)
}

function board(g: Match) {
  const { corp, runner, rig, servers, choices } = g.project('omni')
  return { corp, runner, rig, servers, choices }
}

test('Wall to Wall keeps its public activation after returning to HQ and resuming each choice', () => {
  let g = lastClick('runner')
  const wall = live(g, 'wall_to_wall')
  const uid = wall.uid
  step(g, 'credit')
  step(g, 'end-turn')
  while (g.project(g.actingSeat).actions.some(a => a.kind === 'continue')) step(g, 'continue')
  answer(g, 'return')
  assert.equal(wall.zone, 'hand')
  assert.notEqual(wall.uid, uid)
  for (const mode of ['gain', 'draw']) {
    g = reopen(g)
    answer(g, mode)
  }
  for (const viewer of ['corp', 'runner', 'omni', 'spectator'] as const) {
    const v = g.project(viewer)
    const actions = v.logMessages!.flatMap(({ action }) => action?.id === wall.id ? [action] : [])
    assert.equal(actions.length, 3)
    assert(actions[0].kind === 'ability' && actions[0].uid === uid)
    assert.deepEqual(actions[1], actions[0])
    assert.deepEqual(actions[2], actions[0])
    if (viewer === 'runner' || viewer === 'spectator') assert(!JSON.stringify(v).includes(wall.uid))
  }
})

// Compare a private answer and two ordinary passes followed by the same
// answer. This covers nested questions, hidden reveals, random trash,
// variable payouts, and limits on what the other seat can observe.
function compareTiming(g: Match, id: string, value: string | boolean) {
  const side = g.actingSeat, other = side === 'corp' ? 'runner' : 'corp'
  assert.equal(g.project(side).earlyChoice?.id, id, id)
  let later = reopen(g)
  step(later, 'continue')
  assert.equal(answer(g, value), 'deferred', id)
  for (const seat of [other, 'omni', 'spectator'] as const)
    assert.deepEqual(g.project(seat), later.project(seat), id)
  const queued = reopen(g)
  step(queued, 'continue')
  step(later, 'continue')
  assert.equal(later.project(side).earlyChoice, undefined, id)
  later = reopen(later)
  answer(later, value)
  assert.deepEqual(board(queued), board(later), id)
  const actual = queued.project(queued.actingSeat)
  const expected = later.project(later.actingSeat)
  assert.equal(actual.prompt, expected.prompt, id)
  assert.equal(actual.phase, expected.phase, id)
  assert.deepEqual(actual.actions.map(a => a.label), expected.actions.map(a => a.label), id)
  return queued
}

test('Start-of-turn answers preserve the ordinary choice, including follow-ups and information from R&D', () => {
  for (const id of ['csr_campaign', 'reaper_function', 'gaslight', 'balanced_coverage', 'federal_fundraising',
    'charlotte_cacador', 'descent', 'luana_campos', 'idiosyncresis', 'au_co_the_gold_standard_in_clones', 'wall_to_wall']) {
    const g = lastClick('runner')
    const p = id === 'au_co_the_gold_standard_in_clones' ? identity(g, id) : live(g, id)
    if (p === g.corp.identity) p.counters.power = 2
    if (id === 'idiosyncresis' || id === 'charlotte_cacador') p.counters.advancement = 2
    if (id === 'luana_campos') g.corp.badPub = 1
    g.apply('runner', 'stop/start-window/always')
    step(g, 'credit')
    step(g, 'end-turn')
    const next = compareTiming(g, id, id === 'wall_to_wall' ? 'gain' :
      id === 'balanced_coverage' ? g.corp.deck[0].card.type : true)
    if (id === 'wall_to_wall') assert.equal(next.project('corp').effectChoices?.step, 2)
  }
  for (const id of ['the_nihilist', 'alarm_clock', 'solidarity_badge', 'amelia_earhart']) {
    const g = lastClick('corp')
    const p = install(g, id)
    if (id === 'the_nihilist') p.counters.virus = 2
    if (id === 'solidarity_badge' || id === 'amelia_earhart') p.counters.power = 3
    g.apply('corp', 'stop/start-window/always')
    step(g, 'credit')
    step(g, 'end-turn')
    compareTiming(g, id, id === 'solidarity_badge' ? 'draw' : true)
  }
})

test('Upkeep, scoring and dividend costs wait for priority to close', () => {
  for (const id of ['lat_ethical_freelancer', 'jeitinho', 'trickster_taka', 'fencer_fueno', 'mystic_maemi']) {
    const g = lastClick('runner')
    const p = id === 'lat_ethical_freelancer' ? identity(g, id) : install(g, id)
    if (id === 'jeitinho') for (const s of ['hq', 'rd', 'archives']) g.flags['success:' + s] = 1
    else if (p !== g.runner.identity) p.counters.credit = 3
    g.apply('corp', 'stop/end-window/always')
    step(g, 'credit')
    step(g, 'end-turn')
    compareTiming(g, id, true)
  }
  for (const id of ['project_ingatan', 'sericulture_expansion', 'embedded_reporting', 'off_the_books']) {
    const g = lastClick('corp')
    scored(g, id, 1)
    add(g, 'palisade', 'discard')
    install(g, 'palisade', 'rd')
    g.apply('runner', 'stop/end-window/always')
    step(g, 'credit')
    step(g, 'end-turn')
    const next = compareTiming(g, id, true)
    assert.equal(next.corp.scored[0].counters.agenda, 0)
  }
})

test('The secret campus stays private both while waiting and after it is set', () => {
  const g = lastClick('corp')
  const id = 'melies_u_only_the_brightest'
  identity(g, id)
  g.apply('runner', 'stop/end-window/always')
  step(g, 'credit')
  step(g, 'end-turn')
  const other = reopen(g)
  const selected = compareTiming(g, id, 'archives')
  answer(other, 'hq')
  for (const seat of ['runner', 'spectator', 'omni'] as const)
    assert.deepEqual(g.project(seat), other.project(seat))
  step(other, 'continue')
  for (const seat of ['runner', 'spectator'] as const)
    assert.deepEqual(selected.project(seat), other.project(seat))
  assert.equal(selected.project('corp').choices?.[0].server, 'archives')
})

test('Cacophony offers the final-click sabotage decision only with enough power', () => {
  for (const count of [1, 2]) {
    const g = lastClick('runner')
    const noise = install(g, 'cacophony')
    noise.counters.power = count
    step(g, 'credit')
    if (count === 1) {
      assert.equal(g.project('runner').earlyChoice, undefined)
      step(g, 'end-turn')
      assert.equal(g.active, 'corp')
    } else {
      assert.equal(g.project('runner').earlyChoice?.id, noise.id)
      answer(g, true)
      assert.equal(noise.counters.power, 0)
      assert.equal(g.active, 'runner')
      assert.equal(g.actingSeat, 'corp')
    }
  }
})

test('An unavailable optional payout or mandatory trash creates no extra Smart stop', () => {
  const g = lastClick('runner')
  const maemi = install(g, 'mystic_maemi')
  maemi.counters.credit = 3
  while (g.runner.hand.length) g.move(g.runner.hand[0], 'deck')
  live(g, 'charlotte_cacador')
  step(g, 'credit')
  step(g, 'end-turn')
  assert.equal(maemi.zone, 'discard')
  assert.equal(g.project('corp').phase, 'action')
})
