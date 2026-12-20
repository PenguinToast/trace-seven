import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../../catalog.ts'
import { matchups } from '../decks.ts'
import { afterRotation } from './after_rotation.ts'

test('E699 continues both curricula and changes only one Standard copy per repeated matchup', () => {
  const { rounds, counts } = afterRotation('a')
  assert.equal(rounds.length, 144)
  const roles = (id: string) => {
    const c = cards[id]
    return [c.type, c.faction, c.points, c.subtypes.includes('icebreaker')]
  }
  const seen = new Set<string>()
  for (const [i, work] of rounds.entries()) {
    const round = 336 + i
    assert.equal(work.seed, 'fresh-699-a/' + round + '/0')
    assert.equal(work.games, 432)
    assert.deepEqual(work.pairs.slice(161), matchups('varied', round))
    const covered = new Set(work.pairs.flat().flatMap(d => [d.identity, ...Object.keys(d.cards)]))
    assert.deepEqual(covered, new Set(Object.keys(cards)))
    for (const [j, old] of matchups('standard', round).entries()) {
      const pair = work.pairs[j]
      seen.add(JSON.stringify(pair.map(d => [d.identity, Object.entries(d.cards).sort()])))
      let changes = 0
      for (const [side, deck] of pair.entries()) {
        const source = old[side]
        assert.equal(deck.identity, source.identity)
        assert.deepEqual(Object.keys(deck.cards), Object.keys(source.cards))
        const edits = Object.keys(deck.cards).filter(id => deck.cards[id] !== source.cards[id])
        if (!edits.length) continue
        changes++
        assert.deepEqual(edits.map(k => deck.cards[k] - source.cards[k]).sort(), [-1, 1])
        assert.deepEqual(roles(edits[0]), roles(edits[1]))
      }
      assert.ok(changes <= 1)
    }
  }
  assert.equal(seen.size, 161 * rounds.length)
  assert.ok(counts.newPairs > counts.newPairsWithoutChanges)
  assert.equal(counts.lists.newLists,
    counts.byFormat.standard.corp.newLists + counts.byFormat.standard.runner.newLists)
})
