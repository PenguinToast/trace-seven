import assert from 'node:assert/strict'
import test from 'node:test'
import { choose } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { scoringDefense } from '../../ai/corp/defense.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'

test('An open-list Corp only trusts a single Palisade if the installed search lacks an affordable answer', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.credits = 10
  g.runner.credits = 5
  const site = rez(g, 'palisade', 'new').server!
  const agenda = add(g, 'send_a_message')
  put(g, 'self_modifying_code')
  const gauss = add(g, 'gauss', 'deck')
  const list = { self_modifying_code: 1, gauss: 1, sure_gamble: 8 }
  g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
  function installs(deck?: Record<string, number>) {
    const v = g.project('corp')
    const key = choose(v, 'hard', {}, deck)
    const play = v.actions.find(a => a.key === key)!
    return play.card === agenda.uid && play.server === site
  }
  assert.equal(installs(), true)
  assert.equal(installs({ self_modifying_code: 1, unity: 1, sure_gamble: 8 }), true)
  assert.equal(installs(list), false)
  g.runner.credits = 0
  assert.equal(installs(list), true)
  g.runner.credits = 5
  g.move(gauss, 'discard')
  assert.equal(installs(list), true)
})

test('One search frees its own memory and buys one listed breaker for the entire scoring route', () => {
  const g = fixture()
  const site = rez(g, 'palisade', 'new').server!
  put(g, 'self_modifying_code')
  put(g, 'conduit')
  put(g, 'leech')
  add(g, 'gauss', 'deck')
  add(g, 'unity', 'deck')
  function quote() {
    const x = context(g.project('corp'), 'hard', {},
      { self_modifying_code: 1, conduit: 1, leech: 1, gauss: 1, unity: 1, sure_gamble: 8 })
    assert.equal(x.v.runner.memory, x.v.runner.maxMemory)
    return scoringDefense(x, x.server(site)!, 0)
  }
  // Two to search, two to install. Only the break costs a credit on the next run.
  assert.deepEqual(quote(), { tax: 5, toll: 1, paid: 0, stop: false })
  rez(g, 'palisade', site)
  assert.equal(quote().tax, 6)
  rez(g, 'afshar', site)
  assert.equal(quote().stop, true)
})
