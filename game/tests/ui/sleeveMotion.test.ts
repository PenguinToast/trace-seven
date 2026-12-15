import assert from 'node:assert/strict'
import test from 'node:test'
import { planSleeves } from '../../ui/table/sleeveMotion.ts'

test('Hidden losses sample distinct backs and close exactly those gaps on replay', () => {
  const pairs = new Set<string>()
  for (let at = 0; at < 500; at++) {
    const key = 'match/runner/2/' + at
    const plan = planSleeves(5, 5, 3, 0, 0, key)
    assert.deepEqual(planSleeves(5, 5, 3, 0, 0, key), plan)
    assert.equal(new Set(plan.leaving).size, 2)
    assert.deepEqual(plan.slots, [0, 1, 2, 3, 4].filter(i => !plan.leaving.includes(i)))
    pairs.add(plan.leaving.join('/'))
  }
  assert.equal(pairs.size, 20)
})

test('Draws and returns replace departures even at unchanged hand size, without lifting +N', () => {
  const { leaving, slots } = planSleeves(4, 8, 8, 1, 1, 'corp')
  assert.equal(leaving.length, 2)
  assert(leaving.every(i => i < 4))
  const kept = [0, 1, 2, 3].filter(i => !leaving.includes(i))
  assert.deepEqual(slots, [kept[0], 'draw', 'transfer', kept[1]])
  assert.deepEqual(planSleeves(1, 1, 0, 0, 0, 'last'), { leaving: [0], slots: [] })
  assert.deepEqual(planSleeves(0, 0, 1, 1, 0, 'first'), { leaving: [], slots: ['draw'] })
  assert.deepEqual(planSleeves(0, 5, 2, 0, 0, 'off'), { leaving: [], slots: [] })
})
