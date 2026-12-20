/** Generate E712's registration table once on the trusted operator.
 * Deduplicate exact decks including title and key order for byte-identical expansion.
 * No states, evaluations, sampled plays or policy weights enter this table.
 */
import { createHash } from 'node:crypto'
import { afterRotation } from './after_rotation.ts'

const previous = afterRotation('a').rounds
if (createHash('sha256').update(JSON.stringify({ rounds: previous }) + '\n').digest('hex') !==
  '18c60b28c87624bda90257558a08075e633cea1f9962f2a92272bebf07f859a7')
  throw Error('Changed E699 prefix')
const { rounds, counts } = afterRotation('a', previous)
const ids = new Map<string, number>()
const registrations = rounds.map(work => work.pairs.map(pair => pair.map(deck => {
  const key = JSON.stringify(deck)
  if (!ids.has(key)) ids.set(key, ids.size)
  return ids.get(key)!
})))
console.error(JSON.stringify(counts))
process.stdout.write(JSON.stringify({
  decks: [...ids.keys()].map(text => JSON.parse(text)), registrations,
}) + '\n')
