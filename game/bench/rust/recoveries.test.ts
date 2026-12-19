import assert from 'node:assert/strict'
import test from 'node:test'
import { auditor } from './audit.ts'
import { schedule } from './policy_probe.ts'
import { continuation, recoveries } from './recoveries.ts'

test('a retirement replay preserves the complete chosen prefix and refuses an illegal answer', () => {
  const work = { ...schedule('check-retired', 1), live_ice: true, subroutines: true, captions: true,
    run_history: true, access_links: true, current_links: true, forced_passes: true }
  const prefix = [1, 0]
  const choices = continuation(work, 1, prefix)
  assert.deepEqual(prefix, [1, 0])
  assert.deepEqual(choices.slice(0, 2), prefix)
  assert(choices.length > 2)
  const result = auditor(work, 'reference')({ deal: 1, choices, complete: true })
  assert(result.winner && result.passes > 0)
  assert.equal(result.steps, result.passes + choices.length)
  assert.throws(() => continuation(work, 1, [1, -1]), /Invalid retired choice/)
  assert.throws(() => continuation(work, 1, [...choices, 0]), /beyond terminal/)
})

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
