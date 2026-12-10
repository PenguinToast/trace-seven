import test from 'node:test'
import assert from 'node:assert/strict'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleIntelFacts } from '../../puzzles/intel.ts'
import type { Puzzle } from '../../puzzles/types.ts'

test('Intel discloses only the selected cards, order and counters from the starting position', () => {
  const base = findPuzzle('pressure-test')!
  const p: Puzzle = { ...base, intel: [
    { zone: 'rd', start: 5, count: 1 }, { zone: 'hq', show: 'count' },
    { zone: 'rd', count: 4, show: 'types' },
    { zone: 'ice', server: 'hq', counter: 'advancement' },
    { side: 'runner', resource: 'credits' },
  ] }
  const facts = puzzleIntelFacts(p)
  assert.ok(facts[0].kind === 'cards' && facts[0].start === 5 && facts[0].ids.join() === 'offworld_office')
  assert.ok(facts[1].kind === 'count' && facts[1].count === 1)
  assert.ok(facts[2].kind === 'types' && facts[2].types.join() === 'ice,ice,operation,operation')
  assert.ok(facts[3].kind === 'counter' && facts[3].value === 0)
  assert.doesNotMatch(JSON.stringify(facts), /hedge_fund|orbital_superiority|palisade|ballista/)

  const edited = structuredClone(p)
  edited.corp.deck![4] = 'bellona'
  edited.servers![0].ice![0] = { id: 'pharos', counters: { advancement: 2, power: 3 } }
  edited.runner.credits = 5
  const updated = puzzleIntelFacts(edited)
  assert.ok(updated[0].kind === 'cards' && updated[0].ids.join() === 'bellona')
  assert.ok(updated[3].kind === 'counter' && updated[3].value === 2)
  assert.ok(updated[4].kind === 'resource' && updated[4].value === 5)
  assert.doesNotMatch(JSON.stringify(updated), /power/)

  edited.intel = [{ zone: 'rd', show: 'contents' }, { zone: 'rd' }]
  const [contents, order] = puzzleIntelFacts(edited)
  edited.corp.deck!.reverse()
  const reversed = puzzleIntelFacts(edited)
  assert.deepEqual(reversed[0], contents)
  assert.notDeepEqual(reversed[1], order)
})
