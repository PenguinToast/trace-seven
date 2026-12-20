/** E652. Weight the training counts by the exact E623 development lists.
 * Only identities and copy counts enter. Never load outcomes or weights.
 * bun bench/neural/offline/realized_coverage_field.ts .neural/coverage-e652/report.json
 */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { cards } from '../../../catalog.ts'
import { familyLists } from '../families.ts'

// Digest of sorted distinct list addresses in the two E623 development grids.
const field = '074c0854ca7d129ad1c6fabbed43ba20ccbc8e5a1adf44e56f4fc9f071e1df55'
const digest = (obj: unknown) => createHash('sha256').update(JSON.stringify(obj)).digest('hex')
const { all, inputs } = JSON.parse(readFileSync(process.argv[2], 'utf8'))
const totals = new Map([
  ['c1186d17469cd83108756c3a01e0d47d3ccec09757140e986c4bdf5a7fd58f3b', [2161549, 1028359]],
  ['c056793457a4cc7b6fcb1e6e126bb571beffd7aa758aaf336634be46c188bbaf', [2142008, 1016914]],
  ['654f845cc2d7502cd69ffb4bb0f954be307aebc3836117fd97437d856131041a', [2141849, 1052599]],
])
assert.equal(all.games, 2592)
assert.deepEqual([all.steps, all.voluntary], totals.get(inputs), 'Wrong exposure totals')
const addresses = new Set<string>()
const counts = Object.fromEntries((['corp', 'runner'] as const).map(side => {
  const copies = new Map<string, number>()
  for (const deck of familyLists('dev', side)) {
    addresses.add(digest([deck.identity, Object.entries(deck.cards).sort()]).slice(0, 16))
    for (const [id, n] of Object.entries(deck.cards)) copies.set(id, (copies.get(id) ?? 0) + n)
  }
  function under(key: string, threshold: number, minOffers = 0, type?: string) {
    const ids = [...copies.keys()].filter(id => {
      const r = all.designs[id], n = r[key]
      assert(Number.isSafeInteger(n) && n >= 0 && n <= all.games)
      return n < threshold && r.offered >= minOffers && (!type || cards[id].type === type)
    })
    return { titles: ids.length, copies: ids.reduce((n, id) => n + copies.get(id)!, 0) }
  }
  const types = new Set([...copies.keys()].map(id => cards[id].type))
  return [side, { total: under('registered', all.games + 1),
    never: Object.fromEntries(['registered', 'hand', 'offered', 'selected', 'entered'].map(k => [k, under(k, 1)])),
    underTen: Object.fromEntries(['offered', 'selected', 'entered'].map(k => [k, under(k, 10)])),
    underTenSelectionsByMinimumOffers: Object.fromEntries([10, 30, 100].map(n => [n, under('selected', 10, n)])),
    byType: Object.fromEntries([...types].map(type => [type, { total: under('registered', all.games + 1, 0, type),
      selectedUnderTen: under('selected', 10, 0, type), enteredUnderTen: under('entered', 10, 0, type) }])) }]
}))
assert.equal(digest([...addresses].sort()), field, 'Development registrations changed')
console.log(JSON.stringify({ field, ...counts }))
