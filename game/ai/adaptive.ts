import { levels } from '../protocol.ts'
import type { Action, View } from '../types.ts'
import { context } from './context.ts'
import { observeDecision, rememberAction, type Memory } from './memory.ts'
import { rank } from './policy.ts'

// The observer belongs to the human seat. Only tier crosses to the bot.
export interface Skill {
  estimate: number
  adjustment: number
}

export interface Adaptation extends Skill {
  observer: Memory
  tier: number
  pending: number
}

const bound = (n: number, min: number, max: number) => Math.max(min, Math.min(max, n))
const strength = (s: Skill) => bound(s.estimate + s.adjustment, 0, 2)
export function startAdaptive(prior: Skill = { estimate: 1, adjustment: 0 }): Adaptation {
  return { ...prior, observer: {}, tier: Math.round(strength(prior)), pending: 0 }
}

// Keep results separate from move similarity. A creative player who routinely
// beats the bot should face stronger opposition even if the observer disagrees.
export function nextSkill({ estimate, adjustment }: Skill, won: boolean): Skill {
  const nudge = 0.9 * adjustment + (won ? 0.32 : -0.32)
  return { estimate, adjustment: bound(nudge, -estimate, 2 - estimate) }
}

// Two copies of a card in hand can produce the very same play. Keep
// destinations and abilities distinct, and ignore display text and order.
function same(a: Action, b: Action) {
  return a.key === b.key || (a.kind === 'play' && b.kind === 'play' && !!a.id &&
    a.id === b.id && a.server === b.server && a.target === b.target && a.mode === b.mode)
}

function evidence(state: Adaptation, v: View, played: Action) {
  const scores = new Map<string, number>()
  const plausible: number[] = []
  let matched = false
  for (const [i, level] of levels.entries()) {
    scores.clear()
    const best = rank(context(v, level, state.observer), scores)
    if (!best) return 0
    const agrees = same(best.action, played)
    matched ||= agrees
    // Scores only have meaning within one policy. Give tied or nearly
    // tied plays the benefit of the doubt, including duplicate cards.
    if (agrees || best.score - (scores.get(played.key) ?? -Infinity) <= 0.5)
      plausible.push(i)
  }
  // An unfamiliar line is not evidence of a mistake. Only move toward
  // the nearest plausible level if outside the whole interval.
  if (!matched) return 0
  return bound(state.estimate, plausible[0], plausible.at(-1)!) - state.estimate
}

const plays = new Set(['play', 'run', 'credit', 'draw', 'advance', 'ability', 'score', 'remove-tag', 'purge', 'trash-resource'])

export function observePlayer(state: Adaptation, view: View, key: string, ordinary = true) {
  const action = view.actions.find(a => a.key === key)
  if (!action || view.decision !== view.side) return
  const x = observeDecision(view, 'hard', state.observer)
  if (ordinary && view.phase === 'action' && !view.run && plays.has(action.kind))
    state.pending += evidence(state, view, action)
  rememberAction(x, action, state.observer)
}

// Apply only at the start of the opponent's turn. Limit the influence of
// correlated actions, and use hysteresis to avoid switching back and forth.
export function startOpponentTurn(state: Adaptation) {
  state.estimate = bound(state.estimate + 0.35 * bound(state.pending, -1, 1), 0, 2)
  state.pending = 0
  if (strength(state) >= state.tier + 0.55) state.tier++
  else if (strength(state) <= state.tier - 0.55) state.tier--
}
