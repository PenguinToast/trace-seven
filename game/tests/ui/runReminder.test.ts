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
        assert.match(runReminder(v, v.runSource!)!, /access \+2\b/)
      }
    }
    return next(d)
  })
  assert.equal(accessed, 3)
  assert.equal(g.project('runner').runSource, undefined)
})
