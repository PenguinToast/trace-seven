import test from 'node:test'
import assert from 'node:assert/strict'
import { formatName, formatSpec } from '../../catalog.ts'
import type { Organization } from '../../deckOrganization.ts'
import { english } from '../../engine/messages.ts'
import { library } from '../../lists.ts'
import { defaultFilters, familyOf, filterDecks, labelNames, type Entry, type Filters } from '../../ui/deckFilterModel.ts'
import { formatLabel } from '../../ui/formatLabel.ts'

const preset = library['reboot-precon-20']
const saved = { ...preset, format: 'standard' }
const entries: Entry[] = [
  { id: 'old', group: 'saved', deck: saved },
  { id: 'copy', group: 'saved', deck: saved },
  { id: 'original', group: 'preconstructed', deck: preset },
]
const org: Organization = {
  old: { archived: true, recent: 12, labels: ['Café'], favorite: true },
  original: { labels: ['Café', 'Rush'], favorite: true, recent: 11 },
  copy: { labels: ['CAFÉ'], recent: 10 },
}
function ids(options: Partial<Filters>, selected?: string) {
  return filterDecks(entries, org, { ...defaultFilters, ...options }, selected,
    (a, b) => a.deck.name.localeCompare(b.deck.name)).items.map(e => e.id)
}

test('shared labels intersect across saved and built-in decks without conflating names or editions', () => {
  const labels = ['Cafe\u0301', 'ＲＵＳＨ']
  assert.deepEqual(labelNames(['Café', 'CAFÉ', ...labels]), ['Café', 'ＲＵＳＨ'])
  assert.deepEqual(ids({ labels }), ['original'])
  assert.deepEqual(ids({ labels, scope: 'saved' }), [])
  assert.deepEqual(ids({ labels, scope: 'favorites', source: 'preconstructed' }), ['original'])
  assert.deepEqual(ids({ family: 'standard', labels: ['café'] }), ['copy'])
  assert.equal(familyOf(entries[2]), 'reboot')
})

test('Recent orders across sources and archiving cannot remove an active match choice', () => {
  assert.deepEqual(ids({ scope: 'recent' }), ['original', 'copy'])
  assert.deepEqual(ids({ scope: 'archived' }), ['old'])
  assert.deepEqual(ids({ scope: 'favorites' }, 'old'), ['old', 'original'])
  assert.deepEqual(ids({ scope: 'favorites' }), ['original'])
  assert.deepEqual(entries.map(d => d.id), ['old', 'copy', 'original'])
})

test('Reboot is identified by pool alone, while decks under different NSG lists remain distinguishable', () => {
  const t = (key: string) => key
  const reboot = formatSpec(preset.format)!
  assert.deepEqual(reboot.pool.lists.filter(Boolean), [])
  assert.equal(formatLabel(preset.format, t), 'Reboot · ' + reboot.pool.name)
  assert.equal(english(formatName(preset.format)), formatLabel(preset.format, t))
  assert.equal(formatSpec('standard')?.pool.id, formatSpec('open')?.pool.id)
  assert.notEqual(formatLabel('standard', t), formatLabel('open', t))
  assert.match(formatLabel('open', t), /No list$/)
})
