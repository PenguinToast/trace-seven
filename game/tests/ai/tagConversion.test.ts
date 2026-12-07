import assert from 'node:assert/strict'
import test from 'node:test'
import { choose } from '../../ai.ts'
import { add, fixture, put } from '../rulings/rigCases.ts'

test('Hard counts the full HQ payment before using a tag to trash a resource', () => {
  const g = fixture(undefined, 'sebastiao_souza_pessoa_activist_organizer')
  put(g, 'manuel_lattes_de_moura')
  g.active = 'corp'
  g.corp.clicks = 1
  g.corp.deck.splice(5)
  g.runner.tags = 1
  g.addToScore(add(g, 'send_a_message'), 'runner')
  g.check()
  add(g, 'send_a_message')
  add(g, 'seamless_launch')
  function decision() {
    g['current'] = { side: 'corp', phase: 'action', options: g['basics']('corp') }
    const v = g.project('corp')
    const trash = v.actions.find(a => a.kind === 'trash-resource')!
    assert.equal(trash.trashFromHQ, 2)
    assert.equal(g.project('runner').actions.length, 0)
    return choose(v, 'hard', {}, { manuel_lattes_de_moura: 1 }) === trash.key
  }
  assert.equal(decision(), false)
  add(g, 'seamless_launch')
  assert.equal(decision(), true)
})
