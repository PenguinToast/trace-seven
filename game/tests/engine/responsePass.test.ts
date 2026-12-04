import assert from 'node:assert/strict'
import test from 'node:test'
import type { Match } from '../../engine.ts'
import { add, fixture, identity, install, live, scored, start, step } from '../rulings/corpRulingsHelpers.ts'

function afterClicks() {
  const g = fixture(true)
  g.active = 'runner'
  start(g)
  while (g.runner.clicks) step(g, 'credit')
  return g
}

function pass(g: Match) {
  const v = g.project(g.actingSeat)
  return g.record(v.side, v.actions.find(a => a.kind === 'continue')!.key)
}

test('A declined install survives a quiet mandatory draw with or without a discard decision', () => {
  for (const id of ['self_modifying_code', 'prognostic_q_loop', 'gachapon', 'madani', 'paules_cafe', 'simulchip']) {
    for (const ship of [false, true]) {
      const setup = () => {
        const g = afterClicks()
        if (ship) install(g, 'stoneship_chart_room')
        const tool = install(g, id)
        if (id === 'madani' || id === 'paules_cafe') g.host(tool, add(g, 'rezeki'))
        if (id === 'simulchip') install(g, 'rezeki')
        step(g, 'end-turn')
        return g
      }
      const g = setup(), restored = setup()
      assert.equal(g.project('runner').phase, ship ? 'end-window' : 'start-window', id)
      const prior = pass(g)
      restored.resume('runner', prior)
      assert.equal(g.recoveryDigest(), restored.recoveryDigest())
      for (const game of [g, restored]) {
        for (let clicks = 3; clicks >= 0; clicks--) {
          assert.equal(game.project('corp').phase, 'action', id)
          assert.ok(game.project('runner').responses?.some(a => a.id === id), id)
          if (clicks) step(game, 'credit')
        }
      }
    }
  }
})

test('A fresh once-per-turn installer or a new visible target earns a new choice', () => {
  const g = afterClicks()
  install(g, 'stoneship_chart_room')
  const loop = install(g, 'prognostic_q_loop')
  loop.marks.used = g.serial
  step(g, 'end-turn')
  assert.ok(!g.project('runner').actions.some(a => a.card === loop.uid))
  pass(g)
  assert.equal(g.project('runner').phase, 'start-window')
  assert.ok(g.project('runner').actions.some(a => a.card === loop.uid))
  pass(g)
  assert.equal(g.project('corp').phase, 'action')

  const h = afterClicks()
  const host = install(h, 'madani')
  h.host(host, add(h, 'rezeki'))
  step(h, 'end-turn')
  pass(h)
  assert.equal(h.project('corp').phase, 'action')
  h.host(host, add(h, 'leech'))
  step(h, 'credit')
  assert.equal(h.project('runner').phase, 'response')
  assert.ok(h.project('runner').actions.some(a => a.card === host.uid))
})

test('Q-Loop and Flower Sermon do not repeat after funding damage or revealing a card', () => {
  const g = afterClicks()
  install(g, 'prognostic_q_loop')
  const flower = scored(g, 'flower_sermon', 5)
  g.flags.success = 1
  g.runner.extraPoints = 3
  g.runner.tags = 1
  g.corp.credits = 2
  while (g.runner.hand.length > 1) g.move(g.runner.hand[0], 'deck')
  step(g, 'end-turn')
  pass(g) // Last use of Flower during the Runner turn.
  assert.equal(g.project('runner').phase, 'start-window')
  pass(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'ability', flower)
  step(g, 'select')
  assert.equal(g.project('corp').phase, 'action')
  assert.equal(g.corp.clicks, 0)
})

test('Q-Loop reacts to a new public stack reveal, even after Hyoubu already revealed a grip card', () => {
  for (const top of ['cleaver', 'sure_gamble']) {
    const g = afterClicks()
    const id = identity(g, 'hyoubu_institute_absolute_clarity')
    install(g, 'prognostic_q_loop')
    add(g, top, 'deck')
    step(g, 'end-turn')
    pass(g)
    for (const pile of ['Grip', 'Stack', 'Stack']) {
      step(g, 'ability', id)
      const choice = g.project('corp').actions.find(a => a.label === pile)!
      g.apply('corp', choice.key)
      if (pile === 'Stack' && g.corp.clicks === 1) {
        assert.equal(g.actingSeat, 'runner')
        assert.ok(g.project('runner').actions.some(a => a.id === 'prognostic_q_loop'))
        pass(g)
      }
      assert.equal(g.project('corp').phase, 'action')
    }
  }
})

test('An automatic split covers a facedown agenda before and after a real draw', () => {
  const games = ['offworld_office', 'nico_campaign'].map(id => {
    const g = afterClicks()
    install(g, 'stoneship_chart_room')
    install(g, id, 'new')
    g.runner.tags = 1
    g.corp.credits = 2
    while (g.runner.hand.length > 3) g.move(g.runner.hand[0], 'deck')
    step(g, 'end-turn')
    pass(g)
    pass(g)
    step(g, 'credit') // End of the Line becomes affordable.
    return g
  })
  const same = () => {
    for (const s of ['runner', 'spectator'] as const) assert.deepEqual(games[0].project(s), games[1].project(s))
  }
  same()
  for (const g of games) {
    assert.equal(g.actingSeat, 'corp')
    assert.equal(g.project('corp').phase, 'response')
    pass(g)
    step(g, 'ability')
    assert.equal(g.runner.hand.length, 5)
    assert.equal(g.project('corp').phase, 'action')
  }
  same()
  assert.ok(games[1].project('corp').actions.some(a => a.kind === 'rez'))
})

test('Losing False Lead as a useful play does not repeat the passed Fermenter defense', () => {
  for (const visible of [false, true]) {
    const g = fixture()
    g.active = 'runner'
    const fermenter = install(g, 'fermenter')
    fermenter.counters.virus = 2
    scored(g, 'false_lead')
    if (visible) live(g, 'mavirus', 'hq')
    else install(g, 'offworld_office', 'new')
    step(g, 'keep')
    step(g, 'keep')
    const stops: number[] = []
    while (g.runner.clicks) {
      const v = g.project(g.actingSeat)
      if (v.phase === 'action') step(g, 'credit')
      else {
        if (g.actingSeat === 'corp' && v.phase === 'response') stops.push(g.runner.clicks)
        pass(g)
      }
    }
    assert.deepEqual(stops, [4, 2])
  }
})

test('Measured Response emergency cash uses actual funding, remaining copies and public danger', () => {
  for (const [credits, copies, needed] of [[2, 2, 2], [5, 2, 1], [1, 2, 0], [8, 2, 0]]) {
    const g = afterClicks()
    const damage = add(g, 'measured_response')
    for (let i = 0; i < copies; i++) install(g, 'no_free_lunch')
    g.flags.success = 1
    g.runner.extraPoints = 4
    g.runner.credits = credits
    g.corp.credits = 4
    while (g.runner.hand.length > 3) g.move(g.runner.hand[0], 'deck')
    step(g, 'end-turn')
    step(g, 'credit')
    for (let i = 0; i < needed; i++) {
      assert.equal(g.project('runner').phase, 'response')
      step(g, 'ability')
    }
    assert.equal(g.project('corp').phase, 'action')
    if (needed) {
      step(g, 'play', damage)
      const pay = g.project('runner').actions.find(a => a.label === 'Pay 8₡')!
      g.apply('runner', pay.key)
      assert.equal(g.winner, undefined)
      assert.equal(g.runner.hand.length, 3)
      assert.equal(g.runner.credits, 0)
    }
  }
})

test('Bigger Picture can change the cash required without changing either legal mode', () => {
  const g = afterClicks()
  install(g, 'no_free_lunch')
  install(g, 'no_free_lunch')
  const drain = add(g, 'bigger_picture')
  add(g, 'measured_response')
  g.runner.tags = 2
  g.flags.success = 1
  g.runner.extraPoints = 4
  g.runner.credits = 7
  g.corp.credits = 10
  while (g.runner.hand.length > 3) g.move(g.runner.hand[0], 'deck')
  step(g, 'end-turn')
  pass(g) // Decline tag removal at discard.
  assert.equal(g.project('runner').phase, 'response')
  pass(g) // One copy would now cover Measured Response.
  step(g, 'play', drain)
  for (const label of ['Remove tags', 'Remove 1']) {
    const a = g.project('corp').actions.find(a => a.label.startsWith(label))
    assert.ok(a, g.project('corp').actions.map(a => a.label).join(', '))
    g.apply('corp', a.key)
  }
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.credits, 2)
  assert.equal(g.project('runner').phase, 'response')
  pass(g)
  step(g, 'credit')
  assert.equal(g.project('corp').phase, 'action')
})
