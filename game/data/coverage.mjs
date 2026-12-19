// Count reprints in every product where they appear, designs once overall.
import { writeFileSync } from 'node:fs'
import { cards, cardSets, setNames, workshopCards } from '../catalog.ts'
const rows = Object.values(workshopCards)
const sets = new Map()
for (const card of rows) for (const set of cardSets(card)) {
  if (!sets.has(set)) sets.set(set, { name: setNames[set] ?? set, total: 0, active: 0 })
  const row = sets.get(set)
  row.total++
  if (cards[card.id]) row.active++
}

writeFileSync(new URL('../CARD_COVERAGE.md', import.meta.url), [
  '# Card coverage by product',
  '',
  'The workshop indexes ' + rows.length + ' designs. ' + Object.keys(cards).length +
    ' have registered rules, including the two teaching identities. ' +
    (rows.length - Object.keys(cards).length) + ' are reference only. A reprint counts in each product below.',
  '',
  'Registration allows play in eligible formats. It does not certify every interaction or translation. ' +
    'To refresh the counts, run `node --experimental-strip-types data/coverage.mjs`.',
  '',
  '| Product | Registered | Reference only |',
  '| --- | ---: | ---: |',
  ...Array.from(sets.values()).sort((a, b) => a.name.localeCompare(b.name, 'en')).map(
    ({ name, total, active }) => '| ' + name + ' | ' + active + ' | ' + (total - active) + ' |'),
  '',
].join('\n'))
