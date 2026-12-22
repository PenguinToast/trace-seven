import type { UnavailableAction, View } from '../types.ts'
import type { Match } from './match.ts'
import { registry, type Abilities, type CardWindow, type Decision, type Definition, type ModeRestriction, type Piece } from './api.ts'
import {
  actionKind, advanceCandidate, advanceReason, clickWindow, playableHand, printedActionKind,
  repeatRestriction, responseWindow, trashResourceQuote, trashResourceTargets, windowRez, windowScoreReason,
} from './actions.ts'
import { scoreCandidate } from './agenda.ts'
import { blockedBreaks } from './breakers.ts'
import { basicTerms, trashResourceTerms } from './actionTerms.ts'
import { pendingInstallTerms } from './installPlan.ts'
import { msg, type Message } from './messages.ts'
import { advanceCost } from './payments.ts'
import { def, programLocked } from './pieces.ts'
import { handReason, isEventOrOperation, playQuote } from './playPlan.ts'
import { isVisible } from './projection.ts'
import { actionTiming, needPriority } from './requirements.ts'
import { rezCandidate, rezFee } from './rez.ts'
import { abilityKind } from './abilityIdentity.ts'

const closed: CardWindow = { phase: 'closed' }

// A plan previews a different menu. Never union it with the current
// offers or let one preparable mode hide the other modes of its copy.
export function explainCardActions(
  g: Match, view: View, decision: Decision, active: readonly Piece[], suppressed: Map<Piece, Message>,
) {
  const deciding = view.side === view.decision
  // Both seats see the same priority window. Only one can act in it.
  const window = deciding || decision.priority ? decision.cardWindow ?? closed : view.responses ? responseWindow : closed
  const waiting = !deciding && decision.priority ? needPriority : undefined
  view.unavailable = unavailableActions(g, view.side, window, view.responses ?? view.actions, active, suppressed, waiting)
  if (deciding && view.side === 'runner' && view.phase === 'access' && view.focus?.id && decision.blockedAccess) {
    const byCard = view.unavailable ??= {}
    const reasons = byCard[view.focus.uid] ??= []
    reasons.push(...structuredClone(decision.blockedAccess))
  }
  if (view.nextActions)
    view.nextUnavailable = unavailableActions(g, view.side, clickWindow, view.nextActions, active, suppressed)
}

// Explain direct actions and printed modes only. A trigger or another
// card's choice may grant special permission; it isn't a standing offer.
function unavailableActions(
  g: Match, side: View['side'], window: CardWindow, menu: View['actions'],
  active: readonly Piece[], suppressed: Map<Piece, Message>, waiting?: Message,
): View['unavailable'] {
  const { phase } = window
  const offered = new Map<string, Set<string>>()
  for (const { card, kind, abilityMode } of menu) {
    if (!card) continue
    if (!offered.has(card)) offered.set(card, new Set())
    offered.get(card)!.add(kind === 'ability' ? abilityKind(card, abilityMode) : kind)
  }

  const out: NonNullable<View['unavailable']> = {}
  function add(p: Piece, blocked: UnavailableAction) {
    const rows = out[p.uid] ??= []
    rows.push(blocked)
  }
  function ability(p: Piece, rule?: Abilities, quick?: Definition['quickAbility']) {
    if (!rule) return
    // While the other seat holds priority, check printed requirements in
    // this window. A mode that otherwise qualifies still needs priority.
    // Distinct click actions use the same copy/mode tuple as turn history.
    const restriction: ModeRestriction | undefined = waiting ? () => waiting
      : g.distinctAction && phase === 'action-only'
        ? (mode, kind) => repeatRestriction(g, printedActionKind(p.uid, mode, kind))
        : undefined
    for (const row of rule.unavailable(g, p, side, phase, restriction)) {
      if (phase === 'closed' && offered.get(p.uid)?.has(abilityKind(p.uid, row.abilityMode))) continue
      const ice = side === 'runner' && !waiting && phase === 'encounter-ice' && g.run?.ice
      add(p, ice && quick?.whenBlockedAtIce && quick.mode === row.abilityMode &&
        !programLocked(g, p) && quick.whenBlockedAtIce(g, p)
        ? { ...row, encounterAbility: ice.uid } : row)
    }
  }

  const clickTiming = actionTiming(phase)
  for (const p of playableHand(g, side)) {
    const d = def(p)
    const legal = offered.get(p.uid)
    if (!legal?.has('play') && !legal?.has('select')) {
      const quote = isEventOrOperation(p) ? playQuote(g, p) : undefined
      const reason = clickTiming ?? repeatRestriction(g, actionKind({ kind: 'play', id: p.id })) ?? handReason(g, p, quote)
      if (reason) {
        const kind = quote ? 'play' : 'install'
        const terms = quote ? basicTerms('play', quote.price, quote.clicks) : pendingInstallTerms(g, p)
        add(p, { kind, terms, reason })
      }
    }
    ability(p, d.handAbilities)
  }
  for (const p of g[side].discard)
    if (!offered.get(p.uid)?.has('select')) ability(p, def(p).discardAbilities)

  if (side === 'corp' && !clickTiming && !waiting) for (const p of trashResourceTargets(g)) {
    if (offered.get(p.uid)?.has('trash-resource')) continue
    const quote = trashResourceQuote(g, p)
    const reason = repeatRestriction(g, 'trash-resource') ?? quote.reason
    if (reason) add(p, { kind: 'trash-resource', terms: trashResourceTerms(quote.cost, quote.price), reason })
  }

  if (side === 'corp') for (const p of g.installed('corp')) {
    const legal = offered.get(p.uid)
    if (rezCandidate(p)) {
      if (!legal?.has('rez') && !legal?.has('select')) {
        const rez = windowRez(g, p, window)
        const reason = rez.reason ?? waiting
        if (reason) add(p, { kind: 'rez', terms: basicTerms('rez', rez.quote?.cost ?? rezFee(g, p)), reason })
      }
      if (!g.activeCorpInstall(p))
        for (const blocked of g.abilitiesOf(p).abilities?.unavailable(g, p, side, 'closed') ?? [])
          add(p, { ...blocked, reason: msg('Abilities require this card to be rezzed.') })
    }
    if (scoreCandidate(p) && !legal?.has('score')) {
      const reason = windowScoreReason(g, p, window) ?? waiting
      if (reason) add(p, { kind: 'score', terms: basicTerms('score'), reason })
    }
    if (advanceCandidate(p) && !legal?.has('advance')) {
      const reason = clickTiming ?? repeatRestriction(g, 'advance') ?? advanceReason(g, p)
      if (reason) add(p, { kind: 'advance', terms: basicTerms('advance', advanceCost), reason })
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
    ability(p, d.abilities, d.quickAbility)
    if (side === 'runner' && (d.breaker || d.iceBreakCost !== undefined))
      for (const blocked of blockedBreaks(g, p, phase, d, waiting)) add(p, blocked)
  }
  // Like publicAction, detach the view from terms shared by printed rules.
  return Object.keys(out).length ? structuredClone(out) : undefined
}
