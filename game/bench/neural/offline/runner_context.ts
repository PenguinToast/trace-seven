/** E1042. Change Runner title combinations at fixed exposure in an offline
 * training schedule. No games, model outputs or opponent scores are inputs.
 * bun bench/neural/offline/runner_context.ts --start 2152 --count 40 --check
 */
import { createHash } from 'node:crypto'
import { parseArgs } from 'node:util'
import { cards, fixedList, type Deck } from '../../../catalog.ts'
import { matchups } from '../decks.ts'
import { eligibility } from './after_rotation.ts'
import { diverseRotation } from './diverse_rotation.ts'

type Pair = [Deck, Deck]
type Position = { game: number; id: string }
export const titles = (d: Deck) => JSON.stringify([d.identity, Object.keys(d.cards).sort()])
const signature = (d: Deck) => JSON.stringify([d.identity, Object.entries(d.cards).sort()])
const hash = (v: unknown) => createHash('sha256').update(JSON.stringify(v)).digest('hex')

function random(round: number) {
  let x = createHash('sha256').update('runner-context/' + round).digest().readUInt32LE() || 1
  return (n: number) => {
    x ^= x << 13
    x ^= x >>> 17
    x ^= x << 5
    return (x >>> 0) % n
  }
}

function slot(deck: Deck, id: string) {
  const card = cards[id]
  // Keep the full breaker suite and its counts. Match printed cost, memory,
  // influence, faction and number of copies even for in-faction cards.
  if (card.subtypes.includes('icebreaker')) return
  return JSON.stringify([deck.format, cards[deck.identity].faction, deck.cards[id], card.type, card.faction,
    card.influence, card.cost, card.memory, card.unique])
}

function substitute(d: Deck, outgoing: string, incoming: string): Deck {
  // Keep each physical slot in the same position in the registration.
  return { ...d, cards: Object.fromEntries(Object.entries(d.cards).map(([id, n]) =>
    [id === outgoing ? incoming : id, n])) }
}

export function context(distinct = false, sameIdentity = false) {
  const allowed = eligibility()
  const stock = new Set<string>()
  for (let i = 0; i < 3; i++)
    for (const [, r] of [...matchups('standard', i), ...matchups('varied', i)]) stock.add(titles(r))
  const seen = new Set<string>(), played = new Set<string>()
  return (pairs: Pair[], round: number): Pair[] => {
    if (!Number.isSafeInteger(round) || round < 0 || pairs.length !== 432)
      throw Error('Expected one complete training round')
    // Permit the same combination on another round, never the same
    // physical matchup. Compare to the one-use alternative with --distinct.
    if (!distinct) seen.clear()
    const positions: Position[] = [], groups = new Map<string, Position[]>()
    const result = pairs.slice()
    const used = new Set<number>()
    for (const [game, [c, r]] of pairs.entries()) {
      if (r.side !== 'runner' || c.side !== 'corp' || r.format !== c.format ||
          (game < 430 ? r.format !== (game < 161 ? 'standard' : 'open') || !stock.has(titles(r))
            : !fixedList(r.format))) throw Error('Unexpected training registration')
      if (game >= 430) continue
      for (const id of Object.keys(r.cards)) {
        const key = slot(r, id)
        if (!key) continue
        const p = { game, id }, group = groups.get(key) ?? []
        group.push(p)
        groups.set(key, group)
        positions.push(p)
      }
    }
    const draw = random(round)
    for (let n = positions.length; n > 0; n--) {
      const index = draw(n), a = positions[index]
      positions[index] = positions[n - 1]
      if (used.has(a.game)) continue
      const left = pairs[a.game][1]
      const candidates = groups.get(slot(left, a.id)!)!
      const offset = draw(candidates.length)
      for (let j = 0; j < candidates.length; j++) {
        const b = candidates[(j + offset) % candidates.length]
        if (b.game === a.game || used.has(b.game) || left.cards[b.id]) continue
        const right = pairs[b.game][1]
        // E1091 also holds exposure fixed within each Runner identity.
        if (right.cards[a.id] || (sameIdentity && left.identity !== right.identity)) continue
        const l = substitute(left, a.id, b.id), r = substitute(right, b.id, a.id)
        const x = titles(l), y = titles(r)
        if (x === y || stock.has(x) || stock.has(y) || seen.has(x) || seen.has(y)) continue
        const u = signature(pairs[a.game][0]) + '/' + signature(l)
        const z = signature(pairs[b.game][0]) + '/' + signature(r)
        if (u === z || played.has(u) || played.has(z) || !allowed(l) || !allowed(r)) continue
        played.add(u)
        played.add(z)
        seen.add(x)
        seen.add(y)
        used.add(a.game)
        used.add(b.game)
        result[a.game] = [pairs[a.game][0], l]
        result[b.game] = [pairs[b.game][0], r]
        break
      }
    }
    return result
  }
}

export function rotation(start: number, count: number, distinct = false, sameIdentity = false) {
  const base = diverseRotation(start, count), change = context(distinct, sameIdentity)
  const decks: Deck[] = [], lookup = new Map<string, number>(), physical = new Set<string>()
  function register(d: Deck) {
    const key = JSON.stringify(d)
    if (!lookup.has(key)) lookup.set(key, decks.push(d) - 1)
    return lookup.get(key)!
  }
  const changed = { standard: 0, open: 0 }, novel = new Map<string, number>()
  const registrations = base.registrations.map((row, j) => {
    const pairs: Pair[] = row.map(([a, b]) => [base.decks[a], base.decks[b]])
    return change(pairs, start + j).map(([c, r], i) => {
      if (i < 430) {
        const key = signature(c) + '/' + signature(r)
        if (physical.has(key)) throw Error('Repeated ordinary matchup')
        physical.add(key)
        if (r !== pairs[i][1]) {
          changed[i < 161 ? 'standard' : 'open']++
          const key = titles(r)
          novel.set(key, (novel.get(key) ?? 0) + 1)
        }
      }
      return [register(c), register(r)]
    })
  })
  return { decks, registrations, report: { start, count, distinct, changed, lists: decks.length,
    novel: novel.size, most: Math.max(0, ...novel.values()),
    physical: physical.size, original: hash({ decks: base.decks, registrations: base.registrations }),
    revised: hash({ decks, registrations }) } }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    start: { type: 'string' }, count: { type: 'string' }, check: { type: 'boolean' }, distinct: { type: 'boolean' },
    'same-identity': { type: 'boolean' },
  } })
  const { report, decks, registrations } = rotation(Number(values.start), Number(values.count), values.distinct,
    values['same-identity'])
  console.error(JSON.stringify(report))
  if (!values.check) process.stdout.write(JSON.stringify({ decks, registrations }) + '\n')
}
