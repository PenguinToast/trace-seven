import assert from 'node:assert/strict'
import test from 'node:test'
import { maxDeckLabels, newLabelId, type DeckPrefs } from '../../deckOrganization.ts'
import { applyLabels, liveChanges, nextMembership, type LabelChange } from '../../ui/workshop/labelChanges.ts'

const label = (name: string) => ({ name, color: 'mint' as const })

test('an untouched or reverted mixed label preserves individual memberships and stars', () => {
  const all = nextMembership(undefined, undefined)
  assert.equal(all, true)
  const none = nextMembership(undefined, all)
  assert.equal(none, false)
  const unchanged = nextMembership(undefined, none)
  assert.equal(unchanged, undefined)

  const prefs: DeckPrefs = {
    labels: { l: label('League'), c: label('Cup'), h: label('Local') },
    decks: {
      a: { labels: ['l', 'c', 'h'], recent: 7 },
      b: { labels: ['h'], favorite: true, archived: true },
      c: { labels: ['h'] },
    },
  }
  const changes = new Map<string, LabelChange>([['c', { checked: all }], ['h', { checked: none }]])
  const next = applyLabels(prefs, ['a', 'b'], changes, unchanged)!
  assert.deepEqual(next.decks.a, { labels: ['l', 'c'], recent: 7 })
  assert.deepEqual(next.decks.b, { labels: ['c'], favorite: true, archived: true })
  assert.equal(next.decks.c, prefs.decks.c)
})

test('only the final label count matters, and one over-limit deck blocks the whole batch', () => {
  const labels = Array.from({ length: maxDeckLabels }, (_, i) => String(i))
  const prefs: DeckPrefs = {
    decks: { full: { labels }, empty: { recent: 9 } },
    labels: Object.fromEntries(labels.map(id => [id, label(id)])),
  }
  const ids = ['empty', 'full']
  const changes = new Map<string, LabelChange>([['new', { checked: true, create: label('New') }]])
  assert.equal(applyLabels(prefs, ids, changes, true), undefined)
  assert.deepEqual(prefs.decks.empty, { recent: 9 })
  assert(!prefs.labels.new)
  changes.set('0', { checked: false })
  const next = applyLabels(prefs, ids, changes, true)!
  assert.deepEqual(next.decks.full, { labels: [...labels.slice(1), 'new'], favorite: true })
  assert.deepEqual(next.decks.empty, { labels: ['new'], recent: 9, favorite: true })
  assert.deepEqual(next.labels.new, label('New'))
})

test('a pending assignment follows a renamed label and never revives a deleted ID', () => {
  const changes = new Map<string, LabelChange>([['original', { checked: true }]])
  const prefs: DeckPrefs = {
    decks: { a: { labels: ['replacement'] } },
    labels: { original: label('Renamed'), replacement: label('Old name') },
  }
  assert.deepEqual(applyLabels(prefs, ['b'], changes)!.decks.b.labels, ['original'])
  delete prefs.labels.original
  assert.equal(applyLabels(prefs, ['b'], changes), prefs)
})

test('concurrent creations share an ID and keep the existing spelling and color', () => {
  const id = newLabelId('Ｃｕｐ', {})
  const prefs: DeckPrefs = { decks: {}, labels: { [id]: { name: 'Ｃｕｐ', color: 'blue' } } }
  const changes = new Map([[newLabelId('cup', {}), { checked: true, create: label('cup') }]])
  const next = applyLabels(prefs, ['b'], changes)!
  assert.deepEqual(next.labels, prefs.labels)
  assert.deepEqual(next.decks.b.labels, [id])
})

test('a stale staged creation cannot revive a deleted ID or select its same-name replacement', () => {
  const id = newLabelId('Cup', {})
  const pending = new Map([[id, { checked: true, create: label('Cup') }]])
  const deleted = [id]
  assert.equal(liveChanges({}, pending, deleted).size, 0)
  const replacement = newLabelId('Ｃｕｐ', {}, deleted)
  assert.notEqual(replacement, id)
  const prefs: DeckPrefs = { decks: {}, labels: { [replacement]: label('Ｃｕｐ') }, deleted }
  // The dialog might see the replacement before learning of the deletion.
  assert.equal(liveChanges(prefs.labels, pending).size, 0)
  assert.equal(liveChanges(prefs.labels, pending, deleted).size, 0)
  assert.equal(applyLabels(prefs, ['b'], pending), prefs)
})
