// Independent fixture for the public test seeds. A shuffled pile keeps
// its order when a scenario takes a specific print for a starting slot.
import assert from 'node:assert/strict'
import { createHmac } from 'node:crypto'

export function samples(seed) {
  let index = 0
  function random(n) {
    assert(Number.isSafeInteger(n) && n > 0 && n <= 2 ** 32)
    const limit = 2 ** 32 - (2 ** 32 % n)
    let word
    do {
      word = createHmac('sha256', seed).update('sample' + index++).digest().readUInt32LE()
    } while (word >= limit)
    return word % n
  }
  function shuffle(pile) {
    for (let n = pile.length; n > 1; n--) {
      const i = random(n)
      ;[pile[n - 1], pile[i]] = [pile[i], pile[n - 1]]
    }
    return pile
  }
  return { random, shuffle, get index() { return index } }
}

export function take(pile, cards, label) {
  for (const id of cards) {
    const i = pile.indexOf(id)
    assert.notEqual(i, -1, label + ' missing ' + id)
    pile.splice(i, 1)
  }
}
