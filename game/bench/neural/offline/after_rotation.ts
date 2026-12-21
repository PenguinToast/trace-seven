/** E699. Continue the E689 registration stream at absolute rounds 336–479.
 * bun bench/neural/offline/after_rotation.ts --arm a
 * Count exact lists and pairings irrespective of name, format label or key order.
 * No match is played. Both arms use the same lists and different chance streams.
 */
import { createHash } from 'node:crypto'
import { parseArgs } from 'node:util'
import { cards, deckStats, validate, type Deck } from '../../../catalog.ts'
import { fullSchedule } from '../../rust/policy_probe.ts'
import { matchups } from '../decks.ts'
import { familyLists } from '../families.ts'
import { continuation } from './continued_rotation.ts'
import { standardRotation } from './standard_rotation.ts'

type Pair = [Deck, Deck]
const start = 336, count = 144
const pins = {
  a: '3857853a2eeb6f6c95ed9672e5e5862ad3cfda54c374e88a46c39fd635747648',
  b: 'f8172796afa4de03a69fc6b49bc8667dbb4556a448c134d146d33a8d696c21ff',
}
const key = (d: Deck) => JSON.stringify([d.identity, Object.entries(d.cards).sort()])
const family = (d: Deck) => Object.keys(d.cards).filter(id => d.side === 'corp'
  ? cards[id].type === 'agenda' : cards[id].subtypes.includes('icebreaker')).sort().join('/')

export function eligibility() {
  const reserved = (['dev', 'confirm'] as const).flatMap(split =>
    [...familyLists(split, 'corp'), ...familyLists(split, 'runner')])
  const excluded = new Set([...matchups('swiss').flat(), ...reserved].map(key))
  const packages = new Set(reserved.map(family))
  const limits = reserved.map(d => ({ side: d.side, cards: d.cards, size: deckStats(d).size }))
  return (d: Deck) => {
    if (validate(d).length || excluded.has(key(d)) || packages.has(family(d))) return false
    const size = deckStats(d).size, entries = Object.entries(d.cards)
    for (const other of limits) if (other.side === d.side) {
      let common = 0
      for (const [id, n] of entries) common += Math.min(n, other.cards[id] ?? 0)
      if (4 * common > 3 * Math.min(size, other.size)) return false
    }
    return true
  }
}

// Follow E626's single-copy rule for a repeated pairing. E712 includes Open.
// Keep each title present and every deck in its scheduled position.
function copies(d: Deck, accept: (d: Deck) => boolean) {
  const result: Deck[] = []
  for (const [from, n] of Object.entries(d.cards)) if (n > 1) {
    for (const [into, m] of Object.entries(d.cards)) {
      const a = cards[from], b = cards[into]
      if (from === into || m >= b.copies || a.type !== b.type || a.faction !== b.faction ||
          a.points !== b.points || a.subtypes.includes('icebreaker') !== b.subtypes.includes('icebreaker')) continue
      const candidate = { ...d, cards: { ...d.cards, [from]: n - 1, [into]: m + 1 } }
      if (accept(candidate)) result.push(candidate)
    }
  }
  return result
}

export function afterRotation(arm: 'a' | 'b', prefix?: ReturnType<typeof fullSchedule>[]) {
  const ids = new Map<string, number>(), memo = new Map<Deck, number>()
  function list(d: Deck) {
    const known = memo.get(d)
    if (known !== undefined) return known
    const signature = key(d)
    const id = ids.get(signature) ?? ids.size
    ids.set(signature, id)
    memo.set(d, id)
    return id
  }
  const pairing = ([c, r]: Pair) => list(c) + '/' + list(r)
  const positions = new Set<string>()
  const e542 = new Set<string>(), e686 = new Set<string>(), e689 = new Set<string>()
  function record(pairs: Pair[], seen?: Set<string>) {
    const slots = pairs.map(pairing)
    const order = slots.join(',')
    if (positions.has(order)) throw Error('Repeated registration round')
    positions.add(order)
    if (seen) for (const id of slots) seen.add(id)
  }
  // continuation checks the E542 and E686 digests before returning.
  for (let i = 0; i < 240; i++) record([...matchups('standard', i), ...matchups('varied', i)], e542)
  const first = continuation(arm).rounds, extended = continuation(arm, true).rounds
  if (createHash('sha256').update(JSON.stringify({ rounds: extended }) + '\n').digest('hex') !== pins[arm])
    throw Error('Changed E689 schedule')
  for (const row of first) record(row.pairs, e686)
  for (const row of extended) record(row.pairs, e689)
  if (positions.size !== start || extended.at(-1)?.seed !== 'fresh-689-' + arm + '/' + (start - 1) + '/0')
    throw Error('Missing schedule prefix')
  const prior = new Set([...e542, ...e686, ...e689])
  if (prefix) {
    if (prefix.length !== count) throw Error('Expected the complete E699 registration prefix')
    for (const { pairs } of prefix) record(pairs, prior)
  }
  const priorLists = ids.size, firstRound = start + (prefix?.length ?? 0), length = prefix ? 240 : count
  const seen = new Set<string>(), legal = eligibility(), checked = new Set<Deck>()
  const rotation = standardRotation()
  const options = new Map<Deck, { cursor: number; variants: Deck[] }>()
  function replace(original: Pair, preferred: Pair, offset: number) {
    const id = pairing(preferred)
    if (!prior.has(id) && !seen.has(id)) return preferred
    for (const side of [offset % 2, 1 - offset % 2]) {
      const deck = original[side]
      if (!options.has(deck))
        options.set(deck, { cursor: 0, variants: copies(deck, d =>
          (prefix !== undefined || list(d) >= priorLists) && legal(d)) })
      // The Runner slot already depends on round + index. Cycle separately
      // within each list so one opponent cycle cannot lock a copy count.
      const choices = options.get(deck)!
      const { variants } = choices
      for (let i = 0; i < variants.length; i++) {
        const choice: Pair = [...original]
        choice[side] = variants[choices.cursor++ % variants.length]
        const candidate = pairing(choice)
        if (!seen.has(candidate) && (!prefix || !prior.has(candidate))) return choice
      }
    }
    return preferred
  }
  const stats = () => ({ games: 0, inE542: 0, inE686: 0, inE689: 0, inPrior: 0,
    newPairs: 0, repeated: 0, corp: new Set<number>(), runner: new Set<number>(), designs: new Set<string>() })
  const formats = { standard: stats(), open: stats(), starter: stats(), boosted: stats() }
  const registrations = createHash('sha256'), unchanged = new Set<string>()
  const rounds = Array.from({ length }, (_, i) => {
    const round = firstRound + i
    const work = fullSchedule((prefix ? 'fresh-712-' : 'fresh-699-') + arm, 1, 0, round)
    const standard = rotation.pairs(rotation.cycle + round % rotation.cycle)
    if (work.games !== 432 || standard.length !== 161) throw Error('Changed format mix')
    const designs = new Set<string>()
    for (const [j, stock] of work.pairs.entries()) {
      const format = j < 161 ? 'standard' : j < 430 ? 'open' : j === 430 ? 'starter' : 'boosted'
      const pool = formats[format]
      // The longer run exhausts single-copy variants unique to one schedule.
      // Pair a legal variant with an unseen opponent, including repeated Open slots.
      const pair = j < 161 || (prefix && j < 430)
        ? replace(stock, standard[j] ?? stock, round + Math.floor(j / 2)) : stock
      const baseline = pairing(standard[j] ?? stock)
      if (!prior.has(baseline)) unchanged.add(baseline)
      for (const [side, d] of pair.entries()) {
        const old = stock[side]
        if (d.side !== (side ? 'runner' : 'corp') || d.format !== format || d.identity !== old.identity ||
            Object.keys(d.cards).length !== Object.keys(old.cards).length ||
            Object.keys(old.cards).some(id => !d.cards[id])) throw Error('Changed title, identity or format')
        if (!checked.has(d)) {
          if (!legal(d)) throw Error('Illegal or reserved deck')
          checked.add(d)
        }
        pool[d.side].add(list(d))
        for (const id of [d.identity, ...Object.keys(d.cards)]) {
          designs.add(id)
          pool.designs.add(id)
        }
      }
      work.pairs[j] = pair
      const id = pairing(pair)
      pool.games++
      if (e542.has(id)) pool.inE542++
      if (e686.has(id)) pool.inE686++
      if (e689.has(id)) pool.inE689++
      if (prior.has(id)) pool.inPrior++
      if (seen.has(id)) pool.repeated++
      else if (!prior.has(id)) pool.newPairs++
      seen.add(id)
    }
    if (designs.size !== 613 || Object.keys(cards).some(id => !designs.has(id)))
      throw Error('Incomplete full-pool schedule')
    record(work.pairs)
    registrations.update(JSON.stringify(work.pairs))
    return work
  })
  const lists = (group: Set<number>) => ({ distinct: group.size, newLists: [...group].filter(k => k >= priorLists).length })
  const all = new Set(Object.values(formats).flatMap(s => [...s.corp, ...s.runner]))
  const byFormat = Object.fromEntries(Object.entries(formats).map(([k, { corp, runner, designs, ...data }]) =>
    [k, { ...data, prints: designs.size, corp: lists(corp), runner: lists(runner) }]))
  const counts = { arm, start: firstRound, count: length, prints: Object.keys(cards).length, previousLists: priorLists,
    previousPairs: prior.size, lists: lists(all), distinct: seen.size, newPairs: [...seen].filter(k => !prior.has(k)).length,
    newPairsWithoutChanges: unchanged.size, byFormat,
    registrations: registrations.digest('hex') }
  return { rounds, counts }
}

if (import.meta.main) {
  const { values: { arm } } = parseArgs({ options: { arm: { type: 'string' } } })
  if (arm !== 'a' && arm !== 'b') throw Error('Use --arm a or --arm b')
  const { rounds, counts } = afterRotation(arm)
  console.error(JSON.stringify(counts))
  process.stdout.write(JSON.stringify({ rounds }) + '\n')
}
