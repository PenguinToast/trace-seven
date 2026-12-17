import assert from 'node:assert/strict'
import test from 'node:test'
import { probe, scenarios } from './rez_mix_probe.ts'
import { CORP_PROFILE } from './tensor.ts'

type Result = ReturnType<typeof probe>
function at(p: Result, step: number) {
  const row = p.rows[step + 1]
  assert.ok(row.type === 'step' && row.step === step)
  return row
}

test('both rez orders preserve the same initial menu and converge after the last pending trigger', () => {
  for (const plan of scenarios.filter(p => p.first === 0)) {
    const ice = probe(plan), listener = probe({ ...plan, first: 1 })
    const start = ice.rows[0]
    assert.ok(start.type === 'game' && start.tensorProfile === CORP_PROFILE)
    assert.deepEqual(at(ice, ice.order).tensor, at(listener, listener.order).tensor)
    assert.deepEqual(at(ice, ice.order).actions, at(listener, listener.order).actions)
    assert.equal(at(ice, ice.order).choice, 0)
    assert.equal(at(listener, listener.order).choice, 1)
    assert.equal(ice.steps, listener.steps)
    const settled = at(ice, ice.steps - 1), other = at(listener, listener.steps - 1)
    assert.equal(settled.window, 'approach-ice')
    assert.equal(settled.actions[settled.choice].kind, 'continue')
    assert.deepEqual(settled.state, other.state)
    assert.deepEqual(settled.actions, other.actions)
    assert.deepEqual(settled.chance, other.chance)
  }
})

test('declining Wave before a search leaves R&D alone, declining after a search shuffles the full deck', () => {
  for (const plan of scenarios.filter(p => p.branch === 'fail-search')) {
    const fail = probe(plan, false)
    const skip = probe({ ...plan, branch: 'decline' }, false)
    const take = probe({ ...plan, branch: 'accept' }, false)
    const before = at(fail, fail.order).state.corp
    const passed = at(skip, skip.steps - 1)
    const searched = at(fail, fail.steps - 1)
    const taken = at(take, take.steps - 1)
    assert.ok(Array.isArray(before.deck) && Array.isArray(taken.state.corp.deck))
    assert.deepEqual(passed.state.corp.deck, before.deck)
    assert.equal(passed.chance.length, 0)
    assert.deepEqual(searched.state.corp.hand, before.hand)
    assert.equal(searched.chance.length, before.deck.length - 1)
    assert.equal(taken.chance.length, before.deck.length - 2)
    assert.equal(taken.state.corp.hand.at(-1), 'palisade')
    assert.equal(taken.state.corp.deck.length, before.deck.length - 1)
  }
})
