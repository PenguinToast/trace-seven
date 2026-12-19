import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

// CR 7.3.2a and 7.4.6d. New cards are candidates, but flipping Archives
// happens only once. A replacement decision precedes seeing the card.
test('A mid-breach purge keeps both new candidates private through the competing Archives interrupts', () => {
  const g = fixture(true)
  g.active = 'runner'
  const host = install(g, 'heliamphora')
  const remove = install(g, 'archives_interface')
  const cup = install(g, 'cupellation')
  install(g, 'sacrificial_construct')
  const wall = live(g, 'ice_wall', 'hq')
  const event = add(g, 'immolation_script')
  const purge = add(g, 'cyberdex_virus_suite', 'discard')
  for (const p of g.corp.hand.slice()) g.move(p, 'deck')
  const copy = add(g, 'ice_wall')
  const agenda = add(g, 'napd_contract')
  start(g)
  step(g, 'play', event)
  step(g, 'continue')
  const view = () => g.project('runner')
  function answer(yes: boolean) {
    const side = view().decision
    g.apply(side, g.project(side).actions.find(a => a.answer === yes)!.key)
  }
  // Decline both replacements on the public card. Protect the program so
  // two different interrupts remain available even after the purge.
  g.apply('runner', view().actions.find(a => a.card === host.uid)!.key)
  answer(false)
  assert.match(view().prompt!, /Cyberdex Virus Suite/)
  answer(false)
  assert.equal(g.project('corp').focus?.uid, purge.uid)
  answer(true)
  g.apply('runner', view().actions.find(a => a.card === host.uid)!.key)
  g.apply('runner', view().actions.find(a => a.access === 'leave')!.key)

  const order = view().actions
  assert.deepEqual(order.map(a => a.label), ['Facedown card', 'Facedown card'])
  assert.ok(order.every(a => !a.id && !a.pickVerb && !a.accessSource))
  g.apply('runner', order.find(a => a.card === copy.uid)!.key)
  const breach = g.run!
  for (const target of [copy, agenda]) {
    // Seeing a matching installed ice or an agenda must not affect the
    // order picker. Cupellation becomes available only after access.
    const v = view()
    assert.equal(target.zone, 'discard')
    assert.ok(!target.faceup && !v.focus?.id && !v.accessing)
    assert.deepEqual(v.actions.map(a => a.card).sort(), [host.uid, remove.uid].sort())
    g.apply('runner', v.actions.find(a => a.card === host.uid)!.key)
    assert.match(view().prompt!, /a facedown card/)
    answer(false)
    assert.equal(view().prompt, 'Remove a facedown card from the game?')
    answer(target === agenda)
    if (target === copy) {
      const access = view()
      assert.equal(access.focus?.id, copy.id)
      assert.ok(!copy.faceup)
      g.apply('runner', access.actions.find(a => a.accessSource === cup.id)!.key)
    }
  }
  assert.equal(wall.zone, 'installed')
  assert.deepEqual(g.hosted(cup), [copy])
  assert.equal(agenda.marks.removed, 1)
  assert.equal(breach.accessed, 2)
  assert.equal(g.runner.points, 0)
})
