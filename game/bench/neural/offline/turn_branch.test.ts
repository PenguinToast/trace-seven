import assert from 'node:assert/strict'
import test from 'node:test'
import { observeDecision } from '../../../ai/memory.ts'
import { decks } from '../../../catalog.ts'
import { Match } from '../../../engine.ts'
import type { Side, View } from '../../../types.ts'
import { auditObservation, forcedPasses, RunHistory, words } from '../../rust/tensor.ts'
import { observeStack } from '../stackMemory.ts'
import { seatEvidence, trainingBranch, worlds } from '../worlds.ts'
import { turnBranch } from './turn_branch.ts'

const corp = decks['starter-corp'], runner = decks['starter-runner']
const manual = { corp: { manualWindows: true }, runner: { manualWindows: true } }
const compact9 = { forced_passes: true, live_ice: true, subroutines: true, captions: true,
  run_history: true, access_links: true, current_links: true }

function ordinary(v: View) {
  return v.actions.find(a => a.kind === 'continue' || a.kind === 'credit') ?? v.actions[0]
}

function opening(afterArchives = false) {
  const game = new Match('turn-branch', corp, runner, undefined, undefined, false, undefined, manual, 'headless')
  const live = new RunHistory()
  for (let i = 0; i < 100; i++) {
    const v = seatEvidence(game, game.project(game.actingSeat))
    if (v.side === 'runner' && v.phase === 'action' && (!afterArchives || v.runner.clicks < 4)) {
      const x = observeDecision(v, 'hard', {}, corp.cards)
      auditObservation(v, corp.cards, undefined, compact9, live)
      const samples = worlds(x, corp.cards, 2, 0, observeStack(v))
      assert.equal(samples.length, 2)
      return { x, live, samples }
    }
    if (v.side === 'runner' && !(v.actions.length === 1 && v.actions[0].kind === 'continue'))
      auditObservation(v, corp.cards, undefined, compact9, live)
    const run = afterArchives && v.side === 'runner' && v.actions.find(a => a.kind === 'run' && a.server === 'archives')
    game.apply(v.side, (run || ordinary(v)).key)
  }
  assert.fail('Runner never received an action')
}

test('Compact 9 private rows match direct manual play through passive windows and two own turns', () => {
  const { x, live, samples: [w] } = opening()
  const install = x.v.actions.find(a => a.id === 'cleaver')!
  const b = turnBranch(x, w, install, live)!
  const start = trainingBranch(x, w, true)!
  const { g, synthetic } = start
  const lists = { runner: corp.cards, corp: runner.cards }
  const history = live.branch(x.v, synthetic)
  const root = auditObservation(synthetic, corp.cards, undefined, compact9, history)
  const selected = start.resolve(install)!
  const previous: Partial<Record<Side, number[]>> = {
    runner: root.historyActions![synthetic.actions.indexOf(selected)],
  }
  g.apply('runner', selected.key)
  let steps = 1, passive = 0, forced = 0
  const markers: number[] = []
  while (steps < 150) {
    const r = forcedPasses(g, steps, false, history)
    steps += r.passes
    const v = r.view!, side = g.actingSeat, f = b.frame
    assert.ok(f.kind === 'decision')
    assert.deepEqual([f.side, f.count, f.steps, f.active, f.turn, f.phase],
      [side, v.actions.length, steps, v.active, v.turn, v.phase])
    const ref = auditObservation(v, lists[side], previous[side], compact9, history)
    const raw = Buffer.from(f.row, 'base64')
    assert.deepEqual(Array.from({ length: raw.length / 2 }, (_, i) => raw.readInt16LE(i * 2)), [...words(ref)])
    assert.equal(f.next, steps === 1)
    if (side === 'runner' && v.active === 'corp') passive++
    if (v.actions.length === 1) forced++
    assert.equal(f.main, v.actions.some(a => a.kind === 'credit'))
    const boundary = f.main && side === 'runner' && v.runner.clicks === 4
    assert.equal(f.ownTurn, boundary ? v.turn - x.v.turn : 0)
    if (f.ownTurn) markers.push(f.ownTurn)
    if (f.ownTurn === 2) break
    const action = ordinary(v), i = v.actions.indexOf(action)
    previous[side] = ref.historyActions![i]
    g.apply(side, action.key)
    steps++
    assert.equal(b.step(i), b.frame)
  }
  assert.deepEqual(markers, [1, 2])
  assert.ok(passive > 0 && forced > 0)
})

test('Siblings and real Runner history stay isolated even when sampled HQ differs', () => {
  const { x, live, samples: [a, b] } = opening()
  assert.notDeepEqual(a.puzzle.corp.hand, b.puzzle.corp.hand)
  const before = structuredClone(live)
  const install = x.v.actions.find(t => t.id === 'cleaver')!
  const first = turnBranch(x, a, install, live)!, second = turnBranch(x, b, install, live)!
  const one = first.frame
  assert.ok(one.kind === 'decision' && one.side === 'runner')
  assert.deepEqual(one, second.frame)
  assert.throws(() => first.step(one.count), /index/)
  const next = first.step(0)
  assert.deepEqual(second.frame, one)
  assert.deepEqual(second.step(0), next)
  const run = x.v.actions.find(t => t.kind === 'run' && t.server === 'hq')!
  const attack = turnBranch(x, a, run, live)!
  const move = attack.frame
  assert.ok(move.kind === 'decision' && move.phase === 'movement' && !move.main && move.next)
  attack.step(0)
  assert.deepEqual(structuredClone(live), before)
  assert.deepEqual(turnBranch(x, a, install, live)!.frame, one)
})

test('A simulated visit adds to the same public server without altering the real visit count', () => {
  const { x, live, samples: [w] } = opening(true)
  const before = structuredClone(live)
  for (const [kind, visits] of [['run', 2], ['credit', 1]] as const) {
    const move = x.v.actions.find(a => a.kind === kind && (kind === 'credit' || a.server === 'archives'))!
    const f = turnBranch(x, w, move, live)!.frame
    assert.ok(f.kind === 'decision' && f.side === 'runner')
    const row = Buffer.from(f.row, 'base64')
    const board = Array.from({ length: row.readInt16LE(0) }, (_, i) =>
      Array.from({ length: 32 }, (_, j) => row.readInt16LE(2 * (52 + 32 * i + j))))
    const server = board.filter(b => b[1] === 14)[2]
    assert.deepEqual(server.slice(16, 18), [visits, 1])
  }
  assert.deepEqual(structuredClone(live), before)
})

test('Reject stale actions, mismatched registrations, unbound worlds and other history profiles', () => {
  const { x, live, samples: [w] } = opening()
  const move = x.v.actions[0]
  assert.equal(turnBranch(x, w, { ...move }, live), undefined)
  assert.equal(turnBranch(x, w, move, new RunHistory(true)), undefined)
  assert.equal(turnBranch(x, { ...w, corp: { ...w.corp, cards: {} } }, move, live), undefined)
  assert.equal(turnBranch(x, { ...w, runner: { ...w.runner, cards: {} } }, move, live), undefined)
  assert.equal(turnBranch(x, { ...w, info: { ...w.info, evidence: {} } }, move, live), undefined)
  assert.equal(turnBranch(x, opening().samples[0], move, live), undefined)
})

test('Decking during a forced pass yields a terminal result and no fabricated critic row', () => {
  const { x, live, samples: [w] } = opening()
  const b = turnBranch(x, w, x.v.actions.find(a => a.kind === 'credit')!, live)!
  for (let i = 0; i < 1000 && b.frame.kind === 'decision'; i++) b.step(0)
  const f = b.frame
  assert.ok(f.kind === 'terminal' && f.winner === 'runner')
  assert.throws(() => b.step(0), /index/)
})
