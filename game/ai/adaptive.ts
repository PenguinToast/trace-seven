import { cards } from '../catalog.ts'
import { levels } from '../protocol.ts'
import type { Action, Side, View } from '../types.ts'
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
// Translate policy agreement into opponent strength. An Apprentice Corp
// is a bigger hurdle for a Runner on the advanced lists. Use only the
// player's own starting list, never the opponent's cards or deck name.
function opponentLevels(v: View) {
  if (v.side === 'corp') return [0, 1, 2]
  let outside = 0, size = 0
  for (const [id, copies] of Object.entries(v.decklist ?? {})) {
    size += copies
    if (!cards[id]?.formats.includes('core')) outside += copies
  }
  // Faction lists use only the two introductory boxes. Advanced lists
  // use at least 40% other cards. Interpolate for mixed lists so one
  // substitution cannot suddenly move the calibration a full level.
  const expanded = size ? Math.min(1, outside / (0.4 * size)) : 0
  return [-0.5 - 0.5 * expanded, 1 - expanded, 2]
}
const step = 0.5
const resultWeight = 0.38
const floor = (player: Side) => player === 'runner' ? -1 : 0
const strength = (s: Skill, player: Side) => bound(s.estimate + s.adjustment, floor(player), 2)
export function startAdaptive(prior: Skill = { estimate: 1, adjustment: 0 }, player: Side): Adaptation {
  return { ...prior, observer: {}, tier: Math.round(strength(prior, player) / step) * step, pending: 0 }
}

// Keep results separate from move similarity. A creative player who routinely
// beats the bot should face stronger opposition even if the observer disagrees.
export function nextSkill({ estimate, adjustment }: Skill, won: boolean, player: Side): Skill {
  const nudge = 0.9 * adjustment + (won ? resultWeight : -resultWeight)
  // Keep at most one result past either limit. A lone reversal after
  // a streak needn't bounce the player straight off the end setting.
  return { estimate, adjustment: bound(nudge, floor(player) - estimate - resultWeight, 2 - estimate + resultWeight) }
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
  if (!matched || (plausible[0] === 0 && plausible.at(-1) === 2)) return 0
  const anchors = opponentLevels(v)
  return bound(state.estimate, anchors[plausible[0]], anchors[plausible.at(-1)!]) - state.estimate
}

const plays = new Set(['play', 'run', 'credit', 'draw', 'advance', 'ability', 'score', 'remove-tag', 'purge', 'trash-resource'])

export function observePlayer(state: Adaptation, view: View, key: string, ordinary = true) {
  const action = view.actions.find(a => a.key === key)
  if (!action || view.decision !== view.side) return
  const x = observeDecision(view, 'hard', state.observer, undefined, false)
  if (ordinary && view.phase === 'action' && !view.run && plays.has(action.kind))
    state.pending += evidence(state, view, action)
  rememberAction(x, action, state.observer)
}

// Apply only at the start of the opponent's turn. Limit the influence of
// correlated actions, and use hysteresis to avoid switching back and forth.
export function startOpponentTurn(state: Adaptation, player: Side) {
  state.estimate = bound(state.estimate + 0.45 * bound(state.pending, -1, 1), floor(player), 2)
  state.pending = 0
  const target = strength(state, player)
  if (target >= state.tier + 0.35) state.tier += step
  else if (target <= state.tier - 0.35) state.tier -= step
}
