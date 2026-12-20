/** E686. Continue E542 at round 240 with E626's second Standard rotation.
 * bun bench/neural/offline/continued_rotation.ts --arm a
 * Add --extend for E689's 72 rounds after the authenticated E686 stream.
 * Only the chance stream differs between a and b. No evaluation games.
 */
import { createHash } from 'node:crypto'
import { parseArgs } from 'node:util'
import { cards, deckStats, validate, type Deck } from '../../../catalog.ts'
import { fullSchedule } from '../../rust/policy_probe.ts'
import { matchups } from '../decks.ts'
import { familyLists } from '../families.ts'
import { standardRotation } from './standard_rotation.ts'

const spanRounds = 240, firstRounds = 24
const firstPins = {
  a: 'aae9ce980708c0fb418dc82925d65f4ce8f1dd5c398aee584185885ce4e83d55',
  b: 'ea50ac93f8712b2aa71abb5375ffc609098b647bb3018bac78e39e55adf8e10d',
}
const registrations = '533c571480d8d364e5c951900c397ed93a82ad1ee8e3e28e6c138fae88d1da09'
const key = (d: Deck) => JSON.stringify([d.identity, Object.entries(d.cards).sort()])
const family = (d: Deck) => Object.keys(d.cards).filter(id => d.side === 'corp'
  ? cards[id].type === 'agenda' : cards[id].subtypes.includes('icebreaker')).sort().join('/')

// Use the same exclusion checks as the offline playset exchange. Do not
// draw any evaluation deals or use opponents or outcomes to choose lists.
function exclusions() {
  const reserved = (['dev', 'confirm'] as const).flatMap(split =>
    [...familyLists(split, 'corp'), ...familyLists(split, 'runner')])
  const excluded = new Set([...matchups('swiss').flat(), ...reserved].map(key))
  const packages = new Set(reserved.map(family))
  const limits = reserved.map(d => ({ side: d.side, cards: d.cards, size: deckStats(d).size }))
  return (deck: Deck) => {
    if (validate(deck).length || excluded.has(key(deck)) || packages.has(family(deck)))
      throw Error('Illegal or reserved registration')
    const size = deckStats(deck).size
    for (const other of limits) if (deck.side === other.side) {
      let common = 0
      for (const [id, n] of Object.entries(deck.cards)) common += Math.min(n, other.cards[id] ?? 0)
      if (4 * common > 3 * Math.min(size, other.size)) throw Error('Reserved family overlap')
    }
  }
}

export function continuation(arm: 'a' | 'b', extend = false) {
  const ids = new Map<string, number>()
  const memo = new Map<Deck, number>()
  function list(deck: Deck) {
    const known = memo.get(deck)
    if (known !== undefined) return known
    const signature = key(deck)
    const id = ids.get(signature) ?? ids.size
    ids.set(signature, id)
    memo.set(deck, id)
    return id
  }
  const pairing = ([corp, runner]: [Deck, Deck]) => list(corp) + '/' + list(runner)
  const previous = new Set<string>()
  // Reproduce span_plan.REGISTRATIONS, including the original order of
  // registrations and cards. Python's json.dumps escapes non-ASCII names.
  const hash = createHash('sha256').update('[')
  for (let i = 0; i < spanRounds; i++) {
    const pairs = [...matchups('standard', i), ...matchups('varied', i)]
    if (i) hash.update(',')
    hash.update(JSON.stringify(pairs).replace(/[\u007f-\uffff]/g,
      c => '\\u' + c.charCodeAt(0).toString(16).padStart(4, '0')))
    for (const pair of pairs) previous.add(pairing(pair))
  }
  if (hash.update(']').digest('hex') !== registrations) throw Error('Changed E542 registration schedule')
  const rotation = standardRotation()
  const check = exclusions()
  const checked = new Set<Deck>()
  function generate(study: 686 | 689, round: number) {
    const work = fullSchedule('fresh-' + study + '-' + arm, 1, 0, round)
    // E542 used the original lists throughout. Keep advancing the actual
    // schedule while wrapping only E626's alternate Standard list lookup.
    // E686 uses offsets 107–130 and E689 uses 131–132, then 0–69.
    const replacements = rotation.pairs(rotation.cycle + round % rotation.cycle)
    if (work.games !== 432 || replacements.length !== 161) throw Error('Changed registration counts')
    const coverage = new Set<string>()
    for (const [j, old] of work.pairs.entries()) {
      const pair = replacements[j] ?? old
      for (const [side, deck] of pair.entries()) {
        const original = old[side]
        if (deck.side !== (side ? 'runner' : 'corp') || deck.format !== original.format ||
            deck.identity !== original.identity || Object.keys(deck.cards).length !== Object.keys(original.cards).length ||
            Object.keys(original.cards).some(id => !deck.cards[id])) throw Error('Changed card exposure')
        if (!checked.has(deck)) {
          check(deck)
          checked.add(deck)
        }
        coverage.add(deck.identity)
        for (const id of Object.keys(deck.cards)) coverage.add(id)
      }
      work.pairs[j] = pair
    }
    if (Object.keys(cards).some(id => !coverage.has(id))) throw Error('Incomplete catalogue exposure')
    return work
  }
  const first = Array.from({ length: firstRounds }, (_, i) => generate(686, spanRounds + i))
  const fingerprint = createHash('sha256').update(JSON.stringify({ rounds: first }) + '\n').digest('hex')
  if (fingerprint !== firstPins[arm]) throw Error('Changed E686 registration or chance stream')
  const recent = new Set<string>()
  if (extend) for (const row of first) for (const pair of row.pairs) recent.add(pairing(pair))
  const prior = new Set([...previous, ...recent])
  const pastLists = ids.size
  const start = extend ? spanRounds + firstRounds : spanRounds
  const rounds = extend ? Array.from({ length: 72 }, (_, i) => generate(689, start + i)) : first
  const count = rounds.length
  const seen = new Set<string>()
  const stats = () => ({ games: 0, inE542: 0, repeated: 0, newPairs: 0,
    ...(extend ? { inE686: 0, inPrior: 0 } : {}) })
  const standard = stats(), open = stats(), lessons = stats()
  for (const row of rounds) for (const [j, pair] of row.pairs.entries()) {
    const k = pairing(pair)
    const pool = j < 161 ? standard : j < 430 ? open : lessons
    pool.games++
    if (previous.has(k)) pool.inE542++
    if (pool.inE686 !== undefined && recent.has(k)) pool.inE686++
    if (pool.inPrior !== undefined && prior.has(k)) pool.inPrior++
    if (seen.has(k)) pool.repeated++
    else if (!prior.has(k)) pool.newPairs++
    seen.add(k)
  }
  return { rounds, counts: { arm, start, count, standard, open, lessons, prints: Object.keys(cards).length,
    newLists: ids.size - pastLists, previousPairs: prior.size, distinct: seen.size } }
}

if (import.meta.main) {
  const { values: { arm, extend } } = parseArgs({ options: { arm: { type: 'string' }, extend: { type: 'boolean' } } })
  if (arm !== 'a' && arm !== 'b') throw Error('Use --arm a or --arm b')
  const { rounds, counts } = continuation(arm, extend)
  console.error(JSON.stringify(counts))
  process.stdout.write(JSON.stringify({ rounds }) + '\n')
}
