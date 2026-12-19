import { cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { activeBreakers, classes } from '../encounters.ts'
import { budget, resources } from '../resources.ts'
import type { Budget, Move } from '../search.ts'
import { counters, has, spec } from '../shared.ts'
import { coreCost } from './core.ts'
import { basicCards } from './draw.ts'
import { availableDraws } from './grinder.ts'

export type State = Budget & {
  spent: string[]
  installed: string[]
  activations: Record<string, number>
  memory: number
  tags: number
  basic?: boolean
}

// Only active, offered abilities can supply resources. Counter pools
// belong to a physical copy, even if two abilities share the same name.
function payout(action: Action, f: Face, deck: number): Move<State> | undefined {
  const label = f.id!, hint = cardHints[label], cash = counters(f, 'credit')
  const clear = typeof hint?.clearTag === 'object' && (action.abilityMode === 'remove-tag' || action.abilityMode === 'extra-clicks')
    ? hint.clearTag : undefined
  const power = hint?.powerIncome
  const ability = hint?.economyAction
  if ((!ability && !clear && !power) || ability?.mode && ability.mode !== action.abilityMode) return
  const rate = ability?.credits ?? clear?.credits ?? power?.gain ?? 0
  const clicks = action.clickCost ?? ability?.clicks ?? Number(!power)
  const limit = power ? counters(f, 'power') : !ability?.repeat ? 1 :
    ability.fromCounters ? Math.ceil(cash / rate) : Infinity
  return { action, label, source: limit === 1 ? f.uid : undefined, step(s) {
    const used = s.activations[f.uid] ?? 0
    if (used >= limit || clicks > s.clicks) return
    const n = Math.min(ability?.draw ?? 0, deck - s.drawn)
    const stored = cash + (ability?.storesOnInstall ?? 0) * s.installed.length
    const credits = ability?.fromCounters ? Math.min(rate, stored - rate * used) :
      ability?.takeAll ? rate + stored : rate
    const leaves = clear || ability?.trash || ability?.fromCounters && stored <= rate * (used + 1)
    return { ...s, credits: s.credits + credits, clicks: s.clicks + (clear?.clicks ?? (ability?.gainClicks ?? 0) - clicks),
      drawn: s.drawn + n, grip: s.grip + n, tags: Math.max(0, s.tags - Number(!!clear)),
      spent: leaves ? [...s.spent, f.uid].sort() : s.spent,
      activations: limit > 1 && limit < Infinity ? { ...s.activations, [f.uid]: used + 1 } : s.activations }
  } }
}

export function setup(x: Context) {
  const { v } = x, r = v.runner
  const deck = Math.min(r.deck, availableDraws(x))
  const moves: Move<State>[] = resources<State>(x).map(move => ({ ...move, step(s: State) {
    const next = move.step(s)
    if (!next || !move.source) return next
    const overflow = Math.max(0, next.drawn - deck)
    return { ...next, drawn: next.drawn - overflow, grip: next.grip - overflow,
      spent: [...next.spent, move.source].sort() }
  } }))
  for (const action of v.actions) {
    if (action.kind === 'draw') {
      const first = basicCards(x, 1)
      moves.push({ action, label: 'draw', step(s) {
        const n = Math.min(s.basic ? 1 : first, deck - s.drawn)
        if (n) return { ...s, clicks: s.clicks - 1, basic: true, grip: s.grip + n, drawn: s.drawn + n }
      } })
    }
    if (action.kind !== 'ability' || action.secondary) continue
    const f = x.face(action.card)
    const move = f?.id && payout(action, f, deck)
    if (move) moves.push(move)
  }
  for (const f of r.hand) {
    const id = f.id!, card = spec(f)
    if (card?.cost == null || coreCost(id) || !(classes[id] ||
        cardHints[id]?.access && (card.type === 'hardware' || card.type === 'program'))) continue
    if (card.unique && has(v.rig, id)) continue
    const action = v.actions.find(a => a.kind === 'play' && a.card === f.uid && !a.secondary)
    if (!action && (card.cost <= r.credits || cardHints[id]?.conditionalPlay) || action?.playWarningMessage) continue
    const price = action?.installCost ?? action?.creditCost ?? card.cost
    moves.push({ label: id, action, source: f.uid, step(s) {
      const memory = s.memory + (card.memory ?? 0)
      if (memory > (r.maxMemory ?? 4) || card.unique && s.installed.some(uid => x.face(uid)?.id === id)) return
      // The first install may consume a discount. Never use it twice.
      const cost = s.installed.length ? Math.max(price, card.cost!) : price
      return { ...s, credits: s.credits - cost, clicks: s.clicks - (action?.clickCost ?? 1), memory,
        grip: s.grip - 1, installed: [...s.installed, f.uid].sort() }
    } })
  }
  return moves
}

export function project(x: Context, s: State): Context {
  const { v } = x, r = v.runner
  const hand = r.hand.filter(f => !s.spent.includes(f.uid) && !s.installed.includes(f.uid))
  // An unseen draw is a damage buffer. It cannot become a guessed
  // breaker or event. Re-plan on the actual hand after every action.
  while (hand.length < s.grip) hand.push({ uid: '' })
  const rig = v.rig.filter(f => !s.spent.includes(f.uid)).concat(s.installed.map(uid => x.face(uid)!))
  const runner = { ...r, hand, credits: s.credits, clicks: s.clicks, tags: s.tags,
    deck: r.deck - s.drawn, memory: s.memory }
  const next = { ...v, rig, runner }
  return { ...x, v: next, breakers: activeBreakers(next), projectedDraws: (x.projectedDraws ?? 0) + s.drawn }
}

export function opening(x: Context): State {
  const r = x.v.runner
  return { ...budget(x), spent: [], installed: [], activations: {}, memory: r.memory ?? 0, tags: r.tags ?? 0 }
}
