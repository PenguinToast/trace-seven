import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, validate, type Deck } from '../../../catalog.ts'
import { matchups } from '../decks.ts'
import { checkRotation, standardRotation } from './standard_rotation.ts'

const key = (d: Deck) => JSON.stringify([d.identity, Object.entries(d.cards).sort()])

test('Repeat rotation keeps the original title pools, identities and legal registrations', () => {
  const { cycle, pairs } = standardRotation()
  const excluded = new Set([...matchups('swiss'), ...matchups('dev')].flat().map(key))
  const checked = new Set<string>()
  const before = matchups('standard').flat().map(key)
  for (const round of [0, cycle - 1, cycle, cycle + 1, 2*cycle - 1]) {
    const stock = matchups('standard', round)
    for (const [index, pair] of pairs(round).entries()) {
      const old = stock[index]
      if (round < cycle) assert.deepEqual(pair, old)
      for (const [side, deck] of pair.entries()) {
        assert.equal(deck.identity, old[side].identity)
        const k = key(deck)
        assert.equal(excluded.has(k), false)
        if (checked.has(k)) continue
        checked.add(k)
        assert.deepEqual(validate(deck), [])
        assert.deepEqual(Object.keys(deck.cards).sort(), Object.keys(old[side].cards).sort())
        const rules = (d: Deck) => Object.entries(d.cards).flatMap(([id, n]) => {
          const c = cards[id]
          return Array(n).fill([c.faction, c.type, c.points, c.subtypes.includes('icebreaker')].join('/'))
        }).sort()
        assert.deepEqual(rules(deck), rules(old[side]))
      }
    }
  }
  assert.deepEqual(matchups('standard').flat().map(key), before)
  assert.throws(() => pairs(2*cycle))
  const evidence = checkRotation(240)
  assert.equal(evidence.revised - evidence.original, evidence.changed[0] + evidence.changed[1])
  assert.ok(evidence.residual < (evidence.games - evidence.original) / 100)
})
