import test from 'node:test'
import assert from 'node:assert/strict'
import { exercise, fixture, idx, install, live } from '../rulings/corpRulingsHelpers.ts'

test('Campaign payouts resolve together, but crossing Bladderwort’s damage threshold is a choice', () => {
  for (const first of ['automatic', 'campaign', 'bladderwort']) {
    const g = fixture()
    const nico = live(g, 'nico_campaign')
    const bladderwort = live(g, 'bladderwort')
    const before = g.runner.hand.length
    const credits = first === 'automatic' ? 4 : 3
    g.corp.credits = credits
    let prompts = 0
    exercise(g.emit('turnStart'), d => {
      prompts++
      return idx(d, first === 'campaign' ? nico : bladderwort)
    })
    assert.equal(prompts, first === 'automatic' ? 0 : 1)
    assert.equal(g.runner.hand.length, before - Number(first === 'bladderwort'))
    assert.equal(g.corp.credits, credits + 4)
    assert.equal(nico.counters.credit, 6)
  }
})

test('Echo ignores unrelated rezzes and each copy gains a counter for a harmonic ice', () => {
  const g = fixture()
  const a = live(g, 'echo', 'rd')
  const b = install(g, 'echo', 'rd')
  const spin = install(g, 'spin_doctor', 'new')
  const hand = g.corp.hand.length
  for (const p of [b, spin]) exercise(g.rez(p, Infinity), d => assert.fail(d.prompt))
  assert.equal(a.counters.power, 2)
  assert.equal(b.counters.power, 1)
  assert.equal(g.corp.hand.length, hand + 2)
})
