import assert from 'node:assert/strict'
import test from 'node:test'
import { trace } from './oracle.ts'
import { replay, schedule } from './policy_probe.ts'

test('replay requires one complete manual policy trace per scheduled game', () => {
  const work = schedule('replay-a', 1)
  assert.equal(work.games, 2)
  const outcomes: unknown[] = []
  const choices = work.pairs.map((pair, index) => {
    const a: number[] = []
    for (const row of trace(pair, { seed: work.seed, index, mode: 'economy', limit: 6000 })) {
      if (row.type === 'step') a.push(row.choice)
      if (row.type === 'end') outcomes.push(row)
    }
    return a
  })
  function play(picks: number[][], passes = false) {
    const results: unknown[] = []
    for (const row of replay({ ...work, forced_passes: passes }, picks)) {
      if (row.type === 'step') assert.ok(row.tensor?.length)
      if (row.type === 'end') results.push(row)
    }
    return results
  }
  assert.deepEqual(play(choices), outcomes)
  assert.throws(() => play(choices.slice(1)), /registration pair/)
  assert.throws(() => play(choices, true), /manual trace/)
  assert.throws(() => play([choices[0].slice(0, -1), choices[1]]), /Missing or invalid/)
  assert.throws(() => play([[...choices[0], 0], choices[1]]), /extra choices/)
  assert.throws(() => play([[-1], choices[1]]), /invalid action/)
})
