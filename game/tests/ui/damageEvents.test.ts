import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import type { View } from '../../types.ts'
import { boardEvents } from '../../logEvents.ts'
import { boardChanges } from '../../ui/table/boardChanges.ts'
import { gripLosses, sharedDamageCut } from '../../ui/table/cardLoss.ts'

const samples = examples('damageEvents')
const hits = (a: View, b: View) => boardEvents(a, b).filter(e => e.kind === 'damage')

test('Report only damage that survived prevention, independently of the log wording', () => {
  const ice = { uid: '86UT8AlWwvFZes', id: 'karuna', server: 'hq' }
  const before = samples.view('report-only-damage-that-survived/before')
  const interrupt = samples.view('report-only-damage-that-survived/interrupt')
  assert.deepEqual(hits(before, interrupt), [])
  assert.deepEqual(interrupt.incomingDamage, { source: ice.id, type: 'net', amount: 2, prevented: 0 })
  const after = { ...samples.view('report-only-damage-that-survived/after'), log: [] }
  const [receipt] = hits(interrupt, after)
  assert.equal(receipt.amount, 1)
  assert.equal(receipt.source, ice.id)
  assert.equal(receipt.sourceUid, ice.uid)
  const card = before.runner.hand.at(-1)!
  assert.deepEqual(receipt.lost, [{ id: card.id, uid: card.uid }])
  assert.deepEqual(boardEvents(interrupt, after).find(e => e.kind === 'prevent')?.damage,
    { type: 'net', prevented: 1, remaining: 1 })
  assert.ok(boardChanges(interrupt, after).some(c => c.label === '1 net damage · Karunā'))
  const blocked = samples.view('report-only-damage-that-survived/blocked')
  assert.equal(blocked.incomingDamage, undefined)
  assert.deepEqual(hits(after, blocked), [])
  const protection = boardEvents(after, blocked).find(e => e.kind === 'prevent')
  assert.equal(protection?.id, 'prana_condenser')
  assert.deepEqual(protection?.damage, { type: 'net', prevented: 1, remaining: 0 })
})

test('Damage singles out the installed copy without disclosing hidden sources or central handles', () => {
  const ice = { uid: '-zgnpsCwyWYB3F', id: 'karuna', server: 'rd' }
  const trap = { uid: 'sYwrQ8o_8T8CXl', id: 'urtica_cipher', server: 'remote1' }
  const inHQ = { uid: '9OhLtaUp7VLyp-', id: 'neurospike' }
  for (const [index, viewer] of (['runner', 'corp', 'spectator', 'omni'] as const).entries()) {
    const [first, second, third] = samples.view('damage-singles-out-the-installed/view', index).events!.filter(e => e.kind === 'damage')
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
  const before = samples.frame('keep-duplicate-losses-order-even/before')
  const handles = before.runner.runner.hand.slice(-2).reverse().map(c => c.uid)
  for (const [index, side] of (['runner', 'corp'] as const).entries()) {
    const after = samples.view('keep-duplicate-losses-order-even/after', index)
    if (side === 'runner') assert.notEqual(after.runner.hand[0].uid, handles[0])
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
    assert.deepEqual(hits(after, samples.view('keep-duplicate-losses-order-even/view', index)), [])
  }
})

test('An interrupt never gives the waiting player or public spectators the hidden source of damage', () => {
  const hidden = { uid: 'sUaCutnJ_P4ii2', id: 'neurospike' }
  for (const [index, viewer] of (['runner', 'corp', 'omni', 'spectator'] as const).entries()) {
    const threat = samples.view('interrupt-never-gives-the-waiting/threat', index).incomingDamage
    assert.equal(threat?.amount, 1)
    assert.equal(threat?.source, viewer === 'corp' || viewer === 'omni' ? hidden.id : undefined)
  }
  assert(!JSON.stringify(samples.view('interrupt-never-gives-the-waiting/spectator').events).includes(hidden.id))
})

test('Only the last hit flatlines, and its concealed source is disclosed only to its owner', () => {
  const hidden = { uid: 'sUaCutnJ_P4ii2', id: 'neurospike' }
  const before = samples.frame('only-the-last-hit-flatlines/before')
  const after = samples.frame('only-the-last-hit-flatlines/after')
  for (const side of ['runner', 'corp'] as const) {
    const [first, fatal] = hits(before[side], after[side])
    assert.equal(first.lethal, false)
    assert.equal(first.lost[0].id, before.runner.runner.hand[0].id)
    assert.equal(fatal.lethal, true)
    assert.deepEqual(fatal.lost, [])
    assert.equal(fatal.source, side === 'corp' ? hidden.id : undefined)
    const result = after[side].flatline
    assert.ok(result?.kind === 'damage')
    assert.equal(result.source, fatal.source)
  }
  assert.deepEqual(hits(before.runner, after.corp), [])
})
