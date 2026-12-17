import assert from 'node:assert/strict'
import test from 'node:test'
import { matchups } from '../../bench/neural/decks.ts'
import registrations from '../../bench/worlds2026/swiss.json' with { type: 'json' }
import { cards, fixedList, validate, type Deck } from '../../catalog.ts'
import { library } from '../../lists.ts'

const key = (deck: Deck) => JSON.stringify([deck.identity, Object.entries(deck.cards).sort()])
const swiss = Object.values(registrations) as Deck[]
const heldOut = new Set(swiss.map(key))

test('Every training round covers its whole legal pool and excludes Swiss registrations', () => {
  for (const pool of ['standard', 'open', 'all'] as const) {
    const expected = Object.values(cards).filter(c => pool === 'all' || c.formats.includes(pool))
    for (const round of [0, 1]) {
      const seen = new Set<string>()
      for (const [corp, runner] of matchups(pool, round)) {
        assert.equal(corp.side, 'corp')
        assert.equal(runner.side, 'runner')
        assert.equal(corp.format, runner.format)
        if (fixedList(corp.format)) assert.equal(pool, 'all')
        else assert.equal(corp.format, pool === 'all' ? 'open' : pool)
        for (const deck of [corp, runner]) {
          assert.deepEqual(validate(deck), [], deck.name)
          assert.ok(!heldOut.has(key(deck)), deck.name)
          seen.add(deck.identity)
          for (const id of Object.keys(deck.cards)) seen.add(id)
        }
      }
      assert.deepEqual(seen, new Set(expected.map(c => c.id)))
    }
  }
})

test('Both teaching identities play only their matching fixed lists', () => {
  const lessons = ['starter', 'boosted'].map(f => [library[f + '-corp'], library[f + '-runner']])
  assert.deepEqual(matchups('starter'), lessons)
  assert.deepEqual(matchups('all').filter(pair => fixedList(pair[0].format)), lessons)
})

test('Swiss rotation visits every held-out pairing once before repeating', () => {
  for (const deck of matchups('swiss').flat()) {
    assert.equal(deck.format, swiss.every(d => !validate({ ...d, format: 'standard' }).length) ? 'standard' : 'open')
    assert.deepEqual(validate(deck), [], deck.name)
  }
  const count = (side: Deck['side']) => swiss.filter(d => d.side === side).length
  const rounds = Math.min(count('corp'), count('runner'))
  const pairs = new Set<string>()
  for (let round = 0; round < rounds; round++) {
    const schedule = matchups('swiss', round)
    assert.equal(schedule.length, Math.max(count('corp'), count('runner')))
    assert.deepEqual(new Set(schedule.flat().map(key)), heldOut)
    for (const [corp, runner] of schedule) pairs.add(key(corp) + key(runner))
  }
  assert.equal(pairs.size, count('corp') * count('runner'))
  assert.deepEqual(matchups('swiss', rounds), matchups('swiss'))
})
