import test from 'node:test'
import assert from 'node:assert/strict'
import { deckIssues } from '../../catalog.ts'
import { canPair, editionDecks, library } from '../../lists.ts'
import { defaultChoice } from '../../ruleChoice.ts'
import { practicePair, practiceRules, practiceSets } from '../../ui/practiceRules.ts'

const format = 'history:standard-terminal_directive_cards:napd_mwl_1_2'
const exact = { exact: format }
const runner = library['original-criminal'], corp = library['original-jinteki']

test('Skirmish keeps a legal opponent and uses the chosen edition without editing saved decks', () => {
  const all = { modern: library['spar-anarch'], runner, corp, teaching: library['starter-runner'] }
  const before = { side: 'runner' as const, key: 'modern', enemy: 'corp' }
  const pair = practicePair(all, before, exact)
  assert.deepEqual(pair, { ...before, key: 'runner' })
  const lists = editionDecks(all, pair.side, format)
  assert.ok(deckIssues(lists.modern).length)
  assert(!lists.teaching)
  const player = lists[pair.key], ai = editionDecks(all, 'corp', format)[pair.enemy]
  assert(canPair(player, ai))
  for (const d of [player, ai]) {
    assert.deepEqual(deckIssues(d), [])
    assert.equal(d.format, format)
  }
  assert.equal(runner.format, 'unlimited')
  assert.equal(corp.format, 'unlimited')
  assert.deepEqual(practiceSets(format), [])
  assert.deepEqual(practicePair(all, pair, { exact: 'starter' }), pair)
  assert.deepEqual(practicePair(all, before, null), before)
})

test('A workshop test preserves its own rules even without a legal same-format opponent', () => {
  const saved = { ...runner, format }
  const modern = library['spar-hb']
  assert.deepEqual(practiceRules(library, ''), defaultChoice)
  assert.equal(practiceRules(library, '', null), null)
  assert.deepEqual(practiceRules(library, '', exact), exact)
  assert.equal(practiceRules({ runner, corp }, ''), null)
  assert.deepEqual(practiceRules({ saved, corp }, 'saved', defaultChoice), exact)
  assert.equal(practiceRules({ saved, modern }, 'saved', defaultChoice), null)
  assert.equal(practiceRules({ ...library, boxed: { ...modern, format: 'core' } }, 'boxed', exact), null)
  assert.deepEqual(practiceRules(library, 'boosted-corp', exact), { exact: 'boosted' })
})
