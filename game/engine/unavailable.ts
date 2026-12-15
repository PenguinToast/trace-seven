import type { UnavailableAction, View } from '../types.ts'
import type { Match } from './match.ts'
import { registry, type Abilities, type Decision, type Piece } from './api.ts'
import { actionKind, advanceCandidate, advanceFundingReason, iceRezTiming, playableHand, repeatRestriction, rezWindow, scoreWindow } from './actions.ts'
import { scoreCandidate, scoreReason } from './agenda.ts'
import { blockedBreaks } from './breakers.ts'
import { basicTerms } from './actionTerms.ts'
import { hostDiscount, installFee } from './installPlan.ts'
import { msg, type Message } from './messages.ts'
import { def } from './pieces.ts'
import { handReason, isEventOrOperation } from './playPlan.ts'
import { isVisible } from './projection.ts'
import { actionTiming, needClicks } from './requirements.ts'
import { rezCandidate, rezFee, rezReason } from './rez.ts'
import { priorityPhase } from './timing.ts'

function liveWindow(d: Decision, v: View) {
  if (v.side !== v.decision) return v.responses ? 'response' : undefined
  if (v.phase === 'action') return d.paidActionWindow ? 'response' : undefined
  return v.window
}

// Explain direct actions and printed modes only. A trigger or another
// card's choice may grant special permission; it isn't a standing offer.
export function unavailableActions(
  g: Match, view: View, decision: Decision, active: Piece[], suppressed: Map<Piece, Message>,
): View['unavailable'] {
  const { side } = view
  const window = liveWindow(decision, view)
  const deciding = side === view.decision
  const action = deciding && (view.phase === 'action' || !!view.nextActions)
  const phase = action ? (window ? 'action' : 'action-only')
    : window ? priorityPhase(window) : deciding && view.phase === 'movement' ? 'movement' : 'closed'

  const offered = new Map<string, Set<string>>()
  for (const menu of [view.actions, view.responses, view.nextActions, view.prepare?.actions]) {
    for (const { card, kind } of menu ?? []) {
      if (!card) continue
      if (!offered.has(card)) offered.set(card, new Set())
      offered.get(card)!.add(kind)
    }
  }

  const out: NonNullable<View['unavailable']> = {}
  function add(p: Piece, blocked: UnavailableAction) {
    const rows = out[p.uid] ??= []
    rows.push(blocked)
  }
  function ability(p: Piece, rule?: Abilities) {
    if (!rule) return
    for (const blocked of rule.unavailable(g, p, side, phase)) add(p, blocked)
    // An extra action that must differ from earlier actions uses exactly
    // the same copy and mode identity as the action menu and saved history.
    if (action && g.distinctAction && rule.turnActions?.length) {
      for (const a of rule(g, p, side, 'action-only')) {
        const reason = repeatRestriction(g, actionKind({ card: p.uid, ...a }))
        if (reason) add(p, { terms: a.terms ?? { effect: a.labelMessage }, reason })
      }
    }
  }

  const clickTiming = actionTiming(phase)
  for (const p of playableHand(g, side)) {
    const d = def(p)
    const legal = offered.get(p.uid)
    if (!legal?.has('play') && !legal?.has('select')) {
      const play = isEventOrOperation(p)
      const reason = clickTiming ?? repeatRestriction(g, play ? p.card.type : 'install') ?? handReason(g, p)
      if (reason) {
        const kind = play ? 'play' : 'install'
        const terms = play
          ? basicTerms('play', d.variableCost ? null : g.playCost(p), 1 + g.extraClicks(p))
          : basicTerms('install', p.card.type === 'ice' ? undefined : installFee(g, p, hostDiscount(g, p)))
        add(p, { kind, terms, reason })
      }
    }
    ability(p, d.handAbilities)
  }
  for (const p of g[side].discard)
    if (!offered.get(p.uid)?.has('select')) ability(p, def(p).discardAbilities)

  if (side === 'corp') for (const p of g.installed('corp')) {
    const legal = offered.get(p.uid)
    if (rezCandidate(p)) {
      if (!legal?.has('rez') && !legal?.has('select')) {
        const reason = iceRezTiming(g, p, phase) ?? (!window || !rezWindow(window)
          ? msg('Requires a rez window.') : rezReason(g, p))
        if (reason) add(p, { kind: 'rez', terms: basicTerms('rez', rezFee(g, p)), reason })
      }
      if (!g.activeCorpInstall(p))
        for (const blocked of g.abilitiesOf(p).abilities?.unavailable(g, p, side, 'closed') ?? [])
          add(p, { ...blocked, reason: msg('Abilities require this card to be rezzed.') })
    }
    if (scoreCandidate(p) && !legal?.has('score')) {
      const reason = !window || !scoreWindow(g, window) ? msg('Requires a scoring window.') : scoreReason(g, p)
      if (reason) add(p, { kind: 'score', terms: basicTerms('score'), reason })
    }
    if (advanceCandidate(p) && !legal?.has('advance')) {
      const reason = clickTiming ?? needClicks(1, g.corp.clicks) ?? repeatRestriction(g, 'advance') ?? advanceFundingReason(g, p)
      if (reason) add(p, { kind: 'advance', terms: basicTerms('advance', 1), reason })
    }
  }
  // Only use suppression sources already visible to this seat. The
  // printed modes can be displayed while their rules are out of play.
  for (const [p, reason] of suppressed) {
    const d = registry[p.id]
    for (const blocked of d.abilities?.unavailable(g, p, side, 'closed') ?? [])
      add(p, { ...blocked, reason })
    if (side === 'runner' && (d.breaker || d.iceBreakCost !== undefined))
      for (const blocked of blockedBreaks(g, p, 'closed', d)) add(p, { ...blocked, reason })
  }
  for (const p of active) {
    if (!isVisible(side, p) || suppressed.has(p)) continue
    const d = def(p)
    if (phase === 'closed' && offered.get(p.uid)?.has('ability')) continue
    ability(p, d.abilities)
    if (side === 'runner' && (d.breaker || d.iceBreakCost !== undefined))
      for (const blocked of blockedBreaks(g, p, phase)) add(p, blocked)
  }
  return Object.keys(out).length ? out : undefined
}
