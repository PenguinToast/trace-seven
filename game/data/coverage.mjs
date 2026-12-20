// Count reprints in every product where they appear, designs once overall.
import { writeFileSync } from 'node:fs'
import { catalogOnly, cards, cardSets, rebootIds, setNames, workshopCards } from '../catalog.ts'
const rows = Object.values(workshopCards).filter(card => !rebootIds.has(card.id))
const playable = rows.filter(c => cards[c.id] && !catalogOnly(c)).length
const sets = new Map()
for (const card of rows) for (const set of cardSets(card)) {
  if (set.startsWith('reboot_')) continue
  if (!sets.has(set)) sets.set(set, { name: setNames[set] ?? set, total: 0, active: 0 })
  const row = sets.get(set)
  row.total++
  if (cards[card.id] && !catalogOnly(card)) row.active++
}

writeFileSync(new URL('../CARD_COVERAGE.md', import.meta.url), [
  '# Card coverage by product',
  '',
  'The workshop indexes ' + rows.length + ' FFG and NSG designs. ' + playable +
    ' are playable, including the two teaching identities. ' +
    (rows.length - playable) + ' are reference only. A reprint counts in each product below.',
  '',
  '[Reboot](REBOOT.md) has its own coverage table. It counts rebalanced designs separately from the originals.',
  '',
  'The playable count excludes draft, campaign and NAPD multiplayer designs. It does not certify every interaction or translation. ' +
    'To refresh the counts, run `node --experimental-strip-types data/coverage.mjs`.',
  '',
  '| Product | Playable | Reference only |',
  '| --- | ---: | ---: |',
  ...Array.from(sets.values()).sort((a, b) => a.name.localeCompare(b.name, 'en')).map(
    ({ name, total, active }) => '| ' + name + ' | ' + active + ' | ' + (total - active) + ' |'),
  '',
].join('\n'))
