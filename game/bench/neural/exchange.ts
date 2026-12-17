/** Offline intervention on one complete varied schedule. No deal or policy
 * randomness is consumed. Only the two training decks in a swap can change. */
import { createHash } from 'node:crypto'
import { cards, deckStats, factionLocked, fixedList, validate, type Deck } from '../../catalog.ts'
import { matchups, variedPasses } from './decks.ts'
import { familyLists } from './families.ts'

type Pair = [Deck, Deck]
const key = (d: Deck) => JSON.stringify([d.identity, Object.entries(d.cards).sort()])
const family = (d: Deck) => Object.keys(d.cards).filter(id => d.side === 'corp'
  ? cards[id].type === 'agenda' : cards[id].subtypes.includes('icebreaker')).sort().join('/')

// Freeze rarity before the intervention. Repeated slots and the next
// rotation against different opponents do not add distinct contexts.
function reference() {
  const passes = Array.from({ length: variedPasses }, (_, i) => matchups('varied', i))
  const seen = new Set<string>()
  const frequency = new Map<string, number>()
  for (const pass of passes) for (const pair of pass) for (const deck of pair) {
    const id = key(deck)
    if (fixedList(deck.format) || seen.has(id)) continue
    seen.add(id)
    for (const k of Object.keys(deck.cards)) frequency.set(k, (frequency.get(k) ?? 0) + 1)
  }
  // These registrations are used only for exclusions. Match the overlap
  // and package checks in tests/ai/neuralDecks.test.ts irrespective of identity.
  const reserved = (['dev', 'confirm'] as const).flatMap(split =>
    [...familyLists(split, 'corp'), ...familyLists(split, 'runner')])
  const packages = new Set(reserved.map(family))
  const limits = reserved.map(d => ({ side: d.side, counts: d.cards, size: deckStats(d).size }))
  function allowed(d: Deck) {
    if (packages.has(family(d)) || validate(d).length) return false
    const entries = Object.entries(d.cards), size = deckStats(d).size
    for (const other of limits) if (other.side === d.side) {
      let common = 0
      for (const [id, n] of entries) common += Math.min(n, other.counts[id] ?? 0)
      if (4 * common > 3 * Math.min(size, other.size)) return false
    }
    return true
  }
  return {
    passes: passes.map(pass => new Set(pass.flat().map(key))), length: passes[0].length,
    excluded: new Set([...seen, ...matchups('swiss').flat().map(key)]), allowed,
    rare: new Set([...frequency].filter(([, n]) => n <= 3).map(([id]) => id)),
  }
}
let baseline: ReturnType<typeof reference> | undefined

function random(seed: string) {
  let x = createHash('sha256').update('exchange/' + seed).digest().readUInt32LE() || 1
  return (n: number) => {
    x ^= x << 13
    x ^= x >>> 17
    x ^= x << 5
    return (x >>> 0) % n
  }
}

function group(id: string, n: number) {
  const c = cards[id]
  const role = c.subtypes.filter(t => ['icebreaker', 'ai', 'fracter', 'decoder', 'killer'].includes(t))
  return [n, c.type, c.points, ...role.sort()].join('/')
}

type Slot = { i: number; id: string; group: string; room: number }

function fits(d: Deck, out: Slot, into: string) {
  const identity = cards[d.identity]
  if (d.cards[into] || factionLocked(identity, cards[into])) return false
  const price = (id: string) => cards[id].faction === identity.faction ? 0 : (cards[id].influence ?? 0)
  return (price(into) - price(out.id)) * d.cards[out.id] <= out.room
}

function replace(d: Deck, out: string, into: string): Deck {
  return { ...d, cards: Object.fromEntries(Object.entries(d.cards).map(([id, n]) => [id === out ? into : id, n])) }
}

/** Keep identities, seats, formats and opponents in their original positions.
 * Each deck can exchange one playset to pair rare cards and one common
 * playset for context. Never exchange a partial playset or merge two copies. */
export function exchange(pairs: Pair[], seed: string): Pair[] {
  const ref = baseline ??= reference()
  const inputs = new Set(pairs.flat().map(key))
  if (!seed || pairs.length !== ref.length || !ref.passes.some(p => p.size === inputs.size &&
      [...inputs].every(k => p.has(k))) || pairs.some(([c, r]) => c.side !== 'corp' || r.side !== 'runner' ||
      c.format !== r.format || (!fixedList(c.format) && c.format !== 'open')))
    throw Error('Expected one full varied training pass and a seed')
  const result: Pair[] = pairs.map(([c, r]) => [c, r])
  const used = new Set(ref.excluded)
  for (const side of [0, 1] as const) {
    const draw = random(seed + '/' + side)
    for (const join of [true, false]) {
      const from: Slot[] = [], to = new Map<string, Slot[]>()
      result.forEach((pair, i) => {
        const d = pair[side]
        if (fixedList(d.format)) return
        const ids = Object.keys(d.cards).sort()
        if (join && !ids.some(id => ref.rare.has(id))) return
        const { limit, influence } = deckStats(d)
        for (const id of ids) {
          const s = { i, id, group: group(id, d.cards[id]), room: (limit ?? Infinity) - influence }
          if (ref.rare.has(id) === join) from.push(s)
          if (!ref.rare.has(id)) {
            if (!to.has(s.group)) to.set(s.group, [])
            to.get(s.group)!.push(s)
          }
        }
      })
      // Remove both slots from consideration until the next pass. Multiple
      // deals that started with the same cached deck remain independent.
      const done = new Set<number>()
      for (let n = from.length; n > 0; n--) {
        const i = draw(n), a = from[i]
        from[i] = from[n - 1]
        const candidates = to.get(a.group)
        if (done.has(a.i) || !candidates) continue
        const start = draw(candidates.length)
        for (let j = 0; j < candidates.length; j++) {
          const b = candidates[(start + j) % candidates.length]
          if (a.i === b.i || done.has(b.i)) continue
          // Never reintroduce an original design into another physical slot.
          if (pairs[a.i][side].cards[b.id] || pairs[b.i][side].cards[a.id]) continue
          const da = result[a.i][side], db = result[b.i][side]
          if (!fits(da, a, b.id) || !fits(db, b, a.id)) continue
          const left = replace(da, a.id, b.id), right = replace(db, b.id, a.id)
          const x = key(left), y = key(right)
          if (used.has(x) || used.has(y) || !ref.allowed(left) || !ref.allowed(right)) continue
          result[a.i][side] = left
          result[b.i][side] = right
          used.add(x)
          used.add(y)
          done.add(a.i)
          done.add(b.i)
          break
        }
      }
    }
  }
  return result
}
