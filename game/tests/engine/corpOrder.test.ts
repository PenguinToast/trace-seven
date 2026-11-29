import test from 'node:test'
import assert from 'node:assert/strict'
import { exercise, fixture, identity, idx, install, live } from '../rulings/corpRulingsHelpers.ts'

test('Nico and Otto pay out, trash, draw and grant clicks without ordering their final installments', () => {
  const g = fixture()
  const nico = live(g, 'nico_campaign')
  const otto = live(g, 'otto_campaign')
  nico.counters.credit = 3
  otto.counters.credit = 2
  const { credits, clicks, deck: [top] } = g.corp
  exercise(g.emit('turnStart'), d => assert.fail(d.prompt))
  assert.ok(g.corp.discard.includes(nico) && g.corp.discard.includes(otto))
  assert.ok(g.corp.hand.includes(top))
  assert.equal(g.corp.credits, credits + 5)
  assert.equal(g.corp.clicks, clicks + 2)
})

test('Campus and Adrian choose independently, but moving out of an empty remote can deny another move', () => {
  const g = fixture()
  const campus = identity(g, 'melies_u_only_the_brightest')
  const adrian = live(g, 'adrian_seis')
  exercise(g.emit('turnEnd'), d => {
    assert.ok(d.focus === campus || d.focus === adrian)
    return d.focus === campus ? 1 : idx(d, 'R&D')
  })
  assert.equal(campus.marks.secret, 2)
  assert.equal(adrian.server, 'rd')

  for (const moveOutFirst of [true, false]) {
    const m = fixture()
    const a = live(m, 'adrian_seis')
    const origin = a.server
    const v = live(m, 'vovo_ozetti', 'rd')
    exercise(m.emit('turnEnd'), d => {
      if (d.options[0].pickPurpose === 'order') return idx(d, moveOutFirst ? a : v)
      if (d.focus === a) return idx(d, 'HQ')
      assert.equal(d.focus, v)
      return d.options.findIndex(o => o.mode === (moveOutFirst ? 'decline' : origin))
    })
    assert.equal(m.servers.some(s => s.id === origin), !moveOutFirst)
    assert.equal(v.server, moveOutFirst ? 'rd' : origin)
  }
})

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
