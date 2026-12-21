import assert from 'node:assert/strict'
import test from 'node:test'
import { replySearch, stepPenalty, type ReplyMove } from '../../ai/replySearch.ts'
import { replyUpperBound } from '../../ai/replyUpperBound.ts'

type Moves = Generator<ReplyMove<string, string>>
const model = { key: (s: string) => s, fallback: () => -Infinity, ceiling: 12, limit: 40 }

test('A complete forecast agrees on the best move after a draw and the strongest available Corp defense', () => {
  function* moves(s: string): Moves {
    if (s === 'start') {
      yield { move: 'bank', value: 3 }
      yield { move: 'draw', *chance() {
        yield { probability: 0.75, state: 'breaker' }
        yield { probability: 0.25, state: 'blank' }
      } }
    } else if (s === 'blank' || s === 'breaker') {
      yield { move: 'bank', value: 1 }
      yield { move: 'remote', *observations() { yield 'open'; yield s === 'breaker' ? 'pay' : 'blocked' } }
    } else yield { move: 'finish', value: s === 'open' ? 12 : s === 'pay' ? 8 : 0 }
  }
  const spec = { ...model, moves }
  const proof = replySearch('start', { ...spec, priority: () => 0 }).best!
  assert.equal(proof.move, 'draw')
  assert.equal(replyUpperBound('start', spec), proof.value)
  for (let limit = 0; limit < 20; limit++)
    assert.ok(replyUpperBound('start', { ...spec, limit }) >= proof.value)
})

test('An unpriced continuation after access can prevent an unsupported jack-out', () => {
  function* moves(s: string): Moves {
    if (s !== 'start') return yield { move: 'finish', value: 2 }
    yield { move: 'jack', value: 4 }
    yield { move: 'continue', *chance() {
      yield { probability: 0.5, state: 'known' }
      yield { probability: 0.25, state: undefined }
      // Another quarter of the sample has yet to be enumerated.
    } }
  }
  const spec = { ...model, moves }
  const lower = replySearch('start', { ...spec, priority: () => 0 }).best!
  assert.equal(lower.move, 'jack')
  const upper = replyUpperBound('start', spec)
  assert.equal(upper, 0.5 * 2 + 0.5 * model.ceiling - stepPenalty)
  // Four units cover both initial choices and one priced outcome.
  assert.equal(replyUpperBound('start', { ...spec, limit: 4 }), upper)
  assert.ok(upper > lower.value)
})

test('One affordable stopping rez bounds the attack even with unpriced defenses and a way to stop searching', () => {
  function* moves(s: string): Moves {
    if (s === 'start') {
      yield { move: 'attack', *observations() { yield 'wall'; yield undefined } }
      yield { move: 'illegal bypass', *observations() {} }
      yield { move: 'empty stack', *chance() {} }
    }
  }
  const fallback = (s: string) => s === 'wall' ? 2 : 1
  assert.equal(replyUpperBound('start', { ...model, moves, fallback }), 2 - stepPenalty)
  assert.equal(replyUpperBound('start', { ...model, moves }), -Infinity)
})

test('A repeated decision and a fresh unkeyed continuation both stay optimistic under a work cap', () => {
  function* moves(s: string): Moves {
    yield { move: 'wait', value: 1 }
    yield { move: 'repeat', *observations() { yield s } }
  }
  const spec = { ...model, moves }
  assert.equal(replySearch('start', { ...spec, priority: () => 0 }).best?.value, 1)
  assert.equal(replyUpperBound('start', spec), model.ceiling - stepPenalty)
  assert.ok(replyUpperBound('start', { ...spec, key: () => undefined, limit: 8 }) > 11)
})
