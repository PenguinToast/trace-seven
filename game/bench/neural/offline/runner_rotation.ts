/** E726. Continue the full-pool schedule with new opponents for E712's legal lists.
 * bun bench/neural/offline/runner_rotation.ts --arm a [--scatter]
 * --scatter continues with E769 after reserving the complete E726 schedule.
 * --offsets reserves both schedules before generating E825.
 * --frontier reserves all three before emitting E849's indexed deck table.
 * --circuit reserves E849 too, then emits rounds 832 through 1071 for E851.
 * --relay N emits the Nth subsequent 240 rounds, starting with N=1 at round 1072.
 * The paired forks share the same manifest. Only the shuffle seeds differ between a and b.
 */
import { createHash } from 'node:crypto'
import { parseArgs } from 'node:util'
import { cards, validate, type Deck } from '../../../catalog.ts'
import { fullSchedule } from '../../rust/policy_probe.ts'
import { matchups } from '../decks.ts'
import { afterRotation } from './after_rotation.ts'
import { continuation } from './continued_rotation.ts'

type Pair = [Deck, Deck]
const first = 720, count = 24
const stock = (round: number) => [...matchups('standard', round), ...matchups('varied', round)]

export function runnerRotation(arm: 'a' | 'b', scatter = false, offsets = false, frontier = false, circuit = false, relay = 0) {
  if (!Number.isSafeInteger(relay) || relay < 0 || (relay && !circuit)) throw Error('Reserve E851 before continuing')
  if (circuit && !frontier) throw Error('Reserve E849 for E851')
  if (frontier && !offsets) throw Error('Reserve E825 for E849')
  if (offsets && !scatter) throw Error('Reserve E769 for E825')
  // Ignore deck names, formats and key order when comparing physical lists.
  const ids = new Map<string, number>(), memo = new Map<Deck, number>()
  function list(d: Deck) {
    const known = memo.get(d)
    if (known !== undefined) return known
    const key = JSON.stringify([d.identity, Object.entries(d.cards).sort()])
    const id = ids.get(key) ?? ids.size
    ids.set(key, id)
    memo.set(d, id)
    return id
  }
  const pairing = ([c, r]: Pair) => list(c) + '/' + list(r)
  const earlier = { E542: new Set<string>(), E686: new Set<string>(), E689: new Set<string>(),
    E699: new Set<string>(), E712: new Set<string>() }
  function record(pairs: Pair[], seen: Set<string>) {
    for (const pair of pairs) seen.add(pairing(pair))
  }
  for (let i = 0; i < 240; i++) record(stock(i), earlier.E542)
  for (const { pairs } of continuation('a').rounds) record(pairs, earlier.E686)
  for (const { pairs } of continuation('a', true).rounds) record(pairs, earlier.E689)
  // afterRotation checks E542, E686 and E689 internally. Both registration
  // digests cover the expanded pairs in order, independent of learner seeds.
  const previous = afterRotation('a')
  const range = afterRotation('a', previous.rounds)
  if (previous.counts.registrations !== '8a983c39d17a3761074330b03141c5873a968fddb1d8cd3f42ad1a787b4c01c5' ||
      range.counts.registrations !== '4578096ca7a5c1187ebf29dfaf09a3dd25148e5262cc19cb5e110319739cd615')
    throw Error('Changed E699 or E712 registrations')
  for (const { pairs } of previous.rounds) record(pairs, earlier.E699)
  // Match each variant to the stock registration it replaced in E712.
  // Each candidate keeps the original titles, identity and format.
  const variants = new Map<Deck, Deck[]>()
  for (const [i, { pairs }] of range.rounds.entries()) {
    record(pairs, earlier.E712)
    const source = stock(range.counts.start + i)
    for (const [j, pair] of pairs.entries()) for (const [side, d] of pair.entries()) {
      const base = source[j][side]
      if (list(d) === list(base)) continue
      const options = variants.get(base) ?? []
      if (!options.includes(d)) options.push(d)
      variants.set(base, options)
    }
  }
  const prior = new Set(Object.values(earlier).flatMap(group => [...group]))
  const seen = new Set<string>()
  function fresh(pair: Pair) {
    const k = pairing(pair)
    return !prior.has(k) && !seen.has(k)
  }
  function replace(pair: Pair, offset: number): Pair {
    if (fresh(pair)) return pair
    for (const side of [offset % 2, 1 - offset % 2]) {
      const choices = variants.get(pair[side]) ?? []
      for (let i = 0; i < choices.length; i++) {
        const candidate: Pair = [...pair]
        candidate[side] = choices[(i + offset) % choices.length]
        if (fresh(candidate)) return candidate
      }
    }
    return pair
  }
  // Some lists (notably singletons) have no copy-count alternatives.
  // Exchange opponents within this format and retry the same variants.
  // Preserve every identity and title in the original registration pool.
  function assign(pairs: Pair[], source: Pair[], round: number, start: number, end: number, reserved: Set<string>) {
    const pending: number[] = [], assigned = new Set<number>()
    const available = (p: Pair) => fresh(p) && !reserved.has(pairing(p))
    for (let i = start; i < end; i++) {
      if (!available(pairs[i])) pending.push(i)
      else {
        assigned.add(i)
        reserved.add(pairing(pairs[i]))
      }
    }
    for (const i of pending) {
      const [corp, runner] = source[i]
      let placed = false
      for (const j of assigned) {
        const [other, opponent] = source[j]
        const first = replace([corp, opponent], round + Math.floor(i / 2))
        if (!available(first)) continue
        const second = replace([other, runner], round + Math.floor(j / 2))
        if (!available(second) || pairing(first) === pairing(second)) continue
        reserved.delete(pairing(pairs[j]))
        assigned.delete(j)
        source[i] = [corp, opponent]
        source[j] = [other, runner]
        pairs[i] = first
        pairs[j] = second
        reserved.add(pairing(pairs[i]))
        reserved.add(pairing(pairs[j]))
        placed = true
        break
      }
      if (!placed) throw Error('No fresh opponent at ' + round + '/' + i + ' for ' + corp.name)
    }
  }
  function schedule(round: number, seed: string) {
    const work = fullSchedule(seed + arm, 1, 0, round)
    if (work.games !== 432) throw Error('Changed round size')
    const source = work.pairs.slice()
    for (let j = 0; j < 430; j++) work.pairs[j] = replace(source[j], round + Math.floor(j / 2))
    // A physical list can be registered in either format. Reserve the whole
    // round together while keeping each opponent exchange inside its format.
    const reserved = new Set<string>()
    assign(work.pairs, source, round, 0, 161, reserved)
    assign(work.pairs, source, round, 161, 430, reserved)
    return { work, source }
  }
  let start = scatter ? first + count : first
  if (scatter) {
    const runner = createHash('sha256')
    for (let round = first; round < start; round++) {
      const { work } = schedule(round, 'runner-e726-')
      runner.update(JSON.stringify(work.pairs))
      record(work.pairs, prior)
    }
    if (runner.digest('hex') !== '5536edb9372064e6115047960eb1731e646da8badbc0c9bf35b42693fddb8d89')
      throw Error('Changed E726 registrations')
  }
  function reserve(n: number, seed: string, expected?: string) {
    const reserved = createHash('sha256')
    for (let i = 0; i < n; i++) {
      const { work } = schedule(start + i, seed)
      reserved.update(JSON.stringify(work.pairs))
      record(work.pairs, seen)
    }
    const actual = reserved.digest('hex')
    if (expected !== undefined && actual !== expected) throw Error('Changed registrations for ' + seed)
    for (const pair of seen) prior.add(pair)
    seen.clear()
    start += n
  }
  if (offsets) reserve(count, 'scatter-e769-', '6d0b375c386b2a03284039cfff5c602f5ba06cb60b847a4e5a47bf70effea313')
  if (frontier) reserve(count, 'offsets-e825-', 'c3e863ef67a273c4a2b9d33c4ada97ce4fbdbdd022c5bd3a4d6ef1be4dc740b5')
  if (circuit) reserve(40, 'frontier-e849-', 'f8c3ade746c76592469f3895ca70c3d56c0e305baef071befe4ffc0d201e9b1a')
  const length = circuit ? 240 : frontier ? 40 : count
  const continuationSeed = (n: number) => n ? 'relay-' + n + '-' : 'circuit-e851-'
  // Pin published continuations by the ordered JSON pairs. Any later
  // rotation still replays all intermediate rounds to reserve opponents.
  const history = [
    '326a53405d5afbcce773e6120638e07ca4260e90ea58cc5d07b5cf4553c08cb2', // E851
    '9176f6ea1469666df4cfd46e339ddda4e81acaf393ffe8fde08335642eb073c8', // E859
    'c2291c7f718fde4e088b7430dd157f579db4f9120006d91c2e9e3f1fb3d47603', // E900
  ]
  for (let n = 0; n < relay; n++) reserve(length, continuationSeed(n), history[n])
  const seed = circuit ? continuationSeed(relay) : frontier ? 'frontier-e849-' : offsets ? 'offsets-e825-' : scatter ? 'scatter-e769-' : 'runner-e726-'
  const stats = () => ({ games: 0, inE542: 0, inE686: 0, inE689: 0, inE699: 0, inE712: 0,
    inPrior: 0, repeated: 0, newPairs: 0 })
  const byFormat = { standard: stats(), open: stats(), starter: stats(), boosted: stats() }
  const registrations = createHash('sha256'), checked = new Set<Deck>()
  const rounds = Array.from({ length }, (_, i) => {
    const { work, source } = schedule(start + i, seed)
    const designs = new Set<string>()
    for (const [j, pair] of work.pairs.entries()) {
      const format = j < 161 ? 'standard' : j < 430 ? 'open' : j === 430 ? 'starter' : 'boosted'
      const base = source[j]
      for (const [side, d] of pair.entries()) {
        if (d.format !== format || d.side !== (side ? 'runner' : 'corp') ||
            d.identity !== base[side].identity || Object.keys(d.cards).join() !== Object.keys(base[side].cards).join())
          throw Error('Changed registration slot')
        if (!checked.has(d)) {
          if (validate(d).length) throw Error('Illegal registration')
          checked.add(d)
        }
        designs.add(d.identity)
        for (const id of Object.keys(d.cards)) designs.add(id)
      }
      const k = pairing(pair), pool = byFormat[format]
      pool.games++
      if (earlier.E542.has(k)) pool.inE542++
      if (earlier.E686.has(k)) pool.inE686++
      if (earlier.E689.has(k)) pool.inE689++
      if (earlier.E699.has(k)) pool.inE699++
      if (earlier.E712.has(k)) pool.inE712++
      if (prior.has(k)) pool.inPrior++
      if (j < 430 && !fresh(pair)) throw Error('Repeated Standard or Open pairing')
      if (seen.has(k)) pool.repeated++
      else if (!prior.has(k)) pool.newPairs++
      seen.add(k)
    }
    if (designs.size !== 613 || Object.keys(cards).some(id => !designs.has(id)))
      throw Error('Incomplete design coverage')
    registrations.update(JSON.stringify(work.pairs))
    return work
  })
  function lists(pairs: Set<string>) {
    const unique = new Set<string>()
    for (const pair of pairs) for (const id of pair.split('/')) unique.add(id)
    return unique
  }
  function overlap() {
    const existing = lists(prior), used = lists(seen)
    return { lists: used.size, priorLists: existing.size, reusedLists: [...used].filter(id => existing.has(id)).length }
  }
  const counts = { arm, start, count: length, prints: Object.keys(cards).length, byFormat, ...(circuit && overlap()),
    previousPairs: prior.size, distinct: seen.size, newPairs: [...seen].filter(k => !prior.has(k)).length,
    registrations: registrations.digest('hex') }
  return { rounds, counts }
}

if (import.meta.main) {
  const { values: { arm, scatter, offsets, frontier, circuit: initial, relay } } = parseArgs({ options: {
    arm: { type: 'string' }, scatter: { type: 'boolean' }, offsets: { type: 'boolean' }, frontier: { type: 'boolean' },
    circuit: { type: 'boolean' }, relay: { type: 'string' },
  } })
  if (arm !== 'a' && arm !== 'b') throw Error('Use --arm a or --arm b')
  if (relay !== undefined && !/^[1-9]\d*$/.test(relay)) throw Error('Use --relay with a positive integer')
  if ([scatter, offsets, frontier, initial, relay].filter(Boolean).length > 1) throw Error('Choose one schedule')
  const circuit = initial || relay !== undefined
  const { rounds, counts } = runnerRotation(arm, scatter || offsets || frontier || circuit, offsets || frontier || circuit,
    frontier || circuit, circuit, Number(relay ?? 0))
  console.error(JSON.stringify(counts))
  if (frontier || circuit) {
    const ids = new Map<string, number>()
    const registrations = rounds.map(work => work.pairs.map(pair => pair.map(deck => {
      const key = JSON.stringify(deck)
      if (!ids.has(key)) ids.set(key, ids.size)
      return ids.get(key)!
    })))
    process.stdout.write(JSON.stringify({ decks: [...ids.keys()].map(text => JSON.parse(text)), registrations }) + '\n')
  } else process.stdout.write(JSON.stringify({ rounds }) + '\n')
}
