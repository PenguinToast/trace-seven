import * as L from '../../engine/logMessages.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import type { View } from '../../types.ts'
import { boardEvents } from '../../logEvents.ts'
import { boardChanges } from '../../ui/table/boardChanges.ts'
import { gripLosses, sharedDamageCut } from '../../ui/table/cardLoss.ts'
import { add, exercise, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'

const hits = (a: View, b: View) => boardEvents(a, b).filter(e => e.kind === 'damage')

test('Report only damage that survived prevention, independently of the log wording', () => {
  const g = fixture()
  const ice = live(g, 'karuna', 'hq')
  live(g, 'prana_condenser')
  const before = g.project('runner')
  g.log(L.event(L.msg('Runner suffers 2 net damage · Karunā')))
  const hit = g.damage(2, 'net', ice)
  assert.equal(hit.next().done, false)
  const interrupt = g.project('runner')
  assert.deepEqual(hits(before, interrupt), [])
  assert.deepEqual(interrupt.incomingDamage, { source: ice.id, type: 'net', amount: 2, prevented: 0 })
  const resolved = hit.next(0)
  assert.ok(resolved.done)
  const after = { ...g.project('runner'), log: [] }
  const card = g.runner.discard.at(-1)!
  const [receipt] = hits(interrupt, after)
  assert.equal(receipt.amount, 1)
  assert.equal(receipt.source, ice.id)
  assert.equal(receipt.sourceUid, ice.uid)
  assert.deepEqual(receipt.lost, [{ id: card.id, uid: card.uid }])
  assert.deepEqual(boardEvents(interrupt, after).find(e => e.kind === 'prevent')?.damage,
    { type: 'net', prevented: 1, remaining: 1 })
  assert.ok(boardChanges(interrupt, after).some(c => c.label === '1 net damage · Karunā'))
  exercise(g.damage(1, 'net', ice))
  const blocked = g.project('runner')
  assert.equal(blocked.incomingDamage, undefined)
  assert.deepEqual(hits(after, blocked), [])
  const protection = boardEvents(after, blocked).find(e => e.kind === 'prevent')
  assert.equal(protection?.id, 'prana_condenser')
  assert.deepEqual(protection?.damage, { type: 'net', prevented: 1, remaining: 0 })
})

test('Damage singles out the installed copy without disclosing hidden sources or central handles', () => {
  const g = fixture(true)
  live(g, 'karuna', 'hq')
  const ice = live(g, 'karuna', 'rd')
  const trap = install(g, 'urtica_cipher', 'new')
  const inHQ = add(g, 'neurospike')
  exercise(g.damage(1, 'net', ice))
  exercise(g.damage(1, 'net', trap))
  exercise(g.damage(1, 'net', inHQ))
  for (const viewer of ['runner', 'corp', 'spectator', 'omni'] as const) {
    const [first, second, third] = g.project(viewer).events!.filter(e => e.kind === 'damage')
    const privateView = viewer === 'corp' || viewer === 'omni'
    assert.equal(first.sourceUid, ice.uid)
    assert.equal(second.source, privateView ? trap.id : undefined)
    assert.equal(second.sourceUid, privateView ? trap.uid : undefined)
    assert.equal(third.source, privateView ? inHQ.id : undefined)
    assert.equal(third.sourceUid, undefined)
    assert.equal(sharedDamageCut([first, second, third]), 'net')
  }
})

test('Keep duplicate losses in order even after a separate trash, a return to hand and a redraw', () => {
  const g = fixture()
  for (const card of g.runner.hand.slice()) g.move(card, 'deck')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  const before = g.frame()
  exercise(g.damage(2, 'meat'))
  const lost = g.runner.discard.slice(-2)
  const handles = lost.map(c => c.uid)
  exercise(g.trash(g.runner.hand[0]))
  add(g, 'conduit')
  exercise(g.damage(1, 'core'))
  g.move(lost[0], 'hand')
  exercise(g.draw('runner', 2))
  assert.notEqual(lost[0].uid, handles[0])
  for (const side of ['runner', 'corp'] as const) {
    const after = g.project(side)
    const damage = hits(before[side], after)
    assert.equal(after.runner.hand.length, before[side].runner.hand.length)
    assert.deepEqual(damage.map(h => [h.type, h.amount, h.lost.map(c => c.id)]), [
      ['meat', 2, ['sure_gamble', 'sure_gamble']],
      ['core', 1, ['conduit']],
    ])
    assert.deepEqual(damage[0].lost.map(c => c.uid), side === 'runner' ? handles : [undefined, undefined])
    assert.equal(sharedDamageCut([damage[0]]), 'meat')
    assert.equal(sharedDamageCut([damage[1]]), undefined)
    assert.equal(sharedDamageCut(damage), undefined)
    // The public recap keeps both copies, including the one now back in
    // hand. It excludes the separate trash and carries no hand handles.
    assert.deepEqual(gripLosses(damage), [
      { id: 'sure_gamble', facedown: false },
      { id: 'sure_gamble', facedown: false },
      { id: 'conduit', facedown: false },
    ])
    assert.deepEqual(hits(after, g.project(side)), [])
  }
})

test('An interrupt never gives the waiting player or public spectators the hidden source of damage', () => {
  const g = fixture(true)
  const hidden = add(g, 'neurospike')
  live(g, 'prana_condenser')
  const hit = g.damage(1, 'net', hidden)
  assert.equal(hit.next().done, false)
  for (const viewer of ['runner', 'corp', 'omni', 'spectator'] as const) {
    const threat = g.project(viewer).incomingDamage
    assert.equal(threat?.amount, 1)
    assert.equal(threat?.source, viewer === 'corp' || viewer === 'omni' ? hidden.id : undefined)
  }
  assert.equal(hit.next(0).done, true)
  assert(!JSON.stringify(g.project('spectator').events).includes(hidden.id))
})

test('Only the last hit flatlines, and its concealed source is disclosed only to its owner', () => {
  const g = fixture()
  const hidden = add(g, 'neurospike')
  g.runner.hand.length = 1
  const before = g.frame()
  const [lost] = g.runner.hand
  exercise(g.damage(1, 'net'))
  assert.throws(() => exercise(g.damage(1, 'net', hidden)))
  const after = g.frame()
  for (const side of ['runner', 'corp'] as const) {
    const [first, fatal] = hits(before[side], after[side])
    assert.equal(first.lethal, false)
    assert.equal(first.lost[0].id, lost.id)
    assert.equal(fatal.lethal, true)
    assert.deepEqual(fatal.lost, [])
    assert.equal(fatal.source, side === 'corp' ? hidden.id : undefined)
    const result = after[side].flatline
    assert.ok(result?.kind === 'damage')
    assert.equal(result.source, fatal.source)
  }
  assert.deepEqual(hits(before.runner, after.corp), [])
})
