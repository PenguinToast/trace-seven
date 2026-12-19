import assert from 'node:assert/strict'
import test from 'node:test'
import { auditor } from './audit.ts'
import { schedule } from './policy_probe.ts'
import { continuation, invalidPrefix, originalReceipt, recoveries } from './recoveries.ts'

test('an observation-only dispute must keep its own complete original receipt', () => {
  const referee = { deal: 7, steps: 6, passes: 4, winner: 'corp' as const, digest: '1'.repeat(64) }
  const native = { i: 7, steps: 6, forced_passes: 4, winner: 'corp' }
  const conflict = { referee, native, digest: '2'.repeat(64) }
  const choices = [1, 0]
  assert.equal(originalReceipt(7, choices, conflict), referee)
  assert.throws(() => originalReceipt(7, choices, { ...conflict, digest: referee.digest }), /Missing original disagreement/)
  assert.throws(() => originalReceipt(7, [1], conflict), /action count/)
  assert.throws(() => originalReceipt(8, choices, conflict), /terminal evidence/)
  assert.throws(() => originalReceipt(7, choices, { ...conflict, referee: { ...referee, winner: null } }),
    /terminal evidence/)
})

const work = { ...schedule('check-retired', 1), live_ice: true, subroutines: true, captions: true,
  run_history: true, access_links: true, current_links: true, forced_passes: true }

test('a mismatch continuation requires the first illegal choice at the recorded rule step', () => {
  const prefix = [1, 0]
  const partial = auditor(work, 'reference')({ deal: 1, choices: prefix, complete: false })
  assert(partial.passes > 0)
  const tape = [...prefix, 999, 1]
  const conflict = { referee: { deal: 1, mismatch: partial.steps }, digest: '1'.repeat(64),
    native: { i: 1, steps: tape.length + partial.passes, forced_passes: partial.passes, winner: 'corp' } }
  const result = invalidPrefix(work, 1, tape, conflict)
  assert.deepEqual(result.prefix, prefix)
  assert.deepEqual(result.partial, partial)
  assert.equal(result.invalid.index, prefix.length)
  assert.equal(result.invalid.choice, 999)
  assert.deepEqual(continuation(work, 1, result.prefix).slice(0, 2), prefix)
  assert.deepEqual(tape, [1, 0, 999, 1])
  assert.throws(() => originalReceipt(1, tape, conflict), /terminal evidence/)
  assert.throws(() => invalidPrefix(work, 1, tape, { ...conflict, referee: { deal: 1, mismatch: partial.steps + 1 } }),
    /First illegal choice/)
  assert.throws(() => invalidPrefix(work, 1, [999, 0, 999, 1], conflict), /First illegal choice/)
  assert.throws(() => invalidPrefix(work, 1, [...prefix, 0, 999], conflict), /Legal choice/)
  assert.throws(() => invalidPrefix(work, 1, [...prefix, 999, -1], conflict))
  assert.throws(() => invalidPrefix(work, 1, tape, { ...conflict, referee: partial }), /mismatch receipt/)
  const mixed = { ...conflict.referee, ...partial }
  assert.throws(() => invalidPrefix(work, 1, tape, { ...conflict, referee: mixed }))
})

test('a retirement replay preserves the complete chosen prefix and refuses an illegal answer', () => {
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

test('an extra choice after a win requires both auditors to confirm that exact terminal step', () => {
  const prefix = continuation(work, 1, [1, 0])
  const result = auditor(work, 'reference')({ deal: 1, choices: prefix, complete: true })
  const tape = [...prefix, 0, 1]
  const conflict = { referee: { deal: 1, mismatch: result.steps }, digest: '1'.repeat(64),
    native: { i: 1, steps: result.steps + 2, forced_passes: result.passes, winner: 'runner' } }
  const boundary = invalidPrefix(work, 1, tape, conflict)
  assert.deepEqual(boundary.partial, result)
  assert.deepEqual(boundary.prefix, prefix)
  assert.deepEqual(boundary.invalid, { step: result.steps, index: prefix.length, choice: 0, available: 0 })
  assert.deepEqual(tape, [...prefix, 0, 1])
  assert.throws(() => invalidPrefix(work, 1, tape, { ...conflict,
    referee: { deal: 1, mismatch: result.steps + 1 } }), /First illegal choice/)
  assert.throws(() => invalidPrefix(work, 1, prefix, { ...conflict,
    native: { ...conflict.native, steps: result.steps } }), /No illegal choice/)
  assert.throws(() => invalidPrefix(work, 1, tape, conflict, undefined, () => ({ ...result, winner: null })))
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
