import { supported } from './registry.ts'
import { cards } from './catalog.ts'
import { readFileSync } from 'node:fs'
const sets = [
  'System Gateway',
  'Elevation',
  'Vantage Point',
  'Rebellion w/o R.',
  'Automata Initiative',
  'Parhelion',
  'Midnight Sun',
  'Uprising',
  'Downfall',
]
const keys = [
  'system_gateway',
  'elevation',
  'vantage_point',
  'rebellion_without_rehearsal',
  'the_automata_initiative',
  'parhelion',
  'midnight_sun',
  'uprising',
  'downfall',
]
const counts = keys.map((k, i) => {
  const a = Object.values(cards).filter((c) => c.set.startsWith(k))
  return [sets[i], a.filter((c) => supported.has(c.id)).length, a.length]
})
const input = readFileSync(process.argv[2], 'utf8')
const results = input
  .split('\n')
  .filter((x) => /^(easy|medium|hard) \|/.test(x))
  .map((x) => x.split(' | ').slice(2, 4).map(Number))
if (results.length !== 9) throw Error('Expected all nine difficulty pairings')
const pairCount = input.match(/^Deck pairs \| (\d+)$/m)?.[1]
console.log(
  JSON.stringify({ counts, results, note: pairCount ? `${pairCount} deck pairs` : 'Paired deals' }),
)
