import { cards } from '../catalog.ts'
import type { CardHints } from '../engine/api.ts'
import { cardHints } from '../registry.ts'
import type { Action, Face } from '../types.ts'
import type { Context } from './context.ts'
import { remainingDeck } from './remaining.ts'
import { quote } from './resources.ts'
import { basicCards } from './runner/draw.ts'
import { plan, type Pick } from './shared.ts'

export type Continuation = { value: number; path: string[] }
type Tutor = NonNullable<CardHints['searchToHand']>
type Draw = { action: Action; count: number; clicks: number; credits: number; tutor?: Tutor }
const fetch = 'Search for a useful card.'

function matches(id: string, filter: Tutor) {
  const card = cards[id]
  return card && (!filter.type || card.type === filter.type) &&
    (!filter.subtype || card.subtypes.includes(filter.subtype))
}

// Use the desired print only for this physical card's immediate search.
// If the target disappeared, let the ordinary picker rank today's menu.
export function tutorAnswer(x: Context): Pick | undefined {
  const { v, m } = x, intent = m.tutor
  if (!intent || !x.hard || !x.skirmish || v.phase !== 'choice' || v.focus?.uid !== intent.source) return
  const tutor = cardHints[v.focus.id!]?.searchToHand
  if (!tutor || !matches(intent.target, tutor)) return
  const action = v.actions.find(a => a.kind === 'select' && a.pickByTitle && a.id === intent.target)
  if (action) return { ...plan(20, fetch), action }
}

// A provider changes both the chance of a hit and which lines remain
// affordable. Keep the basic draw as well as larger, paid draws.
function offers(x: Context) {
  const { v } = x, p = v[v.side]
  const choices: Draw[] = [], tutors: Draw[] = []
  const seen = new Set<string>()
  for (const action of v.actions) {
    if (action.secondary || action.earlyAnswer) continue
    const h = cardHints[action.id ?? '']
    const basic = action.kind === 'draw'
    const ability = action.kind === 'ability'
    const event = action.kind === 'play' && p.hand.some(f => f.uid === action.card)
    const tutor = h?.searchToHand
    if (tutor && (tutor.ability ? ability : event)) {
      const clicks = action.clickCost ?? tutor.ability?.clicks ?? 1
      const fee = action.creditCost ?? tutor.ability?.credits ?? cards[action.id!].cost ?? 0
      const key = [action.id, clicks, fee].join('/')
      if (clicks > p.clicks || fee > p.credits || seen.has(key)) continue
      seen.add(key)
      tutors.push({ action, count: 1, clicks, credits: -fee, tutor })
      continue
    }
    const gain = event ? h?.refill : ability ? h?.economyAction : undefined
    const cost = action.clickCost ?? 1
    const clicks = cost + Number(event && !!h?.refill?.loseClick)
    const n = basic ? v.side === 'runner' ? basicCards(x, 1) : 1 :
      ability ? h?.clickDraw ?? gain?.draw : event && h?.drawRemainingClicks ? p.clicks - cost : gain?.draw
    if (!n || clicks > p.clicks || h?.optionalRun || cards[action.id!]?.subtypes.includes('terminal') ||
        v.side === 'corp' && n >= p.deck) continue
    const count = Math.min(n, p.deck), credits = (gain?.credits ?? 0) - (action.creditCost ?? 0)
    const key = [action.id, count, clicks, credits].join('/')
    if (seen.has(key)) continue
    seen.add(key)
    choices.push({ action, count, clicks, credits })
  }
  return tutors.slice(0, 2).concat(choices.sort((a, b) => b.count - a.count).slice(0, 3))
}

function drawnContext(x: Context, offer: Draw, draw: Face): Context {
  const { v } = x, { side } = v, p = v[side]
  const a = offer.action, id = draw.id!, card = cards[id], hint = cardHints[id]
  const hand = p.hand.filter(f => a.kind !== 'play' || a.card !== f.uid)
  hand.push(draw)
  for (let i = 1; i < offer.count; i++) hand.push({ uid: '?draw/' + i })
  const us = { ...p, hand, clicks: p.clicks - offer.clicks, credits: p.credits + offer.credits, deck: p.deck - offer.count }
  const actions = v.actions.filter(t => (!a.card || t.card !== a.card) && !cardHints[t.id!]?.firstAction)
  const op = card.type === 'operation' || card.type === 'event'
  const { cost, clicks } = op ? quote(x, draw) : { cost: card.cost ?? 0, clicks: 1 }
  const tagged = (hint?.tagDamage || hint?.giveTags?.requiresTag) &&
    (v.runner.tags ?? 0) >= (hint.tagDamage?.minimum ?? 1)
  // This synthetic offer exists only in the continuation. Never give it
  // to the engine. Unknown play requirements cannot authorize a first move.
  if (!hint?.firstAction && (!hint?.conditionalPlay || tagged) && (side === 'corp' || cost <= us.credits)) {
    actions.push({ kind: 'play', card: draw.uid, id, key: '?play', label: id, creditCost: cost, clickCost: clicks,
      ...(card.type === 'agenda' && { server: 'new' }) })
  }
  return { ...x, v: { ...v, [side]: us, actions },
    rd: side !== 'corp' ? x.rd : offer.tutor ? undefined : x.rd?.slice(offer.count),
    face: uid => uid === draw.uid ? draw : x.face(uid) }
}

// Without replacement, probability that all k unknown positions miss.
function miss(n: number, hits: number, k: number) {
  let p = 1
  for (let i = 0; i < k && p; i++) p *= Math.max(0, n - hits - i) / (n - i)
  return p
}

// One missing piece, including alternate cards with the same role.
// Price the BEST completion in a multi-card draw. Sorting by value
// makes each incremental probability disjoint, even when several outs
// can arrive together. Unexamined cards are conservatively misses.
export function dig(x: Context, best: Pick, candidate: (id: string) => boolean,
    continuation: (after: Context, draw: Face) => Continuation | undefined): Pick {
  const { v } = x, p = v[v.side]
  if (!p.deck || !p.clicks) return best
  const pool = remainingDeck(v)
  if (!pool) return best
  const top = v.side === 'corp' ? x.rd ?? [] : []
  const ids = Object.keys(pool).filter(id => pool[id] && candidate(id))
    .sort((a, b) => pool[b] - pool[a] || a.localeCompare(b))
  if (!ids.length) return best
  let unknown = p.deck
  for (const id of top) if (id) {
    if (!pool[id]) return best
    pool[id]--
    unknown--
  }
  let pick = best
  for (const offer of offers(x)) {
    const fixed = top.slice(0, offer.count).filter(Boolean)
    const draws = offer.count - fixed.length
    const { tutor, action } = offer
    const choices = tutor ? ids.filter(id => matches(id, tutor)) :
      [...new Set([...fixed.filter(id => ids.includes(id)), ...ids.filter(id => draws && pool[id])])]
    const hits: (Continuation & { id: string })[] = []
    for (const id of choices.slice(0, 8)) {
      const f = { uid: '?draw', id }
      const after = drawnContext(x, offer, f)
      const line = continuation(after, f)
      if (!line || tutor && line.path.includes('next turn')) continue
      // If a copy was already held, the line must use the extra one.
      const copies = after.v[v.side].hand.filter(t => t.id === id).length
      if (line.path.filter(s => s === id || s === 'install ' + id).length < copies) continue
      hits.push({ ...line, id })
    }
    if (!hits.length) continue
    hits.sort((a, b) => b.value - a.value)
    if (tutor) {
      // Prefer an equally certain draw that saves the search card or
      // counter. Never award a fetch for a speculative future turn.
      const hit = hits[0], score = hit.value - 1
      if (score > pick.score) pick = { ...plan(score, fetch), action, tutor: hit.id,
        sequence: [action.id!, 'fetch ' + hit.id, ...hit.path] }
      continue
    }
    const hand = p.hand.length + offer.count - Number(offer.action.kind === 'play')
    // The miss still buys hand options. Penalize overflow, extra clicks
    // and money spent, especially when already holding a full hand.
    const fallback = Math.min(2, Math.max(0, p.handSize - p.hand.length)) -
      Math.max(0, hand - p.handSize) - (offer.clicks - 1) + Math.min(0, offer.credits)
    let remaining = 1, outs = 0, score = 0
    for (const hit of hits) {
      outs += pool[hit.id]
      const next = fixed.includes(hit.id) ? 0 : miss(unknown, outs, draws)
      score += (remaining - next) * hit.value
      remaining = next
      if (!remaining) break
    }
    score += remaining * fallback
    if (score <= pick.score) continue
    pick = { ...plan(score, 'Draw a card that can fix the hand this turn.'), action,
      sequence: [action.id ?? 'draw', 'if ' + hits[0].id, ...hits[0].path],
      dig: { draws: offer.count, probability: 1 - remaining, outs: hits.map(h => h.id) } }
  }
  return pick.action === best.action && !pick.tutor ? best : pick
}
