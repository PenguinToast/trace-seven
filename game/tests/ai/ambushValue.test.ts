import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { run } from '../../ai/runner/runs.ts'
import { add, fixture, rez } from '../rulings/rigCases.ts'

function room(id: string) {
  const g = fixture()
  const f = rez(g, id, 'new')
  f.counters.advancement = 1
  g.runner.clicks = 1
  g.runner.credits = 6
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  add(g, 'dirty_laundry')
  function quote(via = '') {
    g['current'] = { side: 'runner', phase: 'action', options: [...g['basics']('runner')] }
    const x = context(g.project('runner'), 'hard', {}, { [id]: 3, hedge_fund: 8 })
    return run(x, x.server(f.server)!, via).score
  }
  return { g, quote }
}

test('A survivable hit on a known ambush is a cost, even without a lethal threat', () => {
  const cipher = room('urtica_cipher')
  const trap = room('cerebral_overwriter')
  const armed = trap.quote()
  trap.g.corp.credits = 2
  assert.ok(cipher.quote() <= 0)
  assert.ok(armed < trap.quote())
  assert.ok(trap.quote('dirty_laundry') > trap.quote())
  // Gene Splicer has the same hit at one counter and can become a point.
  assert.ok(room('gene_splicer').quote() > 0)
})
