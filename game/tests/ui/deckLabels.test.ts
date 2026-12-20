import assert from 'node:assert/strict'
import test from 'node:test'
import { deckLabelKey, maxDeckLabels } from '../../deckOrganization.ts'
import { applyLabels, nextMembership } from '../../ui/workshop/labelChanges.ts'

test('an untouched or reverted mixed label preserves individual memberships and stars', () => {
  const all = nextMembership(undefined, undefined)
  assert.equal(all, true)
  const none = nextMembership(undefined, all)
  assert.equal(none, false)
  const unchanged = nextMembership(undefined, none)
  assert.equal(unchanged, undefined)

  const org = {
    a: { labels: ['League', 'Ｃｕｐ', 'LOCAL'], recent: 7 },
    b: { labels: ['Local'], favorite: true, archived: true },
    c: { labels: ['Local'] },
  }
  const changes = new Map([
    [deckLabelKey('Cup'), { name: 'Cup', checked: all }],
    [deckLabelKey('Local'), { name: 'Local', checked: none }],
  ])
  const next = applyLabels(org, ['a', 'b'], changes, unchanged)!
  assert.deepEqual(next.a, { labels: ['League', 'Ｃｕｐ'], recent: 7 })
  assert.deepEqual(next.b, { labels: ['Cup'], favorite: true, archived: true })
  assert.equal(next.c, org.c)
})

test('only the final label count matters, and one over-limit deck blocks the whole batch', () => {
  const labels = Array.from({ length: maxDeckLabels }, (_, i) => String(i))
  const org = { full: { labels }, empty: { recent: 9 } }
  const ids = ['empty', 'full']
  const changes = new Map([['new', { name: 'New', checked: true }]])
  assert.equal(applyLabels(org, ids, changes, true), undefined)
  assert.deepEqual(org.empty, { recent: 9 })
  changes.set('0', { name: '0', checked: false })
  const next = applyLabels(org, ids, changes, true)!
  assert.deepEqual(next.full, { labels: [...labels.slice(1), 'New'], favorite: true })
  assert.deepEqual(next.empty, { labels: ['New'], recent: 9, favorite: true })
})
