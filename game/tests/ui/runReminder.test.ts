import { examples } from './examples.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { runReminder } from '../../ui/table/runReminder.ts'

const samples = examples('runReminder')

test('Both seats see only the running Conduit’s bonus, matching the actual breach', () => {
  const finished = samples.view('both-seats-see-only-the/runner')
  const accesses = finished.events!.flatMap(e => e.kind === 'run' && e.access ? [e.access.index] : [])
  assert.deepEqual(accesses, [1, 2, 3])
  for (const [step] of accesses.entries()) {
    for (const [index, side] of (['corp', 'runner'] as const).entries()) {
      const v = samples.view('both-seats-see-only-the/access', step * 2 + index)
      assert.equal(v.side, side)
      const [other, source] = v.rig
      assert.equal(other.counters?.virus, 4)
      assert.equal(source.counters?.virus, 2)
      assert.equal(v.runSource?.uid, source.uid)
      assert.deepEqual(runReminder(v, v.runSource!), {
        key: 'On R&D breach, access +{0} from virus counters', args: { 0: 2 },
      })
    }
  }
  assert.equal(finished.runSource, undefined)
})
