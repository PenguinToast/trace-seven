/** Audit the first --rounds varied schedules, before any games. Teaching
 * lists count in rotation only. With --details, slots and copies count
 * repeated registrations, while partners count distinct co-listed cards
 * (excluding identities) and opponents count distinct opposing lists.
 * A package is the set of agenda or icebreaker titles, as in the field tests. */
import { parseArgs } from 'node:util'
import { cards, fixedList, type Deck } from '../../catalog.ts'
import { library } from '../../lists.ts'
import { matchups, variedPasses } from './decks.ts'

// Same equality as decks.ts, independent of deck name and print order.
const key = (d: Deck) => JSON.stringify([d.identity, Object.entries(d.cards).sort()])
const size = (d: Deck) => Object.values(d.cards).reduce((a, b) => a + b, 0)
const core = (d: Deck) => Object.keys(d.cards).filter(id => d.side === 'corp'
  ? cards[id].type === 'agenda' : cards[id].subtypes.includes('icebreaker')).sort().join('/')

/** Ignore identity for copy distance. Retain all tied templates instead of
 * inferring a generator parent from library order. Compare also the overlap
 * measure used by neuralDecks.test.ts, which ignores extras in a larger list. */
export function nearest(deck: Deck, presets: Deck[]) {
  const entries = Object.entries(deck.cards), n = size(deck)
  let overlap = 0, edits = Infinity
  let closest: number[] = []
  for (const [i, p] of presets.entries()) {
    const m = size(p)
    let shared = 0
    for (const [id, count] of entries) shared += Math.min(count, p.cards[id] ?? 0)
    overlap = Math.max(overlap, shared / Math.min(n, m))
    const changes = Math.max(n, m) - shared
    if (changes < edits) {
      edits = changes
      closest = []
    }
    if (changes === edits) closest.push(i)
  }
  if (!closest.length) throw Error('Missing training presets')
  const sameIdentity = closest.map(i => presets[i]).filter(p => p.identity === deck.identity)
  const playset = sameIdentity.some(p => size(p) === n &&
    entries.every(([id, count]) => !p.cards[id] || p.cards[id] === count) &&
    entries.filter(([id]) => !p.cards[id]).length === 1 &&
    Object.keys(p.cards).filter(id => !deck.cards[id]).length === 1)
  const change = !edits ? (sameIdentity.length ? 'preset' : 'identityOnly') : playset ? 'onePlayset' : 'other'
  return { closest, edits, overlap, change } as const
}

type Registration = { deck: Deck; slots: number; opponents: Set<string> }

function seat(side: Deck['side'], schedules: [Deck, Deck][][]) {
  const lists = new Map<string, Registration>()
  const rotation = schedules.map((pairs, round) => {
    const before = lists.size
    const own = new Set<string>()
    let newPairs = 0
    for (const pair of pairs) {
      const [d, other] = side === 'corp' ? pair : [pair[1], pair[0]]
      const id = key(d), opponent = key(other)
      own.add(id)
      const r = lists.get(id) ?? { deck: d, slots: 0, opponents: new Set<string>() }
      if (!r.opponents.has(opponent)) newPairs++
      r.opponents.add(opponent)
      r.slots++
      lists.set(id, r)
    }
    return { round, slots: pairs.length, distinct: own.size, newLists: lists.size - before, newPairs }
  })
  // Intersect with the actual generated registrations. This automatically
  // follows decks.ts exclusions and format conversion without opening a panel.
  const presets = [...new Map(Object.values(library)
    .filter(d => d.side === side && !fixedList(d.format) && lists.has(key(d)))
    .map(d => [key(d), d])).values()]
  const constructed = [...lists.values()].filter(r => !fixedList(r.deck.format)).map(r =>
    ({ ...r, ...nearest(r.deck, presets), package: core(r.deck) }))
  const changes = { preset: 0, identityOnly: 0, onePlayset: 0, other: 0 }
  const byCard = new Map<string, typeof constructed>()
  for (const r of constructed) {
    changes[r.change]++
    for (const id of [r.deck.identity, ...Object.keys(r.deck.cards)]) {
      if (!byCard.has(id)) byCard.set(id, [])
      byCard.get(id)!.push(r)
    }
  }
  const details = [...byCard.keys()].sort().map(id => {
    const rows = byCard.get(id)!
    const partners = new Map<string, number>()
    for (const { deck } of rows) for (const p of Object.keys(deck.cards)) {
      if (p !== id) partners.set(p, (partners.get(p) ?? 0) + 1)
    }
    // Each list belongs to one nearest template. Ambiguous matches bound
    // the number of distinct families, never counting a tied list twice.
    const certain = new Set(rows.filter(r => r.closest.length === 1).map(r => r.closest[0]))
    const ambiguous = rows.filter(r => r.closest.length > 1).length
    const possible = new Set(rows.flatMap(r => r.closest))
    return {
      id, identity: cards[id].type === 'identity', lists: rows.length,
      slots: rows.reduce((n, r) => n + r.slots, 0),
      copies: rows.reduce((n, r) => n + r.slots * (r.deck.cards[id] ?? 1), 0),
      identities: new Set(rows.map(r => r.deck.identity)).size,
      packages: new Set(rows.map(r => r.package)).size,
      templateLowerBound: Math.max(1, certain.size),
      templateUpperBound: Math.min(possible.size, certain.size + ambiguous),
      ambiguous, partners: partners.size, alwaysTogether: [...partners.values()].filter(n => n === rows.length).length,
      partnersInAtMost3Lists: [...partners.keys()].filter(p => byCard.get(p)!.length <= 3).length,
      opponents: new Set(rows.flatMap(r => [...r.opponents])).size,
    }
  })
  function summarize(rows: typeof details) {
    const count = (test: (r: typeof details[number]) => boolean) => rows.filter(test).length
    return {
      designs: rows.length, atMost3Lists: count(r => r.lists <= 3), atLeast10Lists: count(r => r.lists >= 10),
      atMost3Templates: count(r => r.templateUpperBound <= 3),
      possiblyAtMost3Templates: count(r => r.templateLowerBound <= 3),
      atMost3Packages: count(r => r.packages <= 3),
      manyListsFewTemplates: count(r => r.lists >= 10 && r.templateUpperBound <= 3),
      manyListsFewPackages: count(r => r.lists >= 10 && r.packages <= 3),
      atMost3Opponents: count(r => r.opponents <= 3),
    }
  }
  const teaching = [...lists.values()].filter(r => fixedList(r.deck.format))
  const regular = details.filter(r => !r.identity)
  const rare = regular.filter(r => r.lists <= 3)
  // Count unordered co-occurrences only. Unobserved pairs may be illegal.
  return {
    rotation, teachingLists: teaching.length, teachingSlots: teaching.reduce((n, r) => n + r.slots, 0),
    constructedLists: constructed.length, changes, tiedClosest: constructed.filter(r => r.closest.length > 1).length,
    within3Copies: constructed.filter(r => r.edits <= 3).length,
    above75PctOverlap: constructed.filter(r => r.overlap > .75).length,
    packages: new Set(constructed.map(r => r.package)).size,
    cards: summarize(regular), identities: summarize(details.filter(r => r.identity)),
    coListedPairs: regular.reduce((n, r) => n + r.partners, 0) / 2,
    pairsBothInAtMost3Lists: rare.reduce((n, r) => n + r.partnersInAtMost3Lists, 0) / 2,
    rareCardsWithoutRarePartner: rare.filter(r => !r.partnersInAtMost3Lists).length,
    details,
  }
}

export function audit(rounds = variedPasses * 2) {
  if (!Number.isSafeInteger(rounds) || rounds < 1) throw Error('Expected a positive round count')
  const schedules = Array.from({ length: rounds }, (_, i) => matchups('varied', i))
  return { pool: 'varied', rounds, corp: seat('corp', schedules), runner: seat('runner', schedules) }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { rounds: { type: 'string' }, details: { type: 'boolean' } } })
  const report = audit(values.rounds === undefined ? undefined : Number(values.rounds))
  console.log(JSON.stringify(report, (key, value) => key === 'details' && !values.details ? undefined : value, 2))
}
