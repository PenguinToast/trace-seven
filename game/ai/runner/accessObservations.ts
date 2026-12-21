import { cards } from '../../catalog.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { remote } from '../shared.ts'
import { unknownAgendaPool } from './closing.ts'

type Prior = { id: string; p: number; blind: boolean }
type Copies = { id: string; n: number }
export type Observation = { probability: number; cards: Face[] }
type Outcomes = Generator<Observation | undefined>
const count = (rows: readonly Copies[]) => rows.reduce((n, t) => n + t.n, 0)
const revealed = (t: Face) => !t.id && t.seenId ? { ...t, id: t.seenId } : t
const roundoff = 1e-12

// A Corp-selected discard changes the two piles together. Do not
// put a known HQ print back into the population for a blind draw.
export function uncertainPile(x: Context, site: Server, width: number) {
  const lost = x.turnSetup?.displacedHQ
  return !!lost && (site.id === 'hq' || site.id === 'archives' ||
    site.id === 'rd' && lost.length > 0 && width > (x.rd?.slice(0, width).filter(Boolean).length ?? 0))
}

// Unlocated copies include the facedown ice and upgrades on the table.
// Those slots constrain what titles can also be in a pile.
function reservations(x: Context) {
  let ice = 0, upgrades = 0
  for (const site of x.v.servers) {
    ice += site.ice.filter(t => !t.id && !t.seenId).length
    const roots = site.root.filter(t => !t.id && !t.seenId).length
    const free = remote(site) && !site.root.some(t => {
      const id = t.id ?? t.seenId
      return id && cards[id]?.type !== 'upgrade'
    })
    upgrades += Math.max(0, roots - Number(free))
  }
  return { ice, upgrades }
}

function eligible(rows: readonly Copies[], reserve: ReturnType<typeof reservations>) {
  if (!reserve.ice && !reserve.upgrades) return () => 1
  let ice = 0, upgrades = 0
  for (const { id, n } of rows) {
    if (cards[id].type === 'ice') ice += n
    if (cards[id].type === 'upgrade') upgrades += n
  }
  if (ice < reserve.ice || upgrades < reserve.upgrades) return
  return (id: string) => cards[id].type === 'ice' ? (ice - reserve.ice) / ice :
    cards[id].type === 'upgrade' ? (upgrades - reserve.upgrades) / upgrades : 1
}

/** One route through the legal access order, with known roots first.
 * Each Archives row is a separate Corp reply. Elsewhere rows have
 * probabilities. Undefined invalidates the enumeration, even midstream. */
export function* accessObservations(
  x: Context, site: Server, width: number, priors: readonly Prior[],
  agendas: readonly Copies[], other: readonly Copies[], pileOnly = false,
): Outcomes {
  if (uncertainPile(x, site, width)) return yield undefined
  const root = pileOnly ? [] : site.root.map(revealed), hidden = root.filter(t => !t.id)
  if (hidden.length && (!remote(site) || hidden.length > 1 ||
      root.some(t => t.id && cards[t.id]?.type !== 'upgrade'))) return yield undefined
  const rows = site.id === 'archives' ? archives(x, root, agendas, other) :
    remote(site) ? room(root, priors, agendas, other) : central(x, site, root, width, priors, agendas, other)
  let remaining = 64
  for (const row of rows) {
    if (!row || remaining-- === 0) return yield undefined
    yield row
  }
}

function* room(root: Face[], priors: readonly Prior[], agendas: readonly Copies[], other: readonly Copies[]): Outcomes {
  const slot = root.find(t => !t.id)
  if (!slot) return yield { probability: 1, cards: root }
  yield* single(root.filter(t => t !== slot), slot, 1, priors, agendas, other)
}

// Width-one prize priors are unconditional. In HQ the known cards
// already have their own rows, so the blind mass can be less than one.
function* single(
  known: Face[], slot: Face, mass: number, priors: readonly Prior[],
  agendas: readonly Copies[], other: readonly Copies[], reserve = { ice: 0, upgrades: 0 },
): Outcomes {
  let hit = 0
  for (const { id, p, blind } of priors) {
    if (!blind || p === 0) continue
    if (!(p > 0) || !agendas.some(t => t.id === id && t.n > 0)) return yield undefined
    hit += p
    yield { probability: p, cards: [...known, { ...slot, id }] }
  }
  if (hit > mass + roundoff) return yield undefined
  if (hit >= mass) return
  const n = count(other) - reserve.ice - reserve.upgrades, free = eligible(other, reserve)
  if (!free || !n) return yield undefined
  for (const t of other) if (t.n > 0 && free(t.id))
    yield { probability: (mass - hit) * t.n * free(t.id) / n, cards: [...known, { ...slot, id: t.id }] }
}

// All discards flip together. Enumerate multisets rather than sampling
// or permuting interchangeable hidden slots. Public cards cost no depth.
function* archives(x: Context, root: Face[], agendas: readonly Copies[], other: readonly Copies[]): Outcomes {
  const pile = x.v.corp.discard.map(t => t.facedown ? { ...revealed(t), facedown: false } : revealed(t))
  const known = root.concat(pile.filter(t => t.id)), hidden = pile.filter(t => !t.id)
  if (!hidden.length) return yield { probability: 1, cards: known }
  if (hidden.length > 3 || hidden.length > count(agendas) + count(other)) return yield undefined
  const pool = agendas.concat(other).map(t => ({ ...t })), reserve = reservations(x)
  if (count(pool) - reserve.ice - reserve.upgrades < hidden.length) return yield undefined
  function* fill(i: number, from: number): Outcomes {
    if (i === hidden.length) return yield { probability: 1, cards: known.slice() }
    const free = eligible(pool, reserve)
    if (!free) return yield undefined
    for (let j = from; j < pool.length; j++) {
      const t = pool[j]
      if (t.n <= 0 || !free(t.id)) continue
      t.n--
      known.push({ ...hidden[i], id: t.id })
      yield* fill(i + 1, j)
      known.pop()
      t.n++
    }
  }
  yield* fill(0, 0)
}

// In the central model one concealed root may hold a prize. After
// seeing a hits and b misses, the conditional odds of a prize being
// there scale by the fraction of each class we have yet to see.
function nextHit(pool: ReturnType<typeof unknownAgendaPool>, a: number, b: number) {
  const { prizes, slots, placed } = pool, misses = slots - prizes
  if (placed === undefined) return (prizes - a) / (slots - a - b)
  const yes = prizes ? placed * (prizes - a) / prizes : 0
  const no = misses ? (1 - placed) * (misses - b) / misses : 0
  return (prizes - a - yes / (yes + no)) / (slots - a - b - 1)
}

function* central(
  x: Context, site: Server, root: Face[], width: number, priors: readonly Prior[],
  agendas: readonly Copies[], other: readonly Copies[], pileOnly = false,
): Outcomes {
  const hq = site.id === 'hq', { corp, runner } = x.v
  const size = hq ? corp.hand.length : corp.deck, draws = Math.min(width, size)
  const held = hq ? x.opponent?.held ?? [] : []
  const blind = hq ? size - held.length : draws - (x.rd?.slice(0, draws).filter(Boolean).length ?? 0)
  if (!Number.isInteger(draws) || draws < 0 || blind < 0 || (hq ? draws : blind) > 3 || draws > 64) return yield undefined
  const known = new Map<string, number>()
  for (const id of held) known.set(id, (known.get(id) ?? 0) + 1)
  const uid = site.id + '-access-' + runner.scored.length + '-' + corp.discard.length + '-'
  const path = root.slice()
  const prizes = agendas.map(t => ({ ...t })), misses = other.map(t => ({ ...t }))
  const reserve = reservations(x)
  if (blind && draws && count(prizes) + count(misses) - reserve.ice - reserve.upgrades <
      corp.deck + corp.hand.length - (x.opponent?.held?.length ?? 0) - (x.rd?.filter(Boolean).length ?? 0))
    return yield undefined
  // A known R&D top means the width-one priors describe no random
  // slot. Wider breaches need the actual conditional population.
  if (draws > 1 && blind && !x.opponent?.list) return yield undefined
  const pool = draws > 1 && blind ? unknownAgendaPool(x) : undefined
  if (pool && pool.prizes !== count(prizes)) return yield undefined
  function* draw(i: number, a: number, b: number, probability: number): Outcomes {
    if (i === draws) return yield { probability, cards: path.slice() }
    const slot = uid + i
    if (!hq && x.rd?.[i]) {
      path.push({ uid: slot, id: x.rd[i] })
      yield* draw(i + 1, a, b, probability)
      path.pop()
      return
    }
    // The Runner does not get to select a revealed HQ copy. Both
    // routes to a given title produce exactly the same public handle.
    for (const [id, n] of known) if (n) {
      known.set(id, n - 1)
      path.push({ uid: slot, id })
      yield* draw(i + 1, a, b, probability * n / (size - i))
      path.pop()
      known.set(id, n)
    }
    if (hq) probability *= (blind - a - b) / (size - i)
    if (!probability) return
    if (!pool) return yield* single(path, { uid: slot }, probability, priors, prizes, misses, reserve)
    const hit = nextHit(pool, a, b)
    if (!(hit >= 0 && hit <= 1 + roundoff)) return yield undefined
    for (const rows of [prizes, misses]) {
      const prize = rows === prizes, p = prize ? hit : 1 - hit
      if (p <= 0) continue
      const total = count(rows) - (prize ? 0 : reserve.ice + reserve.upgrades)
      const free = prize ? undefined : eligible(rows, reserve)
      if (total <= 0 || (!prize && !free)) return yield undefined
      for (const t of rows) if (t.n > 0) {
        const weight = t.n * (free ? free(t.id) : 1) / total
        if (!weight) continue
        path.push({ uid: slot, id: t.id })
        t.n--
        yield* draw(i + 1, a + Number(prize), b + Number(!prize), probability * p * weight)
        t.n++
        path.pop()
      }
    }
  }
  yield* draw(0, 0, 0, 1)
}
