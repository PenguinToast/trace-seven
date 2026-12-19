import { reopen } from './restore.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import type { Match } from '../../engine.ts'
import type { Side } from '../../types.ts'
import { add, fixture, identity, install, live, scored, start, step } from '../rulings/corpRulingsHelpers.ts'

function movement({ artist = false, yagi = false, dark = 1, faceup = false } = {}) {
  const g = fixture(true)
  g.active = 'runner'
  start(g)
  g.runner.credits = g.corp.credits = 20
  if (artist) {
    identity(g, 'arissana_rocha_nahu_street_artist')
    for (const p of g.runner.hand.slice()) g.move(p, 'deck')
    add(g, 'malandragem')
  }
  if (faceup) {
    live(g, 'palisade', 'rd')
    install(g, 'nico_campaign', 'new')
  } else if (!dark) install(g, 'manegarm_skunkworks', 'rd')
  for (let i = 0; i < dark; i++) install(g, 'palisade', 'rd')
  live(g, 'palisade', 'rd')
  install(g, 'cleaver')
  if (yagi) {
    scored(g, 'project_yagi_uda', 1)
    add(g, 'diviner')
  }
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  if (artist) step(g, 'continue')
  if (yagi) step(g, 'continue')
  step(g, 'dynamic-ability')
  assert.equal(g.project('runner').phase, 'movement')
  return g
}

function beforeDraw(tool = 'stoneship_chart_room', root = 'nico_campaign', doctor = false) {
  const g = fixture(true)
  g.active = 'runner'
  start(g)
  while (g.runner.clicks) step(g, 'credit')
  const card = install(g, tool)
  install(g, root, 'new')
  if (doctor) {
    live(g, 'spin_doctor')
    add(g, 'hedge_fund', 'discard')
  }
  step(g, 'end-turn')
  if (g.project('runner').phase === 'end-window') step(g, 'continue')
  assert.equal(g.actingSeat, 'corp')
  assert.equal(g.project('corp').window, 'start-window')
  return { g, card }
}

function prepare(g: Match, side: Side, kind: string, id?: string) {
  const action = g.project(side).prepare?.actions.find(a => a.kind === kind && (!id || a.id === id))
  assert.ok(action, side + ' can prepare ' + (id ?? kind))
  assert.match(action.key, /^prepare\//)
  return g.applyTiming({ side, settings: { prepared: action.key } })
}

function pass(g: Match, shortcut = false) {
  const v = g.project(g.actingSeat)
  const a = v.actions.find(a => a.kind === 'continue')!
  if (shortcut) assert.ok(a.passOnApproach)
  return g.apply(v.side, a.key, shortcut ? { passOnApproach: true } : {})
}

test('A prepared rez is private, pays the quoted cost once and keeps the ordinary post-rez priority', () => {
  const setup = () => movement({ yagi: true })
  const g = setup(), manual = setup()
  const before = g.corp.credits
  const offer = g.project('corp').prepare!
  assert.equal(offer.when, 'continue')
  assert.equal(offer.window, 'approach-ice')
  const rez = offer.actions.find(a => a.kind === 'rez')!
  assert.equal(rez.creditCost, 3)
  prepare(g, 'corp', 'rez', 'palisade')
  for (const seat of ['runner', 'spectator', 'omni'] as const)
    assert.deepEqual(g.project(seat), manual.project(seat))
  assert.equal(g.corp.credits, before)
  const restored = reopen(g)
  pass(g)
  pass(restored)
  assert.deepEqual(g.frame(), restored.frame())
  pass(manual)
  step(manual, 'rez')
  assert.equal(g.corp.credits, before - rez.creditCost)
  assert.equal(g.actingSeat, 'corp')
  assert.ok(g.project('corp').actions.some(a => a.id === 'project_yagi_uda'))
  assert.deepEqual(g.menu(), manual.menu())
  assert.deepEqual(g.run?.ice, manual.run?.ice)
  pass(g)
  assert.equal(g.project('runner').window, 'encounter-ice')
})

test('Leave unrezzed waits for Runner priority and preserves a normal first approach choice', () => {
  const g = movement({ artist: true })
  prepare(g, 'corp', 'continue')
  pass(g)
  assert.equal(g.actingSeat, 'runner')
  assert.equal(g.project('runner').window, 'approach-ice')
  assert.ok(g.project('runner').actions.some(a => a.kind === 'ability'))
  pass(g)
  assert.equal(g.project('runner').phase, 'movement')
  assert.equal(g.run?.position, 1)
  assert.equal(g.run?.ice?.rezzed, false)
})

test('A Runner install interrupts a prepared rez before the Corp spends credits', () => {
  const g = movement({ artist: true })
  const credits = g.corp.credits
  prepare(g, 'corp', 'rez')
  pass(g)
  step(g, 'ability')
  step(g, 'select')
  assert.ok(g.rig.some(p => p.id === 'malandragem'))
  assert.equal(g.corp.credits, credits)
  assert.equal(g.run?.ice?.rezzed, false)
  assert.equal(g.actingSeat, 'corp')
  assert.ok(g.project('corp').actions.some(a => a.kind === 'rez'))
})

test('A prepared rez expires on jack-out, cancellation, Hold or manual timing', () => {
  for (const change of ['jack', 'cancel', 'hold', 'manual']) {
    const g = movement()
    const credits = g.corp.credits
    prepare(g, 'corp', 'rez')
    if (change === 'jack') {
      step(g, 'jack-out')
      assert.equal(g.run, undefined)
    } else {
      if (change === 'cancel') g.applyTiming({ side: 'corp', settings: { prepared: 'prepare/cancel' } })
      if (change === 'hold') g.applyTiming({ side: 'corp', settings: { holding: true } })
      if (change === 'manual') g.applyTiming({ side: 'corp', settings: { manualWindows: true } })
      pass(g)
      if (change === 'hold' || change === 'manual') {
        assert.equal(g.actingSeat, 'corp')
        assert.equal(g.project('corp').window, 'movement')
        pass(g)
      }
      if (change === 'manual') {
        assert.equal(g.project('corp').window, 'inward')
        pass(g)
      }
      assert.equal(g.actingSeat, 'corp', change)
      assert.equal(g.project('corp').window, 'approach-ice', change)
      assert.ok(g.project('corp').actions.some(a => a.kind === 'rez'), change)
      pass(g)
    }
    assert.equal(g.corp.credits, credits, change)
    assert.equal(g.servers.find(s => s.id === 'rd')!.ice[0].rezzed, false, change)
  }
})

test('A stale preparation cannot rez the next copy of the same ice at the same price', () => {
  const g = movement({ dark: 2 })
  const offer = () => g.project('corp').prepare!.actions.find(a => a.kind === 'rez')!
  const first = offer()
  pass(g)
  pass(g) // Leave the first copy unrezzed.
  assert.notEqual(offer().card, first.card)
  assert.notEqual(offer().key, first.key)
  g.applyTiming({ side: 'corp', settings: { prepared: first.key } })
  pass(g)
  assert.equal(g.actingSeat, 'corp')
  assert.equal(g.run?.ice?.rezzed, false)
  assert.ok(g.project('corp').actions.some(a => a.kind === 'rez' && a.card !== first.card))
})

test('Ask on rez waits through the Corp follow-up and expires when the ice stays dark', () => {
  for (const rez of [false, true]) {
    const g = movement({ yagi: true })
    pass(g)
    const offer = g.project('runner').prepare!
    assert.equal(offer.when, 'rez')
    assert.deepEqual(offer.actions.map(a => a.kind), ['ask'])
    prepare(g, 'runner', 'ask')
    if (rez) {
      step(g, 'rez')
      assert.equal(g.actingSeat, 'corp')
      assert.ok(g.project('corp').actions.some(a => a.id === 'project_yagi_uda'))
    }
    pass(g)
    assert.equal(g.actingSeat, 'runner')
    if (rez) {
      assert.equal(g.project('runner').window, 'approach-ice')
      pass(g)
      assert.equal(g.project('runner').window, 'encounter-ice')
    } else {
      assert.equal(g.project('runner').phase, 'movement')
      assert.equal(g.project('runner').window, undefined)
    }
  }
})

test('Ask on rez follows the approached ice through an unrelated rez in the same window', () => {
  for (const rez of [false, true]) {
    const g = movement()
    const nico = install(g, 'nico_campaign', 'new')
    pass(g)
    prepare(g, 'runner', 'ask')
    step(g, 'rez', nico)
    assert.equal(g.actingSeat, 'corp')
    assert.equal(g.project('runner').prepare?.when, 'rez')
    assert.ok(g.project('runner').prepared)
    if (rez) step(g, 'rez', g.run!.ice!)
    else pass(g)
    assert.equal(g.actingSeat, 'runner')
    assert.equal(g.project('runner').phase, rez ? 'approach-ice' : 'movement')
    assert.equal(g.preparedSide, undefined)
  }
})

test('An inward rez interrupts Approach & pass even when the install offer looks identical', () => {
  for (const rez of [false, true]) {
    const g = movement({ artist: true, dark: 0, faceup: true })
    assert.equal(g.project('corp').prepare?.window, 'inward')
    prepare(g, 'corp', rez ? 'rez' : 'continue')
    pass(g, true)
    assert.equal(g.actingSeat, 'runner')
    const v = g.project('runner')
    assert.equal(v.window, rez ? 'approach-ice' : 'encounter-ice')
    if (rez) assert.ok(v.actions.some(a => a.id === 'arissana_rocha_nahu_street_artist'))
  }
})

test('An inward preparation replaces Approach & pass and leaves the install choice to the Runner', () => {
  const g = movement({ artist: true })
  g.apply('corp', 'stop/inward/always')
  pass(g, true)
  assert.equal(g.project('corp').window, 'inward')
  prepare(g, 'runner', 'ability', 'arissana_rocha_nahu_street_artist')
  pass(g)
  assert.equal(g.project('runner').phase, 'choice')
  assert.ok(g.project('runner').actions.some(a => a.id === 'malandragem'))
  step(g, 'select')
  assert.equal(g.actingSeat, 'corp')
  assert.equal(g.project('corp').window, 'approach-ice')
  assert.ok(g.rig.some(p => p.id === 'malandragem'))
})

test('A prepared Stoneship draw gives the Corp priority again before the mandatory draw', () => {
  const { g, card } = beforeDraw(), manual = beforeDraw()
  const bluff = beforeDraw('stoneship_chart_room', 'offworld_office')
  assert.deepEqual(g.project('runner'), bluff.g.project('runner'))
  const hq = g.corp.hand.length, grip = g.runner.hand.length
  prepare(g, 'runner', 'ability', card.id)
  assert.deepEqual(g.project('corp'), manual.g.project('corp'))
  const restored = reopen(g)
  pass(g)
  prepare(bluff.g, 'runner', 'ability', card.id)
  pass(bluff.g)
  assert.deepEqual(g.project('runner'), bluff.g.project('runner'))
  pass(restored)
  assert.deepEqual(g.frame(), restored.frame())
  manual.g.apply('runner', 'hold')
  pass(manual.g)
  step(manual.g, 'ability', manual.card)
  assert.deepEqual(g.menu(), manual.g.menu())
  assert.equal(g.runner.hand.length, grip + 2)
  assert.equal(card.zone, 'discard')
  assert.equal(g.corp.hand.length, hq)
  assert.equal(g.project('corp').window, 'start-window')
  assert.ok(g.project('corp').actions.some(a => a.kind === 'rez'))
  assert.equal(g.project('runner').prepare?.when, 'act')
  prepare(g, 'runner', 'ask')
  pass(g)
  assert.equal(g.corp.hand.length, hq + 1)
  assert.equal(g.corp.clicks, 3)
  assert.equal(g.project('runner').prepare, undefined)
})

test('A prepared response binds both the copy of No Free Lunch and its ability mode', () => {
  const g = fixture()
  const first = install(g, 'no_free_lunch')
  const second = install(g, 'no_free_lunch')
  g.runner.tags = 1
  g.apply('corp', 'stop/start-window/always')
  step(g, 'keep')
  step(g, 'keep')
  const credits = g.runner.credits
  const remove = g.project('runner').prepare!.actions.find(a => a.card === second.uid && a.abilityMode === 'remove-tag')!
  g.applyTiming({ side: 'runner', settings: { prepared: remove.key } })
  pass(g)
  assert.equal(first.zone, 'installed')
  assert.equal(second.zone, 'discard')
  assert.equal(g.runner.credits, credits)
  assert.equal(g.runner.tags, 0)
})

test('A rez or a nested Spin Doctor choice converts a prepared draw to Ask in the same window', () => {
  for (const doctor of [false, true]) {
    const { g, card } = beforeDraw('stoneship_chart_room', 'nico_campaign', doctor)
    const grip = g.runner.hand.length, hq = g.corp.hand.length
    prepare(g, 'runner', 'ability', card.id)
    if (doctor) {
      step(g, 'ability')
      step(g, 'select')
      assert.equal(g.actingSeat, 'corp')
      pass(g)
    } else step(g, 'rez')
    assert.equal(g.actingSeat, 'runner')
    assert.equal(g.project('runner').window, 'start-window')
    assert.ok(g.project('runner').actions.some(a => a.card === card.uid))
    assert.equal(g.corp.hand.length, hq)
    pass(g)
    assert.equal(g.runner.hand.length, grip)
    assert.equal(card.zone, 'installed')
  }
})

test('Prepared Self-modifying Code pays two credits before the search and keeps the selection private', () => {
  const { g, card } = beforeDraw('self_modifying_code')
  const credits = g.runner.credits
  prepare(g, 'runner', 'ability', card.id)
  assert.equal(g.runner.credits, credits)
  pass(g)
  assert.equal(g.runner.credits, credits - 2)
  assert.equal(card.zone, 'discard')
  assert.equal(g.project('runner').phase, 'choice')
  assert.ok(g.project('runner').actions.some(a => a.kind === 'select'))
  assert.deepEqual(g.project('corp').actions, [])
})

test('A prepared rez waits for the stack search even when the Runner cannot afford a program', () => {
  function search(id: string) {
    const g = fixture(true)
    g.active = 'runner'
    const smc = install(g, 'self_modifying_code')
    install(g, 'palisade', 'rd')
    add(g, id, 'deck')
    start(g)
    for (const p of [...g.runner.hand]) g.move(p, 'discard')
    g.runner.credits = 2
    g.apply('runner', 'stop/approach-ice/able')
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
    prepare(g, 'corp', 'rez')
    step(g, 'ability', smc)
    assert.equal(smc.zone, 'discard')
    assert.equal(g.runner.credits, 0)
    assert.equal(g.project('runner').phase, 'choice')
    assert.deepEqual(g.project('corp').actions, [])
    assert.throws(() => g.apply('corp', 'respond'), /closed/)
    return g
  }
  const miss = search('cleaver'), hit = search('self_modifying_code')
  // Neither the timing nor the private hint reveals a zero-cost program.
  for (const seat of ['corp', 'spectator'] as const) assert.deepEqual(miss.project(seat), hit.project(seat))
  assert.deepEqual(miss.project('runner').actions.map(a => a.mode), ['decline'])
  assert.ok(miss.project('runner').pickHint)
  for (const g of [miss, reopen(miss), hit]) {
    step(g, g === hit ? 'select' : 'choice')
    assert.equal(g.rig.length, g === hit ? 1 : 0)
    const corp = g.project('corp')
    assert.equal(corp.events?.filter(e => e.kind === 'shuffle' && e.source === 'self_modifying_code').length, 1)
    assert.equal(corp.window, 'approach-ice')
    assert.ok(corp.actions.some(a => a.kind === 'rez'))
  }
})

test('In an encounter the Runner can fetch and use a breaker before a prepared Corp ability', () => {
  const g = fixture()
  g.active = 'runner'
  const smc = install(g, 'self_modifying_code')
  const breaker = add(g, 'cleaver', 'deck')
  const spin = live(g, 'spin_doctor')
  live(g, 'palisade', 'rd')
  start(g)
  g.runner.credits = 10
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  pass(g) // Approach
  assert.equal(g.project('runner').window, 'encounter-ice')
  prepare(g, 'corp', 'ability', spin.id)
  step(g, 'ability', smc)
  assert.deepEqual(g.project('corp').actions, [])
  step(g, 'select', breaker)
  step(g, 'dynamic-ability', breaker)
  assert.ok(g.run!.subs.every(s => s.broken))
  assert.equal(spin.zone, 'installed')
  assert.ok(g.project('corp').actions.some(a => a.card === spin.uid))
})

test('At the final jack-out the Corp can prepare the server toll without paying early', () => {
  const g = movement({ dark: 0 })
  const before = g.corp.credits
  assert.equal(g.project('corp').prepare?.window, 'approach-server')
  prepare(g, 'corp', 'rez', 'manegarm_skunkworks')
  pass(g)
  assert.equal(g.corp.credits, before - 2)
  assert.equal(g.project('runner').phase, 'choice')
  assert.ok(g.project('runner').actions.some(a => a.label === 'Pay 5 credits'))
})

test('An old queued rez migrates only on an exact price and generation match', () => {
  const g = movement({ yagi: true })
  // Simulate the legacy writer before server-side control signing.
  delete g['wire']
  const rez = () => g.project('corp').prepare!.actions.find(a => a.kind === 'rez')!
  const old = rez().key
  const timing = { side: 'corp' as const, settings: { prepared: old } }
  g.upgradeMenu('saved-game', 1)
  assert.notEqual(rez().key, old)
  const stale = { ...timing, settings: { prepared: old.replace('prepare/', 'prepare/1') } }
  g.refreshLegacyPreparation(stale)
  assert.notEqual(stale.settings.prepared, rez().key)
  const cost = g.corp.credits
  g.corp.credits = 0
  g.refreshLegacyPreparation(timing)
  assert.equal(timing.settings.prepared, old)
  g.corp.credits = cost
  g.refreshLegacyPreparation(timing)
  assert.equal(timing.settings.prepared, rez().key)
  g.applyTiming(timing)
  pass(g)
  assert.equal(g.corp.credits, cost - 3)
})
