import assert from 'node:assert/strict'
import test from 'node:test'
import { recoveries } from './recoveries.ts'

test('recovery replay includes each retired and disputed game once, in its original slot', () => {
  const checked = [0, 1, 2, 3].map(deal => ({ deal, steps: 9, passes: 2, winner: 'corp' as const, digest: 'x' }))
  const audit = { checked, replayed: [1, 3], disputed: [1] }
  assert.deepEqual(recoveries(audit, [3], [1], 4), [{ deal: 1, disputed: true }, { deal: 3, disputed: false }])
  assert.throws(() => recoveries(audit, [1], [3], 4))
  assert.throws(() => recoveries(audit, [1, 3], [1], 4))
  assert.throws(() => recoveries(audit, [], [1], 4))
  assert.throws(() => recoveries({ ...audit, replayed: [1, 1] }, [3], [1], 4))
  assert.throws(() => recoveries({ ...audit, checked: checked.toReversed() }, [3], [1], 4))
  assert.throws(() => recoveries({ ...audit, replayed: [1, 4] }, [4], [1], 4))
})
