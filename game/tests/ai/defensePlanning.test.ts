import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { addedDefense, scoringDefense, serverDefense } from '../../ai/corp/defense.ts'
import { agendaRoom } from '../../ai/corp/scoring.ts'
import { skip } from '../../ai/shared.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'

test('A second layer can tax the Runner even when Endurance breaks either one for free', () => {
  const g = fixture()
  const first = rez(g, 'maskirovka', 'new')
  const proposed = add(g, 'palisade')
  const ship = put(g, 'endurance')
  put(g, 'cleaver')
  function extra(budget: number) {
    const x = context(g.project('corp'), 'hard', {})
    return addedDefense(x, x.server(first.server)!, x.face(proposed.uid)!, budget)
  }
  assert.equal(extra(4), 1)
  assert.equal(extra(3), 0) // One to install, three more to rez.
  ship.counters.power = 4
  assert.equal(extra(4), 0)
})

test('The Corp checks a public heap breaker before committing to a multi-turn score', () => {
  const g = fixture()
  const first = rez(g, 'diviner', 'new')
  rez(g, 'palisade', first.server)
  const agenda = add(g, 'send_a_message')
  put(g, 'endurance').counters.power = 2
  put(g, 'gauss')
  put(g, 'conduit')
  put(g, 'simulchip')
  g.runner.credits = 1
  g.corp.clicks = 3
  g.serial += 2 // Gauss no longer has its installation bonus.
  g.turn++
  const euler = add(g, 'euler')
  function check(publicAnswer: boolean) {
    const x = context(g.project('corp'), 'hard', {})
    const s = x.server(first.server)!
    assert.equal(serverDefense(x, s, 0).tax, 5)
    assert.equal(scoringDefense(x, s, 0).tax, publicAnswer ? 1 : 5)
    assert.equal(agendaRoom(x, s, x.face(agenda.uid)!) === skip, publicAnswer)
  }
  check(false)
  g.move(euler, 'discard')
  check(true)
})
