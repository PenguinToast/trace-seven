import assert from 'node:assert/strict'
import test from 'node:test'
import { replySearch, type ReplyMove } from '../../ai/replySearch.ts'

// An open central yields 4. Drawing first leaves time for a remote,
// but only a breaker can pay through the Corp's optional rez.
function drawLine(hit: number, limit = 40, miss = 1 - hit, unknown = false) {
  function* moves(state: string): Generator<ReplyMove<string, string>> {
    if (state === 'start') {
      yield { move: 'central', value: 4 }
      yield { move: 'draw', *chance() {
        yield { state: 'breaker', probability: hit }
        yield { state: unknown ? undefined : 'blank', probability: miss }
      } }
    } else if (state === 'breaker' || state === 'blank') {
      yield { move: 'bank', value: 1 }
      yield { move: 'remote', *observations() {
        yield 'dark'
        yield state === 'breaker' ? 'break' : 'stop'
      } }
    } else {
      yield { move: state, value: state === 'dark' ? 12 : state === 'break' ? 8 : 0 }
    }
  }
  return replySearch('start', { key: s => s, moves, priority: () => 0, limit }).best!
}

test('Choose after the draw and price the strongest legal rez in each observed hand', () => {
  const high = drawLine(0.75)
  assert.equal(high.move, 'draw')
  assert.deepEqual(high.probabilities, [0.75, 0.25])
  assert.deepEqual(high.replies.map(t => t.move), ['remote', 'bank'])
  assert.equal(high.replies[0].probabilities, undefined)
  assert.deepEqual(high.replies[0].replies.map(t => t.move), ['dark', 'break'])
  assert.ok(Math.abs(high.value - (0.75 * 7.99 + 0.25 - 0.01)) < 1e-9)
  // Averaging the two Corp choices would incorrectly recommend drawing.
  assert.equal(drawLine(0.4).move, 'central')
})

test('A Corp decision before random damage cannot depend on which card is lost', () => {
  function* moves(state: string): Generator<ReplyMove<string, string>> {
    if (state === 'start') {
      yield { move: 'save', value: 3 }
      yield { move: 'attack', *observations() { yield 'rez'; yield 'dark' } }
    } else if (state === 'rez') {
      yield { move: 'damage', *chance() {
        yield { state: 'keep breaker', probability: 0.5 }
        yield { state: 'lose breaker', probability: 0.5 }
      } }
    } else {
      yield { move: state, value: state === 'dark' ? 4 : state === 'keep breaker' ? 10 : 0 }
    }
  }
  const { best } = replySearch('start', { moves, key: s => s, priority: () => 0, limit: 12 })
  // Rezzing costs the Corp its reserve and gives an expected payoff near 5.
  // Leaving it dark gives 4. Neither option can reduce expectation below 3.
  assert.equal(best?.move, 'attack')
  assert.equal(best?.value, 3.99)
})

test('An incomplete draw distribution or a plausible unpriced miss cannot justify a run', () => {
  assert.equal(drawLine(0.95, 40, 0.05, true).move, 'central')
  for (const miss of [0, 0.1, -1, NaN])
    assert.equal(drawLine(0.95, 40, miss).move, 'central')
  assert.equal(drawLine(0.95, 2).move, 'central')
  // An impossible miss needs no continuation and has no reply slot.
  const certain = drawLine(1, 40, 0, true)
  assert.equal(certain.move, 'draw')
  assert.deepEqual(certain.probabilities, [1])
  assert.equal(certain.replies.length, 1)
})

test('Repeatedly returning to the same decision cannot manufacture a win by rerolling', () => {
  function* moves(state: string): Generator<ReplyMove<string, string>> {
    if (state === 'hit') yield { move: 'steal', value: 100 }
    else {
      yield { move: 'bank', value: 1 }
      yield { move: 'try', *chance() {
        yield { state: 'hit', probability: 0.01 }
        yield { state: 'start', probability: 0.99 }
      } }
    }
  }
  const { best } = replySearch('start', { moves, key: s => s, priority: () => 0, limit: 10 })
  assert.equal(best?.move, 'bank')
})
