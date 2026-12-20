import { cards, copyLimit, factionLocked } from '../catalog.ts'
import { cardHints } from '../registry.ts'
import type { Face, View } from '../types.ts'
import { corpTraits } from './traits.ts'
import { deckPrint } from './remaining.ts'

export type Observations = Record<string, number>
// The registered card counts are a policy input, separate from the seat
// projection and rewindable observations. They contain no zone or order data.
export type OpponentList = Readonly<Record<string, number>>

// Unaccounted copies are split between the grip and stack. Sample
// without replacement, never consulting the identities of hidden cards.
export function gripChance(runner: View['runner'], copies: number) {
  let miss = 1
  for (let i = 1; i <= runner.hand.length; i++) miss *= Math.max(0, 1 - copies / (runner.deck + i))
  return 1 - miss
}

// A copy can move between piles, return to a hidden zone and acquire a new
// handle. Keep the largest simultaneous count for each print, never a sum
// over decisions. Accessing the same HQ card again proves nothing new.
export function scout(v: View, prior: Observations = {}, list?: OpponentList, held?: readonly string[]) {
  const side = v.side === 'corp' ? 'runner' : 'corp'
  const identity = cards[v[side].identity.id!]
  if (!identity || v.heist || v.mission) return
  const board: Observations = {}, visible: Observations = {}
  const counted = new Set<string>()
  function add(f: Face, hand = false) {
    if (f.id && cards[f.id]?.side === side && !counted.has(f.uid)) {
      counted.add(f.uid)
      const id = deckPrint(f.id)
      if (id) {
        visible[id] = (visible[id] ?? 0) + 1
        if (!hand) board[id] = (board[id] ?? 0) + 1
      }
    }
    for (const t of f.hosted ?? []) add(t)
  }
  for (const f of v.rig) add(f)
  for (const s of v.servers) {
    for (const f of s.ice) add(f)
    for (const f of s.root) add(f)
  }
  for (const p of [v.corp, v.runner]) {
    for (const f of p.discard) add(f)
    for (const f of p.scored) add(f)
    for (const f of p.other) add(f)
  }
  // Previously accessed HQ cards can be faceup during the same breach.
  for (const f of v[side].hand) if (f.id) add(f, true)
  if (v.phase === 'access' && v.focus?.id) add(v.focus, true)
  if (v.runSource && cards[v.runSource.id]?.side === side && cards[v.runSource.id]?.type === 'event')
    visible[v.runSource.id] ??= 1

  let seen = prior
  for (const id in visible) if (visible[id] > (prior[id] ?? 0)) {
    if (seen === prior) seen = { ...prior }
    seen[id] = visible[id]
  }
  // Keep shown cards distinct from registered cards, even on the opening
  // menu. Only observations are copied into the bot's persistent memory.
  const known = list ?? seen
  let spent = 0
  const imports = (id: string) => cards[id].faction !== identity.faction ? cards[id].influence ?? 0 : 0
  for (const id in known) spent += imports(id) * known[id]
  // The limit bounds the remaining influence from above. A missing limit
  // (including singleton identities) supplies no influence restriction.
  const remaining = identity.limit === null || spent > identity.limit ? Infinity : identity.limit - spent
  function possible(id: string) {
    const unavailable = board[id] ?? 0
    if (list) return Math.max(0, (list[id] ?? 0) - unavailable)
    if (deckPrint(id) !== id) return 0
    const card = cards[id]
    if (card.side !== side || factionLocked(identity, card)) return 0
    const extra = imports(id) ? Math.floor(remaining / imports(id)) : Infinity
    return Math.max(0, Math.min(copyLimit(identity, card), (seen[id] ?? 0) + extra) - unavailable)
  }
  // Legal room for a splash isn't evidence of one. Require a relevant
  // reveal or a faction prior before spending clicks to play around it.
  function threat(id: string, evidence = false) {
    if (list) return possible(id) > 0
    return (cards[id].faction === identity.faction || !!seen[id] || evidence) && possible(id) > 0
  }
  // Estimate the chance of holding an event from remaining copies and
  // public pile sizes. Closed lists fall back to the legal copy ceiling.
  // An event in the list never adds accesses to an actual breach.
  function expectedExtraAccesses(server: 'hq' | 'rd') {
    let extra = 0
    const hand = v.runner.hand.length, pile = hand + v.runner.deck
    if (!hand || side !== 'runner') return 0
    for (const id in known) {
      const access = cardHints[id]?.access
      if (access?.when !== 'source' || cards[id].type !== 'event' || typeof access.cards !== 'number') continue
      // Flexible runs such as Jailbreak can target either central. A
      // prior sighting alone gives no server preference in closed play.
      if (access.server ? access.server !== server : !list) continue
      if (access.requiresUntagged && v.runner.tags) continue
      if (hand <= (access.coreDamage ?? 0)) continue
      const layers = access.discountPerIce && v.servers.find(s => s.id === server)?.ice.length
      if ((cards[id].cost ?? 0) - (access.discountPerIce ?? 0) * (layers ?? 0) > v.runner.credits) continue
      const copies = Math.min(possible(id), pile)
      let miss = 1
      for (let i = 0; i < copies; i++) miss *= Math.max(0, 1 - hand / (pile - i))
      extra = Math.max(extra, access.cards * (held?.includes(id) ? 1 : 1 - miss))
    }
    return extra
  }
  // Conditional bonuses on generic economy are weak evidence alone.
  const tagPlan = side === 'corp' && Object.keys(known).some(id =>
    (id === 'oppo_research' || (corpTraits.tagPayoff.has(id) && !corpTraits.income.has(id))) &&
    (!list || possible(id) > 0))
  return { list, held, seen, spent, remaining, possible, threat, expectedExtraAccesses, tagPlan }
}

export type Opponent = ReturnType<typeof scout>
