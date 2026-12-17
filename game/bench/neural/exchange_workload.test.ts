import assert from 'node:assert/strict'
import test from 'node:test'
import { fullSchedule } from '../rust/policy_probe.ts'
import { matchups } from './decks.ts'
import { treatment } from './exchange_workload.ts'

test('only complete training schedules can exchange and all Standard openings are preserved', () => {
  const seed = 'paired', name = 'exchange-a'
  const original = fullSchedule(seed, 1, 0, 4)
  const boundary = matchups('standard', 4).length
  const result = treatment(original, 4, seed, name)
  assert.deepEqual(result.pairs.slice(0, boundary), original.pairs.slice(0, boundary))
  assert.notDeepEqual(result.pairs.slice(boundary), original.pairs.slice(boundary))
  assert.equal(result.seed, original.seed)
  assert.equal(result.games, result.pairs.length)
  assert.equal(result.parallel, original.parallel)
  assert.deepEqual(original, fullSchedule(seed, 1, 0, 4))
  assert.throws(() => treatment(original, 3, seed, name), /original ordered/)
  const swapped = { ...original, pairs: original.pairs.toReversed() }
  assert.throws(() => treatment(swapped, 4, seed, name), /original ordered/)
})
