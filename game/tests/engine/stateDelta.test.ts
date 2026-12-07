import assert from 'node:assert/strict'
import test from 'node:test'
import { applyStateDelta, stateDelta, type StateDelta } from '../../engine/stateDelta.ts'

function stored(before: unknown, after: unknown) {
  return JSON.parse(JSON.stringify(stateDelta(before, after))) as StateDelta
}

test('sibling resolutions share unchanged cards and independently advance a suspended effect', () => {
  const deal = {
    cards: Array.from({ length: 80 }, (_, i) => ({ uid: 'card-' + i, counters: { agenda: 1 } })),
    stack: [{ op: 'encounter', at: 'triggers' }, { op: 'psi', at: 'runnerBid', corpBid: 1 }],
    flag: true as boolean | null,
  }
  const start = applyStateDelta<typeof deal>(undefined, stored(undefined, deal))
  const paid = structuredClone(deal)
  paid.cards[47].counters.agenda--
  paid.stack[1].at = 'payRunner'
  paid.stack.push({ op: 'payment', at: 'allocate' })
  paid.flag = null
  const delta = stored(start, paid)
  assert.ok(!JSON.stringify(delta).includes('card-'))
  const result = applyStateDelta(start, delta)
  assert.deepEqual(result, paid)
  assert.equal(result.cards[46], start.cards[46])
  assert.equal(result.stack[0], start.stack[0])
  const other = { cards: deal.cards, stack: deal.stack.slice(0, 1) }
  assert.deepEqual(applyStateDelta(start, stored(start, other)), other)
  assert.deepEqual(start, deal)
  assert.equal(applyStateDelta(start, stored(start, deal)), start)
})

test('a draw and rolling event window store only the cut and new events', () => {
  const events = Array.from({ length: 256 }, (_, offset) => ({ kind: 'credit', offset }))
  const deck = events.map(e => 'copy-' + e.offset)
  const before = { events, deck }
  const after = { events: [...events.slice(2), { kind: 'draw', offset: 256 }], deck: deck.slice(1) }
  const delta = stored(before, structuredClone(after))
  assert.ok(JSON.stringify(delta).length < 100)
  assert.deepEqual(applyStateDelta(before, delta), after)
  const repeated = ['pass', 'pass', 'pay', 'pass', 'pay']
  const next = ['pass', 'pay', 'draw', 'pass', 'pay']
  assert.deepEqual(applyStateDelta(repeated, stored(repeated, next)), next)

  // The first "pass" isn't the start of the retained window. A prior
  // field edit can also change the representation order of equal rows.
  const old = ['draw', 'pass', 'pass', { kind: 'pay', amount: 1 }, 'install']
  const rolled = ['pass', { amount: 1, kind: 'pay' }, 'install', 'rez']
  assert.deepEqual(stored(old, rolled), [-1, 2, 'rez'])
})

test('delta field names are opaque and corrupt edits cannot invent parents or write outside arrays', () => {
  const before = { constructor: 1, '': [null] }
  const after = { ['__proto__']: { secret: 1 }, '': [null, 1] }
  const result = applyStateDelta(before, stored(before, after))
  assert.deepEqual(result, after)
  assert.equal(Object.getPrototypeOf(result), Object.prototype)
  assert.deepEqual(applyStateDelta(result, stored(result, before)), before)
  for (const invalid of [null, false, [1, 3], [-2, 0], [1.5, 0], { 0: null }, { 2: [1] }, { length: [9000] }, { '': [] }])
    assert.throws(() => applyStateDelta(['a'], invalid as StateDelta), /Invalid state delta/)
  assert.throws(() => applyStateDelta(undefined, {}), /Invalid state delta/)
  assert.throws(() => applyStateDelta({ a: 1 }, [{ b: 2 }]), /Invalid state delta/)
  assert.throws(() => applyStateDelta(before, { missing: null }), /Invalid state delta/)
})
