import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { basics } from '../../engine/actions.ts'
import { decisionView } from '../../tests/ai/pilot.ts'
import { fixture } from '../../tests/rulings/rigCases.ts'
import type { BoardEvent } from '../../types.ts'
import { policyObservation } from '../rust/tensor.ts'
import { HistoryPair } from './history_equivalence.ts'

test('Runner history consumes each event once across silent steps and redirects, and rejects a gap', () => {
  const pair = new HistoryPair()
  const step = (eventCount: number | undefined, events: BoardEvent[]) => pair.afterStep({ transcript: {
    eventWindow(side) {
      assert.equal(side, 'runner')
      return { eventCount, events }
    },
  } })
  const start: BoardEvent = { kind: 'run', side: 'runner', start: { server: 'hq' }, at: 12 }
  assert.throws(() => step(undefined, []), /Missing Runner event count/)
  step(1, [start])
  step(1, [start])
  step(3, [start,
    { kind: 'run', side: 'runner', at: 14, redirect: { from: 'hq', fromIceAhead: 1, server: 'rd', iceAhead: 0 } },
    { kind: 'successfulRun', at: 14, offset: 1, remote: false, outcome: { kind: 'success', server: 'rd', iceAhead: 0 } }])
  assert.equal(pair.empty, 1)
  assert.equal(pair.trimmed, 2)
  assert.equal(pair.starts, 1)
  assert.equal(pair.successes, 1)
  const game = fixture()
  const v = decisionView(game, { phase: 'action', side: 'runner', options: basics(game, 'runner', []) })
  v.eventCount = 3
  v.events = undefined
  const spec = { live_ice: true, subroutines: true, captions: true, run_history: true, access_links: true,
    current_links: true, forced_passes: true, structured_runs: true }
  const observe = (history: typeof pair.delta) =>
    policyObservation(v, decks['starter-corp'].cards, undefined, spec, history)
  const actual = observe(pair)
  assert.deepEqual(observe(pair.delta), actual)
  const server = (id: string) => actual.board.find(r => r[1] === 14 && v.servers[r[2] - 1].id === id)!.slice(16, 18)
  assert.deepEqual(server('hq'), [1, 0])
  assert.deepEqual(server('rd'), [0, 1])
  assert.throws(() => step(5, [start]), /Missing Runner events/)
  assert.throws(() => step(2, []), /Missing Runner events/)
})
