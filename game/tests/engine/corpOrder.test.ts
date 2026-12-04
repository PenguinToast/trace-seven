import test from 'node:test'
import { InvalidPick } from '../../engine/groupPick.ts'
import assert from 'node:assert/strict'
import { exercise, fixture, identity, idx, install, live, step } from '../rulings/corpRulingsHelpers.ts'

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

test('Only fixed income can be collected together. The recorded copies restore across reordered menus.', () => {
  function setup() {
    const g = fixture()
    live(g, 'nico_campaign')
    live(g, 'nico_campaign').counters.credit = 3
    live(g, 'refuge_campaign')
    live(g, 'bladderwort')
    live(g, 'clearinghouse').counters.advancement = 1
    g.corp.credits = 3
    step(g, 'keep')
    step(g, 'keep')
    while (!g.project('corp').reaction?.ordering) step(g, 'continue')
    return g
  }
  const g = setup(), copy = setup()
  const before = g.frame(), actions = g.project('corp').actions
  const payouts = actions.filter(a => a.triggerIncome)
  assert.deepEqual(payouts.map(a => a.triggerIncome), [3, 2])
  const keys = payouts.map(a => a.key)
  for (const other of actions.filter(a => a.key !== keys[1])) {
    assert.throws(() => g.record('corp', keys[0], { pickKeys: [keys[0], other.key] }), InvalidPick)
    assert.deepEqual(g.frame(), before)
  }
  const move = g.record('corp', keys[0], { pickKeys: keys })
  copy.restoreMenu(copy.menu().reverse())
  copy.resume('corp', move)
  assert.deepEqual(copy.frame(), g.frame())
  assert.equal(g.corp.credits, 8)
  assert.equal(g.corp.discard.length, 0)
  assert.deepEqual(g.project('corp').actions.map(a => a.id), ['nico_campaign', 'bladderwort', 'clearinghouse'])
  assert.equal(g.project('runner').actions.length, 0)
})

test('Three independent CSR draws keep their separate choices without three order prompts', () => {
  const g = fixture()
  for (let i = 0; i < 3; i++) live(g, 'csr_campaign')
  live(g, 'refuge_campaign')
  const { credits, hand: { length } } = g.corp
  let count = 0
  exercise(g.emit('turnStart'), d => {
    assert.equal(d.focus?.id, 'csr_campaign')
    assert.equal(g.corp.credits, credits + 2)
    return ++count === 2 ? 1 : 0
  })
  assert.equal(count, 3)
  assert.equal(g.corp.hand.length, length + 2)
})

function openingAssets(...ids: string[]) {
  const g = fixture(true)
  const assets = ids.map(id => live(g, id))
  step(g, 'keep')
  step(g, 'keep')
  const view = () => g.project('corp')
  while (!view().reaction?.order) step(g, 'continue')
  const keys = (...indices: number[]) => indices.map(i => view().actions.find(a => a.card === assets[i].uid)!.key)
  return { g, assets, view, keys }
}

test('A saved order uses copy identities, stops for fresh choices and can be canceled after restore', () => {
  const setup = () => openingAssets('csr_campaign', 'nico_campaign', 'csr_campaign', 'public_health_portal')
  const {g, assets, view, keys} = setup(), {g: copy} = setup()
  const orderKeys = keys(1, 2, 3, 0)
  const before = g.frame()
  for (const order of [keys(1, 2, 3), keys(1, 2, 3, 1)])
    assert.throws(() => g.record('corp', order[0], { orderKeys: order }), InvalidPick)
  assert.deepEqual(g.frame(), before)
  const move = g.record('corp', orderKeys[0], { orderKeys })
  copy.restoreMenu(copy.menu().reverse())
  copy.resume('corp', move)
  assert.deepEqual(copy.frame(), g.frame())
  assert.equal(view().focus?.uid, assets[2].uid)
  assert.equal(assets[1].counters.credit, 6)
  assert.deepEqual(view().reaction?.queued?.map(c => c.uid), [assets[3].uid, assets[0].uid])
  assert.equal(g.project('runner').reaction?.queued, undefined)
  assert.throws(() => g.record('runner', 'cancel-order'), InvalidPick)
  const question = view().prompt
  copy.resume('corp', g.record('corp', 'cancel-order'))
  assert.deepEqual(copy.frame(), g.frame())
  assert.equal(view().prompt, question)
  assert.equal(view().reaction?.queued, undefined)
  const decline = view().actions.find(a => a.answer === false)!
  assert.throws(() => g.record('corp', decline.key, {orderKeys: [decline.key]}), InvalidPick)
  g.apply('corp', decline.key)
  assert.ok(view().reaction?.ordering)
  g.apply('corp', keys(0)[0])
  g.apply('corp', view().actions.find(a => a.answer === false)!.key)
  // Play to the next turn. Remember the actual finish, including the
  // automatic Portal, instead of the plan the player canceled.
  for (let n = 0; !view().reaction?.order; n++) {
    assert.ok(n < 50)
    const v = g.project(g.actingSeat)
    const a = v.actions.find(a => a.kind === 'credit' || a.kind === 'continue') ?? v.actions[0]
    g.apply(v.side, a.key)
  }
  assert.deepEqual(view().reaction?.order, {
    previous: true, cards: [1, 2, 0, 3].map(i => assets[i].uid), changed: [], added: [], missing: 0,
  })
  assert.equal(g.project('runner').reaction?.order, undefined)
})

test('Trashing a later source with Svyatogor reopens ordering before any remaining ability resolves', () => {
  const {g, assets, view, keys} = openingAssets('svyatogor_excavator', 'public_health_portal', 'csr_campaign', 'nico_campaign')
  const credits = g.corp.credits
  const orderKeys = keys(0, 1, 2, 3)
  g.apply('corp', orderKeys[0], {orderKeys})
  assert.equal(view().reaction?.queued?.length, 3)
  g.apply('corp', keys(3)[0])
  assert.equal(assets[3].zone, 'discard')
  assert.equal(g.corp.credits, credits + 3)
  assert.equal(view().reaction?.queued, undefined)
  assert.deepEqual(view().reaction?.order?.cards, [assets[1].uid, assets[2].uid])
})
