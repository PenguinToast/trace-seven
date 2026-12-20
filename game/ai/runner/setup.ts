import { projectedPayout } from './payout.ts'
import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { activeBreakers } from '../encounters.ts'
import { budget, resources } from '../resources.ts'
import type { Budget, Move } from '../search.ts'
import { counters, has, type PreparedInstall, spec } from '../shared.ts'
import { coreCost } from './core.ts'
import { basicCards, basicIncome } from './draw.ts'
import { bindsOnInstall, installExtra, installOptions, projectInstall, routeTool } from './installEffects.ts'
import { installPair, installPrice } from './programs.ts'
import { availableDraws } from './grinder.ts'
import { prepareTurn, updateTurn } from './setupTurn.ts'

export type State = Budget & {
  spent: string[]
  installed: string[]
  bindings?: Record<string, PreparedInstall>
  start?: boolean
  turn?: boolean
  activations: Record<string, number>
  memory: number
  tags: number
  basic?: boolean
  pairType?: string
}

// Only active, offered abilities can supply resources. Counter pools
// belong to a physical copy, even if two abilities share the same name.
function payout(action: Action, f: Face, deck: number): Move<State> | undefined {
  const label = f.id!, hint = cardHints[label], cash = counters(f, 'credit')
  const clear = typeof hint?.clearTag === 'object' && (action.abilityMode === 'remove-tag' || action.abilityMode === 'extra-clicks')
    ? hint.clearTag : undefined
  const power = hint?.powerIncome
  const ability = projectedPayout(f)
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
      activations: limit < Infinity && (limit > 1 || s.turn) ? { ...s.activations, [f.uid]: used + 1 } : s.activations }
  } }
}

export function setup(x: Context, mode: boolean | 'turn' = false): Move<State>[] {
  return mode === 'turn' ? prepareTurn(x, y => ordinarySetup(y, false, true)) : ordinarySetup(x, mode)
}

function ordinarySetup(x: Context, forHorizon = false, forTurn = false) {
  const { v } = x, r = v.runner
  const pair = installPair(v)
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
      const first = basicCards(x, 1), reward = basicIncome(x)
      moves.push({ action, label: 'draw', step(s) {
        const n = Math.min(s.basic ? 1 : first, deck - s.drawn)
        if (n) return { ...s, clicks: s.clicks - 1, basic: true, credits: s.credits + (s.basic ? 0 : reward), grip: s.grip + n, drawn: s.drawn + n }
      } })
    }
    if (action.kind !== 'ability' || action.secondary) continue
    const f = x.face(action.card)
    const move = f?.id && payout(action, f, deck)
    if (move) moves.push(move)
  }
  for (const f of r.hand) {
    if (!f.id) continue
    const id = f.id!, card = spec(f)
    const creates = cardHints[id]?.createEvents
    if (creates) {
      const action = v.actions.find(a => a.kind === 'play' && a.card === f.uid && !a.secondary)
      if (!action || action.playWarningMessage) continue
      moves.push({ label: id, action, source: f.uid, step(s) {
        return { ...s, clicks: s.clicks - (action.clickCost ?? 1), grip: s.grip + creates.copies - 1,
          credits: s.credits - (action.creditCost ?? card.cost ?? 0), spent: [...s.spent, f.uid].sort() }
      } })
      // Created copies are known. Only unconditional cash events can
      // pay for another action, and each costs its own click and copy.
      const target = cardHints[creates.id], cash = target?.refill?.credits
      if (cash && !target.conditionalPlay && !target.extraPlayClicks) {
        const cost = cards[creates.id].cost ?? 0
        moves.push({ label: creates.id, step(s) {
          const used = s.activations[f.uid] ?? 0
          if (!s.spent.includes(f.uid) || used >= creates.copies || s.credits < cost) return
          return { ...s, credits: s.credits + cash - cost, clicks: s.clicks - 1, grip: s.grip - 1,
            activations: { ...s.activations, [f.uid]: used + 1 } }
        } })
      }
      continue
    }
    if (card?.cost == null || coreCost(id) || !(routeTool(id, forTurn) || forHorizon && cardHints[id]?.stackSearchCost !== undefined ||
        cardHints[id]?.access && (card.type === 'hardware' || card.type === 'program'))) continue
    if (card.unique && has(v.rig, id)) continue
    const action = v.actions.find(a => a.kind === 'play' && a.card === f.uid && !a.secondary)
    if (!action && (card.cost <= r.credits || cardHints[id]?.conditionalPlay) || action?.playWarningMessage) continue
    const price = action?.installCost ?? action?.creditCost ?? installPrice(v, id)
    const move: Move<State> = { label: id, action, source: f.uid, step(s) {
      const memory = s.memory + (card.memory ?? 0)
      if (memory > (r.maxMemory ?? 4) || card.unique && s.installed.some(uid => x.face(uid)?.id === id)) return
      // The first install may consume a discount. Never use it twice.
      const cost = s.installed.length || x.turnSetup?.installed ? Math.max(price, card.cost!) : price
      const clicks = s.pairType === card.type ? 0 : action?.clickCost ?? 1
      return { ...s, credits: s.credits - cost, clicks: s.clicks - clicks, memory,
        ...(pair && !s.installed.length && { pairType: card.type }),
        grip: s.grip - 1, installed: [...s.installed, f.uid] }
    } }
    // The horizon binds once it knows the destination and installation
    // turn. In a concrete line, bind against the board *at this step*.
    let choices: ReturnType<typeof installOptions> | undefined
    if (!forHorizon && bindsOnInstall(id)) move.resolve = (before, paid) => {
      const board = before.installed.length ? project(x, before) : x
      const options = board === x ? choices ??= installOptions(board, f) : installOptions(board, f)
      const allowed = action?.iceHosts
      return (allowed ? options.filter(t => t?.card && allowed.includes(t.card)) : options).map(choice => choice ? {
        ...paid, credits: paid.credits - installExtra(f, choice),
        bindings: { ...paid.bindings, [f.uid]: choice },
      } : paid)
    }
    moves.push(move)
  }
  // An optional install is only live until the next decision. In
  // particular, taking income between two installs spends the window.
  if (!pair) return moves
  return moves.map(move => ({ ...move, step(s: State) {
    const next = move.step(s)
    return next && s.pairType ? { ...next, pairType: undefined } : next
  } }))
}

export function project(x: Context, s: State): Context {
  const { v } = x, r = v.runner
  const hand = r.hand.filter(f => !s.spent.includes(f.uid) && !s.installed.includes(f.uid))
  // An unseen draw is a damage buffer. It cannot become a guessed
  // breaker or event. Re-plan on the actual hand after every action.
  while (hand.length < s.grip) hand.push({ uid: '' })
  const rig = s.spent.length ? v.rig.filter(f => !s.spent.includes(f.uid)) : v.rig
  const runner = { ...r, hand, credits: s.credits, clicks: s.clicks, tags: s.tags,
    deck: r.deck - s.drawn, memory: s.memory }
  const choices = s.turn && s.spent.length ? v.choices?.filter(t => !s.spent.includes(t.source)) : v.choices
  const next = { ...v, rig, runner, choices }
  let projected: Context = { ...x, v: next, breakers: activeBreakers(next), projectedDraws: (x.projectedDraws ?? 0) + s.drawn }
  for (const uid of s.installed)
    projected = projectInstall(projected, x.face(uid)!, s.bindings?.[uid])
  return s.turn ? updateTurn(x, s, projected) : projected
}

export function opening(x: Context): State {
  const r = x.v.runner
  return { ...budget(x), spent: [], installed: [], activations: {}, memory: r.memory ?? 0, tags: r.tags ?? 0,
    ...(x.v.phase === 'start-window' && { start: true }), ...(x.turnSetup?.basic && { basic: true }) }
}
