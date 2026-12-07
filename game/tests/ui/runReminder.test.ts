import test from 'node:test'
import assert from 'node:assert/strict'
import { fixture, next, put, use } from '../rulings/rigCases.ts'
import { runReminder } from '../../ui/table/runReminder.ts'

test('Both seats see only the running Conduit’s bonus, matching the actual breach', () => {
  const g = fixture()
  put(g, 'conduit').counters.virus = 4
  const source = put(g, 'conduit')
  source.counters.virus = 2
  let accessed = 0
  use(g, source, 'action', d => {
    if (d.phase === 'access') {
      accessed++
      for (const side of ['corp', 'runner'] as const) {
        const v = g.project(side)
        assert.equal(v.runSource?.uid, source.uid)
        assert.deepEqual(runReminder(v, v.runSource!), {
          key: 'On R&D breach, access +{0} from virus counters', args: { 0: 2 },
        })
      }
    }
    return next(d)
  })
  assert.equal(accessed, 3)
  assert.equal(g.project('runner').runSource, undefined)
})
