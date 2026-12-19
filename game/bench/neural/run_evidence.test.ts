import assert from 'node:assert/strict'
import test from 'node:test'
import type { BoardEvent } from '../../types.ts'
import { RunEvidence } from './run_evidence.ts'

const servers = [{ id: 'hq' }, { id: 'rd' }]
function site(i: number, starts: number, reached: number) {
  const row = Array<number>(32).fill(0)
  row[1] = 14
  row[2] = i
  row[16] = starts
  row[17] = reached
  return row
}

test('A redirected run starts once at its original server and can succeed elsewhere', () => {
  const facts = new RunEvidence()
  const events: BoardEvent[] = [
    { kind: 'run', at: 0, side: 'runner', start: { server: 'hq' } },
    { kind: 'run', at: 0, side: 'runner', redirect: { from: 'hq', fromIceAhead: 1, server: 'rd', iceAhead: 0 } },
    { kind: 'successfulRun', at: 0, remote: false, outcome: { kind: 'success', server: 'rd', iceAhead: 0 } },
  ]
  facts.observe({ eventCount: 2, events: events.slice(0, 2) }, 1)
  facts.observe({ eventCount: 2, events: events.slice(0, 2) }, 2)
  facts.observe({ eventCount: 3, events }, 3)
  assert.deepEqual([facts.starts, facts.redirects, facts.successes], [1, 1, 1])
  assert.deepEqual(facts.events, [[1, 'start', 'hq'], [3, 'success', 'rd']])
  const simultaneous = new RunEvidence()
  simultaneous.observe({ eventCount: 3, events }, 1)
  assert.deepEqual(simultaneous.events, [[1, 'start', 'hq'], [1, 'success', 'rd']])
  const same = { under: false, over: false, missedSuccess: false }
  assert.deepEqual(facts.compare(servers, [site(1, 1, 1), site(2, 0, 1)]), same)
  assert.deepEqual(facts.compare(servers, [site(1, 0, 1), site(2, 1, 0)]),
    { under: true, over: true, missedSuccess: true })
  facts.observe({ eventCount: 4, events: [{ kind: 'turn', at: 0, turn: 2, side: 'corp' }] })
  assert.deepEqual(facts.compare(servers, [site(1, 0, 0), site(2, 0, 0)]), same)
  assert.throws(() => facts.observe({ eventCount: 6, events: events.slice(-1) }), /Incomplete/)
})
