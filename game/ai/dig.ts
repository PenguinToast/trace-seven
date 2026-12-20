import { actionType } from './corp/mirrormorph.ts'
import { currentIntent } from './intent.ts'
import { projectedPayout } from './runner/payout.ts'
import { cards } from '../catalog.ts'
import type { CardHints } from '../engine/api.ts'
import { cardHints } from '../registry.ts'
import type { Action, Face } from '../types.ts'
import type { Context } from './context.ts'
import { remainingDeck } from './remaining.ts'
import { drawOdds } from './drawOdds.ts'
import { quote } from './resources.ts'
import { basicCards, basicIncome } from './runner/draw.ts'
import { installPrice } from './runner/programs.ts'
import { counters, plan, type Pick } from './shared.ts'

type Continuation = { value: number; path: string[]; sources: string[]; nextTurn?: boolean }
type Hit = Continuation & { needs: string[] }
type Tutor = NonNullable<CardHints['searchToHand']>
type Draw = {
  action: Action
  count: number
  clicks: number
  credits: number
  tutor?: Tutor
  second?: Action
  followDraw?: boolean
}
const fetch = 'Search for a useful card.'

export function matches(id: string, filter: Tutor) {
  const card = cards[id]
  return card && (!filter.type || card.type === filter.type) &&
    (!filter.subtype || card.subtypes.includes(filter.subtype))
}

// Use the desired print only for this physical card's immediate search.
// If the target disappeared, let the ordinary picker rank today's menu.
export function tutorAnswer(x: Context): Pick | undefined {
  const { v } = x, title = currentIntent(x)?.title
  if (!title || !x.hard || !x.skirmish || !v.focus) return
  const tutor = cardHints[v.focus.id!]?.searchToHand
  if (!tutor || !matches(title, tutor)) return
  const action = v.actions.find(a => a.kind === 'select' && a.pickByTitle && a.id === title)
  if (action) return { ...plan(20, fetch), action }
}

// A provider changes both the chance of a hit and which lines remain
// affordable. Keep the basic draw as well as larger, paid draws.
export function drawOffers(x: Context, limit: number) {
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
      const key = [action.card, clicks, fee].join('/')
      if (clicks > p.clicks || fee > p.credits || seen.has(key)) continue
      seen.add(key)
      tutors.push({ action, count: 1, clicks, credits: -fee, tutor })
      continue
    }
    const income = ability && h?.economyAction ? projectedPayout(x.face(action.card)) : undefined
    const gain = event ? h?.refill : income
    const cost = action.clickCost ?? income?.clicks ?? 1
    const clicks = cost + Number(event && !!h?.refill?.loseClick)
    const n = basic ? v.side === 'runner' ? basicCards(x, 1) : 1 :
      ability ? h?.clickDraw ?? gain?.draw : event && h?.drawRemainingClicks ? p.clicks - cost : gain?.draw
    if (!limit || !n || clicks > p.clicks || h?.optionalRun || cards[action.id!]?.subtypes.includes('terminal') ||
        v.side === 'corp' && n >= p.deck) continue
    const count = Math.min(n, p.deck, limit)
    const credits = (basic && v.side === 'runner' ? basicIncome(x) : gain?.credits ?? 0) - (action.creditCost ?? 0)
    const key = [action.id, count, clicks, credits].join('/')
    if (seen.has(key)) continue
    seen.add(key)
    choices.push({ action, count, clicks, credits })
  }
  const offers = tutors.slice(0, 2).concat(choices.sort((a, b) => b.count - a.count).slice(0, 3))
  // A second search needs another physical source or another charge
  // on a repeatable ability. Consider unordered offers, assigning the
  // requested titles to the filters separately.
  if (p.deck >= 2) for (const [i, first] of tutors.slice(0, 2).entries()) {
    for (const second of tutors.slice(i, 2)) {
      const counter = first.tutor?.ability?.counter
      if (first.action.card === second.action.card &&
          (!counter || counters(x.face(first.action.card), counter) < 2)) continue
      const clicks = first.clicks + second.clicks, credits = first.credits + second.credits
      if (clicks > p.clicks || -credits > p.credits || cardHints[second.action.id!]?.firstAction) continue
      offers.push({ ...first, second: second.action, clicks, credits, count: 2 })
    }
  }
  // Repeating a basic draw costs another click. Only the first gets
  // any first-draw bonus. Replan after it instead of queuing the second.
  const basic = choices.find(t => t.action.kind === 'draw')
  if (basic && basic.clicks === 1 && basic.credits >= 0 && p.clicks >= 3 &&
      basic.count < Math.min(limit, p.deck - Number(v.side === 'corp')) &&
      !choices.some(t => t.count > basic.count && t.clicks < 2 && t.credits >= 0))
    offers.push({ ...basic, count: basic.count + 1, clicks: 2, followDraw: true })
  return offers
}

export function drawnContext(x: Context, offer: Draw, drawn: Face[]): Context {
  const { v } = x, { side } = v, p = v[side], a = offer.action
  const spent = [a, offer.second].filter(t => t?.card).map(t => t!.card)
  const hand = p.hand.filter(f => !spent.includes(f.uid)).concat(drawn)
  for (let i = drawn.length; i < offer.count; i++) hand.push({ uid: '?fill/' + i })
  const us = { ...p, hand, clicks: p.clicks - offer.clicks, credits: p.credits + offer.credits, deck: p.deck - offer.count }
  const actions = v.actions.filter(t => !spent.includes(t.card) && !cardHints[t.id!]?.firstAction)
  for (const draw of drawn) {
    const id = draw.id!, card = cards[id], hint = cardHints[id]
    const op = card.type === 'operation' || card.type === 'event'
    const { cost, clicks } = op ? quote(x, draw) :
      { cost: side === 'runner' ? installPrice(v, id) : card.cost ?? 0, clicks: 1 }
    const tagged = (hint?.tagDamage || hint?.giveTags?.requiresTag) &&
      (v.runner.tags ?? 0) >= (hint.tagDamage?.minimum ?? 1)
    // Only this hypothetical hand sees these offers. They never become
    // root actions. Unknown requirements can't authorize a first play.
    if (hint?.firstAction || hint?.conditionalPlay && !tagged || side === 'runner' && cost > us.credits) continue
    const play = { kind: 'play', card: draw.uid, id, key: draw.uid, label: id, creditCost: cost, clickCost: clicks }
    if (card.type !== 'agenda') actions.push(play)
    else {
      actions.push({ ...play, server: 'new' })
      for (const site of v.servers)
        if (site.root.some(f => !f.suppressed && cardHints[f.id!]?.localScoreDiscount))
          actions.push({ ...play, server: site.id })
    }
  }
  let m = a.kind === 'draw' ? { ...x.m, collectedDraw: true } : x.m
  if (side === 'corp' && m.mirrorActions) {
    const types = [actionType(a), offer.second && actionType(offer.second), offer.followDraw && 'draw']
    const history = [...m.mirrorActions, ...types.filter((t): t is string => !!t)]
    m = { ...m, mirrorActions: history.slice(0, cardHints[p.identity.id!]?.distinctReward?.actions) }
  }
  return { ...x, v: { ...v, [side]: us, actions }, m,
    projectedDraws: (x.projectedDraws ?? 0) + (offer.tutor ? 0 : offer.count),
    rd: side !== 'corp' ? x.rd : offer.tutor ? undefined : x.rd?.slice(offer.count),
    face: uid => drawn.find(t => t.uid === uid) ?? x.face(uid) }
}

// Prioritize combinations with more physical copies. For an unknown
// requirement of size k, the weight is the expected number of matching
// k-card subsets in this draw. It orders probes only. drawOdds computes
// the union and values overlapping hits exactly after the search.
function combinations(ids: string[], pool: Record<string, number>, fixed: string[],
    draws: number, unknown: number, size: number, feasible: (ids: string[]) => boolean) {
  const known = ids.map(id => fixed.filter(t => t === id).length)
  const result: { needs: string[]; weight: number }[] = []
  function add(needs: string[], from: number, repeat: number, slots: number, weight: number) {
    if (needs.length === size) {
      if (feasible(needs)) result.push({ needs, weight })
      return
    }
    for (let i = from; i < ids.length; i++) {
      const id = ids[i], copies = i === from ? repeat + 1 : 1
      const n = copies - known[i]
      if (n > 0 && (n > pool[id] || slots >= draws)) continue
      const next = n > 0 ? weight * (pool[id] - n + 1) / n * (draws - slots) / (unknown - slots) : weight
      add([...needs, id], i, copies, slots + Number(n > 0), next)
    }
  }
  add([], 0, 0, 0, 1)
  return result.sort((a, b) => b.weight - a.weight).slice(0, size === 2 ? 16 : 8)
}

type Objective = {
  candidate: (id: string, joint: boolean) => boolean
  feasible?: (needs: string[], clicks: number) => boolean
  evaluate: (after: Context, drawn: Face[]) => Continuation | undefined
  drawLimit?: number
}

export function dig(x: Context, best: Pick, goal: Objective): Pick {
  const { v } = x, p = v[v.side]
  if (!p.deck || !p.clicks) return best
  const options = drawOffers(x, goal.drawLimit ?? Infinity)
  if (!options.length) return best
  const all = remainingDeck(v)
  if (!all) return best
  const pool = { ...all }
  const top = v.side === 'corp' ? x.rd ?? [] : []
  const joint = options.some(t => t.count > 1)
  const ids = Object.keys(pool).filter(id => pool[id] && goal.candidate(id, joint))
    .sort((a, b) => pool[b] - pool[a] || a.localeCompare(b))
  if (!ids.length) return best
  let unknown = p.deck
  for (const id of top) if (id) {
    if (!pool[id]) return best
    pool[id]--
    unknown--
  }
  let pick = best
  for (const offer of options) {
    const fixed = top.slice(0, offer.count).filter(Boolean)
    const draws = offer.count - fixed.length
    const { tutor, action } = offer
    const choices = tutor ? ids.filter(id => matches(id, tutor)) :
      [...new Set([...fixed.filter(id => ids.includes(id)), ...ids.filter(id => draws && pool[id])])]
    const singles = choices.filter(id => goal.candidate(id, false)).slice(0, 8)
    const hits: Hit[] = []
    function probe(needs: string[]) {
      const drawn = needs.map((id, n) => ({ uid: '?draw/' + n, id }))
      const after = drawnContext(x, offer, drawn)
      const line = goal.evaluate(after, drawn)
      if (!line || tutor && line.nextTurn) return
      // A print is missing only if the sequence consumes every copy
      // already held as well as each additional physical copy.
      if (after.v[v.side].hand.some(f => needs.includes(f.id!) && !line.sources.includes(f.uid))) return
      hits.push({ ...line, needs })
    }
    if (offer.second) {
      const other = cardHints[offer.second.id!]!.searchToHand!
      const titles = ids.filter(id => matches(id, tutor!) || matches(id, other)).slice(0, 8)
      const accepts = ([a, b]: string[]) => matches(a, tutor!) && matches(b, other)
      const feasible = (needs: string[]) => (accepts(needs) || accepts(needs.slice().reverse())) &&
        (goal.feasible?.(needs, p.clicks - offer.clicks) ?? true)
      for (const { needs } of combinations(titles, all, [], 2, p.deck, 2, feasible))
        probe(accepts(needs) ? needs : needs.reverse())
    } else for (const id of singles) probe([id])
    if (!tutor && offer.count >= 2) {
      // Keep the titles involved in usable singles. Fill the rest of
      // the eight-title budget with known cards and likely complements.
      const titles = [...new Set([...hits.map(h => h.needs[0]), ...choices])].slice(0, 8)
      const feasible = (needs: string[]) => goal.feasible?.(needs, p.clicks - offer.clicks) ?? true
      for (let size = 2; size <= Math.min(3, offer.count); size++)
        for (const { needs } of combinations(titles, pool, fixed, draws, unknown, size, feasible)) probe(needs)
    }
    if (!hits.length) continue
    hits.sort((a, b) => b.value - a.value)
    if (tutor) {
      const hit = hits[0], score = hit.value - offer.count, id = hit.needs[0]
      const more = offer.second ? [offer.second.id!, 'fetch ' + hit.needs[1]] : []
      if (score > pick.score) pick = { ...plan(score, fetch), action, tutor: id,
        sequence: [action.id!, 'fetch ' + id, ...more, ...hit.path] }
      continue
    }
    const hand = p.hand.length + offer.count - Number(action.kind === 'play')
    const fallback = Math.min(2, Math.max(0, p.handSize - p.hand.length)) -
      Math.max(0, hand - p.handSize) - (offer.clicks - 1) + Math.min(0, offer.credits)
    const { score, probability, probable } = drawOdds(pool, unknown, draws, fixed, hits, fallback)
    if (score <= pick.score || !probability) continue
    const live = hits.filter((_, i) => probable[i] > 0)
    const outs = live.filter(h => h.needs.length === 1).map(h => h.needs[0])
    const sets = live.filter(h => h.needs.length > 1).map(h => h.needs)
    if (offer.followDraw && !sets.length) continue
    pick = { ...plan(score, 'Draw a card that can fix the hand this turn.'), action,
      sequence: [action.id ?? 'draw', ...(offer.followDraw ? ['draw'] : []),
        'if ' + live[0].needs.join(' + '), ...live[0].path],
      contingent: hits.flatMap((hit, i) => probable[i] > 0
        ? [{ observation: hit.needs.join(' + '), probability: probable[i], path: hit.path }] : []),
      dig: { draws: offer.count, probability, outs, ...(sets.length && { sets }),
        ...(offer.followDraw && { followDraw: true }) } }
  }
  return pick.action === best.action && !pick.tutor ? best : pick
}
