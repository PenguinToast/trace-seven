import assert from 'node:assert/strict'
import test from 'node:test'
import { InvalidIceInstall, type Match } from '../../engine.ts'
import type { Piece } from '../../engine/api.ts'
import { add, fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

function destination(g: Match, card?: Piece, server = 'rd') {
  const a = g.project('corp').actions.find((a) => a.server === server && (!card || a.card === card.uid))
  assert.ok(a)
  return a
}

function layered() {
  const g = fixture()
  const inner = install(g, 'palisade', 'rd')
  const hosted = install(g, 'saci')
  hosted.uid = 'hosted'
  const middle = install(g, 'whitespace', 'rd')
  const outer = install(g, 'palisade', 'rd')
  const incoming = add(g, 'ping')
  incoming.uid = 'incoming'
  g.corp.credits = 2
  start(g)
  return { g, inner, middle, outer, hosted, incoming }
}

test('planning an ice install trashes the same copies in one batch as manual selection, including hosted cards', () => {
  const manual = layered()
  const { g, incoming, inner, middle, outer, hosted } = layered()
  const a = destination(g, incoming)
  assert.deepEqual(a.iceInstall, { server: 'rd', cost: 3, minimum: 1 })
  assert.equal(destination(g, incoming, 'hq').iceInstall, undefined)
  assert.deepEqual(g.project('runner').actions, [])
  const planned = g.record('corp', a.key, [outer.uid, inner.uid])
  assert.deepEqual(g.servers.find((s) => s.id === 'rd')!.ice, [middle, incoming])
  assert.equal(hosted.zone, 'discard')
  assert.equal(hosted.marks.byGame, 1)
  assert.equal(inner.marks.trashBatch, outer.marks.trashBatch)
  assert.equal(inner.marks.trashBatch, hosted.marks.trashBatch)
  assert.equal(g.corp.credits, 1)

  const old = manual.g
  const input = old.record('corp', destination(old, manual.incoming).key)
  assert.equal('trashIce' in input, false)
  assert.match(old.project('corp').prompt!, /afford/)
  step(old, 'select', manual.outer)
  step(old, 'select', manual.inner)
  step(old, 'choice')
  for (const side of ['corp', 'runner'] as const) {
    const { actions: _plannedMenu, ...plannedBoard } = g.project(side)
    const { actions: _oldMenu, ...oldBoard } = old.project(side)
    assert.deepEqual(plannedBoard, oldBoard)
  }
  assert.deepEqual(g.menu(), old.menu())
  const restored = layered().g
  restored.restoreMenu(restored.menu().reverse())
  restored.resume('corp', JSON.parse(JSON.stringify(planned)))
  assert.deepEqual(restored.frame(), g.frame())
})

test('invalid or unaffordable ice plans leave the action, click, and board intact', () => {
  const g = fixture()
  const inner = install(g, 'palisade', 'rd')
  install(g, 'palisade', 'rd')
  const elsewhere = install(g, 'ping', 'hq')
  const upgrade = install(g, 'anoetic_void', 'rd')
  const incoming = add(g, 'whitespace')
  g.corp.credits = 1
  start(g)
  const before = g.frame()
  const a = destination(g, incoming)
  a.iceInstall!.minimum = 0 // A projected quote cannot change the live menu.
  for (const uids of [[], [elsewhere.uid], [upgrade.uid], [incoming.uid], [inner.uid, inner.uid], ['missing']])
    assert.throws(() => g.record('corp', a.key, uids), InvalidIceInstall)
  assert.throws(() => g.apply('runner', a.key, [inner.uid]))
  assert.throws(() => g.apply('corp', 'concede', [inner.uid]))
  assert.throws(() => g.apply('corp', before.corp.actions.find((o) => o.kind === 'credit')!.key, []))
  assert.throws(() => g.apply('corp', destination(g, incoming, 'new').key, []))
  assert.deepEqual(g.frame(), before)
  g.apply('corp', a.key, [inner.uid])
  assert.equal(g.corp.credits, 0)
  assert.equal(g.corp.clicks, before.corp.corp.clicks - 1)
  assert.equal(elsewhere.zone, 'installed')
  assert.equal(upgrade.zone, 'installed')
  assert.throws(() => g.apply('corp', a.key, [inner.uid]), /stale/)
})

test('keep-all includes Cybersand credits, preserves manual funding, and expires before the next installation', () => {
  const g = fixture()
  install(g, 'palisade', 'rd')
  install(g, 'ping', 'rd')
  const bank = live(g, 'cybersand_harvester')
  bank.counters.credit = 2
  g.corp.credits = 1
  const incoming = add(g, 'whitespace')
  const next = add(g, 'ping')
  start(g)
  g.apply('corp', 'funding')
  const a = destination(g, incoming)
  assert.deepEqual(a.iceInstall, { server: 'rd', cost: 2, minimum: 0 })
  const input = g.record('corp', a.key, [])
  assert.deepEqual(input.trashIce, [])
  const payment = g.project('corp')
  assert.match(payment.prompt!, /How many from Cybersand Harvester/)
  g.apply('corp', payment.actions.find((o) => o.label.startsWith('1 from'))!.key)
  assert.equal(bank.counters.credit, 1)
  assert.equal(g.corp.credits, 0)
  const b = destination(g, next)
  assert.equal(b.iceInstall?.minimum, 2)
  g.apply('corp', b.key)
  assert.match(g.project('corp').prompt!, /afford/)
})

test('Secure and Protect quotes its discount on the occupied destination only', () => {
  const g = fixture()
  for (let i = 0; i < 4; i++) install(g, 'ping', 'rd')
  const op = add(g, 'secure_and_protect')
  start(g)
  const incoming = add(g, 'palisade', 'deck')
  step(g, 'play', op)
  step(g, 'select', incoming)
  const a = destination(g)
  assert.deepEqual(a.iceInstall, { server: 'rd', cost: 1, minimum: 0 })
  const pool = g.corp.credits
  g.apply('corp', a.key, [])
  assert.equal(g.corp.credits, pool - 1)
  assert.equal(incoming.zone, 'installed')
})

test('Reanimation Protocol still asks how to split the discount after the selected ice leaves', () => {
  const g = fixture()
  install(g, 'ping', 'rd')
  const clear = install(g, 'whitespace', 'rd')
  const op = add(g, 'reanimation_protocol')
  const incoming = add(g, 'palisade', 'discard')
  start(g)
  g.apply('corp', 'funding')
  step(g, 'play', op)
  const a = destination(g)
  assert.deepEqual(a.iceInstall, { server: 'rd', minimum: 0 })
  const pool = g.corp.credits
  g.apply('corp', a.key, [clear.uid])
  assert.equal(clear.zone, 'discard')
  const split = g.project('corp')
  assert.match(split.prompt!, /Divide the install and rez discount/)
  g.apply('corp', split.actions.find((o) => o.label.startsWith('0 off install'))!.key)
  assert.equal(g.corp.credits, pool - 1)
  assert.equal(incoming.rezzed, true)
})
