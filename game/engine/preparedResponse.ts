import { labeled, msg } from './messages.ts'
import { createHash } from 'node:crypto'
import type { Action, Side, View } from '../types.ts'
import type { Decision, Option } from './api.ts'
import type { Match } from './match.ts'
import { priorityPhase, type Stop } from './timing.ts'
import { windowAbilities } from './actions.ts'
import { beforeApproach, nextApproach } from './approachPass.ts'
import { offerKey, queuedChoice, wireTerms } from './choices.ts'
import { nextIce } from './priority.ts'
import { publicAction } from './projection.ts'
import { displayedIce } from './encounterSubs.ts'

type Offer = NonNullable<View['prepare']>
type Target = { game: Match; when: Offer['when']; window: Stop }

// Only rules data survives a restart. The temporary button key and localized
// label are never consulted when resolving the player's instruction.
export type Prepared = {
  side: Side
  window: Stop
  when: Offer['when']
  quote: string
  choice: string
  // A different rez during this approach does not satisfy Ask on rez.
  ice?: string
  // A play can suspend for payment or targets before priority returns.
  followUp?: true
}

function target(g: Match, d: Decision, side: Side, pending?: Prepared): Target | undefined {
  const r = g.run
  if (g.winner || d.side === side || r?.ended || r?.flags.redirected || r?.flags.forcedDepth || r?.flags.offRun) return
  if (pending?.followUp && !d.priority) return { game: g, window: pending.window, when: 'resolve' }
  if (r && !d.window && d.phase === 'movement' && d.options.some(o => o.kind === 'jack-out')) {
    const position = Math.max(0, r.position - 1)
    const game = nextApproach(g, position)
    // At faceup ice the Corp's meaningful offer is often *before* approach.
    // This also keeps a matching approach trigger out of the forecast.
    if (position && (!game || game.run?.ice?.rezzed))
      return { game: beforeApproach(g, position), when: 'continue', window: 'inward' }
    if (game) return { game, when: 'continue', window: position ? 'approach-ice' : 'approach-server' }
  }
  if (!d.priority || !d.window) return
  // Priority at the old ice may finish after the Runner has moved.
  // The engine cannot honor a prepared answer for the displaced window.
  if (d.cardWindow && d.cardWindow.phase !== priorityPhase(d.window)) return
  // An opposing play already cancels the queued answer and returns priority.
  if (g.priorityIntent?.side === side && g.priorityIntent.state === 'queued') return
  if (r && d.window === 'inward' && (side === 'runner' && d.priority === 'last' || pending?.window === 'approach-ice')) {
    const game = nextApproach(g, r.position)
    if (game) return { game, when: 'pass', window: 'approach-ice' }
  }
  // The second pass closes the window. A new play may give priority back,
  // but there is no safe price or target to quote on the changed board.
  const rez = side === 'runner' && d.window === 'approach-ice' && r?.ice && !r.ice.rezzed ? r.ice : undefined
  if (rez && pending?.ice === rez.uid) return { game: g, when: 'rez', window: d.window }
  return { game: g, when: d.priority === 'first' ? 'pass' : rez ? 'rez' : 'act', window: d.window }
}

function responseIce(g: Match, window?: Stop) {
  return window === 'inward' ? nextIce(g) : g.run && displayedIce(g.run)
}

export function quoteWindow(g: Match, d: Decision) {
  const r = g.run
  // Both the visible offer and its action keys must use the public slot.
  const ice = responseIce(g, d.window)
  return offerKey(r && r.ice !== ice ? { ...r, ice } : r, d, g.legacyChoices)
}

export function prepareResponse(g: Match, d: Decision, side: Side, generation: number | string, pending?: Prepared) {
  const at = target(g, d, side, pending)
  if (!at) return
  const { game, window, when } = at
  const ice = responseIce(game, window)
  const conditional = when === 'act' || when === 'rez' || when === 'resolve'
  const options = conditional ? [] : windowAbilities(game, side, window)
  const decision = { side, phase: priorityPhase(window), window, options }
  const quote = quoteWindow(game, decision)
  const plans = new Map<string, Prepared>()
  const actions: Action[] = []
  let prepared: string | undefined
  function add(choice: string, option: Option) {
    const plan = { side, window, when, quote, choice, ...(when === 'rez' && { ice: ice!.uid }) }
    const hash = g.signChoice('prepare', [plan, wireTerms(option)]) ??
      createHash('sha256').update(JSON.stringify(plan)).digest('base64url')
    const key = 'prepare/' + generation + '.' + hash
    plans.set(key, plan)
    actions.push(publicAction(game, option, key))
    if (pending?.window === window && pending.choice === choice && (choice === 'ask' || pending.quote === quote))
      prepared = key
  }
  if (!conditional) {
    const leave = window === 'approach-ice' && side === 'corp' && ice && !ice.rezzed
    // Keep voluntary break plans and letting unbroken subroutines fire
    // in the encounter controls, where the consequences are visible.
    const unsafe = side === 'runner' && window === 'encounter-ice' && game.run?.subs.some(s => !s.broken && !s.fired)
    if (!unsafe) add('pass', { kind: 'continue', ...labeled(msg(leave ? 'Leave unrezzed' : 'Pass priority')) })
    for (const o of options) {
      if (o.kind !== 'ability' && o.kind !== 'rez' || o.secondary) continue
      // A single instruction has no target choice. As before, allow the
      // printed activation (e.g. boost once), never a prepared break plan.
      if (o.breakQuote && game.run?.subs.length !== 1) continue
      add(queuedChoice(decision, o, g.legacyChoices), o.breakQuote ? { ...o, breakQuote: undefined } : o)
    }
  }
  add('ask', { kind: 'ask', ...labeled(msg('Ask me')) })
  const prepare: Offer = { when, window, ...(ice && { ice: ice.uid }), actions }
  return { prepare, prepared, plans }
}

// A plan can cross the jack-out choice and plain passes on the way to
// the quoted ice. Never let an instruction follow a different run or turn.
export function afterDecision(p: Prepared, d: Decision, o: Option): Prepared | undefined {
  if (p.followUp && !d.priority) return p
  if (p.side === d.side) return
  if (!d.priority) return p.when === 'continue' && o.kind === 'continue' ? p : undefined
  if (o.kind === 'continue' || o.earlyAnswer) return p.when === 'act' ? undefined : p
  if (d.window !== p.window || p.choice === 'pass') return
  if (p.when === 'rez') return { ...p, followUp: true }
  // They acted first. Keep a request for priority in this window, never
  // an instruction to spend resources against a changed position.
  return { ...p, when: 'pass', choice: 'ask', followUp: true }
}
