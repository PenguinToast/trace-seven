import assert from 'node:assert/strict'
import test from 'node:test'
import { trace } from './oracle.ts'
import { fullSchedule, replay, schedule } from './policy_probe.ts'
import { matchups } from '../neural/decks.ts'

test('registration shards cover both whole pools once and separate their chance streams', () => {
  const all = [...matchups('standard'), ...matchups('varied')]
  const shards = Array.from({ length: 4 }, (_, i) => fullSchedule('shadow-full', 4, i))
  assert.equal(new Set(shards.map(s => s.seed)).size, shards.length)
  assert.equal(shards.reduce((n, s) => n + s.games, 0), all.length)
  assert.deepEqual(all.map((_, i) => shards[i % 4].pairs[Math.floor(i / 4)]), all)
  assert.throws(() => fullSchedule('bad', 4, 4), /shard/)
  assert.throws(() => fullSchedule('bad', all.length + 1, 0), /shard/)
})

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
