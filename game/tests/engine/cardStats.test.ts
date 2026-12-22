import { eventByNumber, eventNumber } from '../../engine/eventWindow.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, identity, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

test('Hush owns the lost intrinsic strength or variable subroutines on its host', () => {
  for (const id of ['palisade', 'winchester']) {
    const g = fixture(true)
    const ice = live(g, id, id === 'winchester' ? 'hq' : 'new')
    const hush = add(g, 'hush')
    g.active = 'runner'
    start(g)
    step(g, 'play', hush)
    for (const viewer of ['corp', 'runner', 'spectator'] as const) {
      const changes = g.project(viewer).statChanges!.filter(s => s.uid === ice.uid)
      assert.equal(changes.length, 1)
      const [change] = changes
      assert.deepEqual(change.cause, { kind: 'card', id: hush.id, uid: hush.uid })
      if (id === 'winchester') {
        assert.equal(change.stat, 'subroutines')
        assert.equal(change.from.length, 3)
        assert.deepEqual(change.to, change.from.slice(0, -1))
      } else {
        assert.equal(change.stat, 'strength')
        assert.equal(change.from, 4)
        assert.equal(change.to, 2)
      }
    }
  }
})

test('Kit changes the approached ice on rez without disclosing its private pre-rez types', () => {
  const g = fixture(true)
  const kit = identity(g, 'rielle_kit_peddler_transhuman')
  const ice = install(g, 'winchester', 'hq')
  g.active = 'runner'
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const before = g.frame()
  step(g, 'rez', ice)
  for (const viewer of ['corp', 'omni', 'runner', 'spectator'] as const) {
    const view = g.project(viewer)
    const knew = viewer === 'corp' || viewer === 'omni'
    const prior = before[viewer]!.servers.flatMap(s => s.ice).find(f => f.uid === ice.uid)!
    const current = view.servers.flatMap(s => s.ice).find(f => f.uid === ice.uid)!
    assert.deepEqual(prior.iceTypes, knew ? ['sentry'] : undefined)
    assert.deepEqual(current.iceTypes, ['code gate', 'sentry'])
    const changes = view.statChanges!.filter(s => s.stat === 'iceTypes')
    assert.deepEqual(changes, knew ? [{
      stat: 'iceTypes', side: 'corp', uid: ice.uid, from: prior.iceTypes, to: current.iceTypes,
      cause: { kind: 'card', id: kit.id, uid: kit.uid },
    }] : [])
  }
})

test('Leech names the exact copy, and its encounter boost expires under the encounter rule', () => {
  const g = fixture(true)
  const ice = live(g, 'palisade', 'hq')
  const leeches = [install(g, 'leech'), install(g, 'leech')]
  for (const p of leeches) p.counters.virus = 2
  g.active = 'runner'
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  for (const [i, p] of leeches.entries()) {
    step(g, 'ability', p)
    assert.deepEqual(g.project('runner').statChanges, [{
      stat: 'strength', side: 'corp', uid: ice.uid, from: 2 - i, to: 1 - i,
      cause: { kind: 'card', id: 'leech', uid: p.uid }, action: g.project('runner').logMessages!.at(-1)!.action,
    }])
  }
  step(g, 'continue')
  assert.deepEqual(g.project('runner').statChanges, [{
    stat: 'strength', side: 'corp', uid: ice.uid, from: 0, to: 2,
    cause: { kind: 'rule', rule: 'encounter' },
  }])
})

test('A lasting strength change remembers its removed source through a restore and run end', () => {
  const g = fixture(true)
  const ice = live(g, 'palisade', 'hq')
  const charm = install(g, 'devil_charm')
  install(g, 'leech').counters.virus = 1
  g.active = 'runner'
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  g.apply('runner', g.project('runner').actions.find(a => a.label === 'Yes')!.key)
  const action = g.project('runner').events!.findLast(e => e.kind === 'remove' && e.uid === charm.uid)?.action
  assert.equal(action?.uid, charm.uid)
  const change = {
    stat: 'strength', side: 'corp', uid: ice.uid, from: 2, to: -4, action,
    cause: { kind: 'card', id: 'devil_charm', uid: charm.uid },
  }
  assert.deepEqual(g.project('runner').statChanges, [change])
  const restored = reopen(g)
  assert.deepEqual(restored.project('runner').statChanges, [change])
  step(restored, 'continue')
  assert.deepEqual(restored.project('runner').statChanges, [{ ...change, from: -4, to: 2 }])
})

test('Removing a tag changes a hidden agenda requirement for the Corp only', () => {
  const g = fixture(true)
  const agenda = install(g, 'freedom_of_information', 'new')
  g.runner.tags = 1
  g.active = 'runner'
  start(g)
  step(g, 'remove-tag')
  for (const viewer of ['corp', 'omni'] as const) {
    const [change] = g.project(viewer).statChanges!
    assert.equal(change.stat, 'advancement')
    assert.equal(change.uid, agenda.uid)
    assert.equal(change.from, 3)
    assert.equal(change.to, 4)
    assert.equal(change.cause.kind, 'card')
    assert.equal(change.cause.id, agenda.id)
  }
  for (const viewer of ['runner', 'spectator'] as const) assert.deepEqual(g.project(viewer).statChanges, [])
})

test('Direct Access suppresses both identities while Pelangi points to its own subtype decision', () => {
  const g = fixture(true)
  const ice = live(g, 'palisade', 'hq')
  const pelangi = install(g, 'pelangi')
  const event = add(g, 'direct_access')
  g.active = 'runner'
  start(g)
  step(g, 'play', event)
  const suppression = g.project('runner').statChanges!.filter(s => s.stat === 'suppression')
  assert.deepEqual(suppression.map(s => s.uid), [g.corp.identity.uid, g.runner.identity.uid])
  const view = g.project('runner')
  const playEvent = eventNumber(view, view.events!.find(e => e.kind === 'play' && e.uid === event.uid)!)
  for (const s of suppression) assert.deepEqual(s.cause, { kind: 'card', id: event.id, uid: event.uid, playEvent })
  g.apply('runner', g.project('runner').actions.find(a => a.mode === 'hq')!.key)
  step(g, 'ability', pelangi)
  g.apply('runner', g.project('runner').actions.find(a => a.label === 'sentry')!.key)
  for (const viewer of ['runner', 'corp', 'spectator'] as const) {
    const v = g.project(viewer)
    const [change] = v.statChanges!
    assert.equal(change.stat, 'iceTypes')
    assert.equal(change.uid, ice.uid)
    assert.deepEqual(change.to, ['barrier', 'sentry'])
    assert.equal(change.cause.kind, 'event')
    assert.equal(eventByNumber(v, change.cause.event)?.action?.uid, pelangi.uid)
  }
})

test('An Archives breach records each newly faceup card with the breach as its source', () => {
  const g = fixture(true)
  const hidden = add(g, 'hedge_fund', 'discard')
  const known = add(g, 'petty_cash', 'discard')
  hidden.faceup = false
  known.faceup = true
  g.active = 'runner'
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'archives')!.key)
  while (!hidden.faceup && g.run) step(g, 'continue')
  for (const game of [g, reopen(g)]) {
    for (const seat of ['corp', 'runner', 'spectator'] as const) {
      assert.deepEqual(game.project(seat).archivesRevealed, [{ id: hidden.id, uid: hidden.uid }])
      assert.deepEqual(game.project(seat).statChanges!.filter(s => s.stat === 'faceup'), [
        { stat: 'faceup', side: 'corp', uid: hidden.uid, from: 0, to: 1, cause: { kind: 'rule', rule: 'breach-archives' } },
      ])
    }
    while (game.runner.clicks) step(game, 'credit')
    step(game, 'end-turn')
    assert.equal(game.project('runner').archivesRevealed, undefined)
  }
})
