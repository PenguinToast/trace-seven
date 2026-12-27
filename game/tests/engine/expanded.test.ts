import test from 'node:test'
import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { historicalPrint } from '../../historicalPrints.ts'
import { cards, rebootIds } from '../../catalog.ts'

test('Every catalog face points to its original art or historical printing', () => {
  for (const card of Object.values(cards)) {
    for (const [i, f] of [card, ...card.faces].entries()) {
      if (rebootIds.has(card.id)) {
        assert.equal(f.art, historicalPrint('en', card.code + (i ? '/' + i : '')), card.id)
        continue
      }
      assert.match(f.art, /^\/art\/objects\//)
      assert.ok(existsSync(new URL('../../../library' + f.art, import.meta.url)), card.id)
    }
  }
})
