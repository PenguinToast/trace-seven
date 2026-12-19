import { isDeclineRestMode } from '../../engine/gameplayMessages.ts'
import { cards } from '../../catalog.ts'
import type { Action, Face, View } from '../../types.ts'

// Share inspection only for several offers from one known physical copy.
export function sharedAbilitySource(faces: (Face | undefined)[]) {
  const first = faces[0]
  if (faces.length < 2 || !first?.id || !first.uid) return
  return faces.every(f => f?.uid === first.uid && f.id === first.id) ? first : undefined
}

// Hosted cards, identities and ice can offer the same kinds of activations
// as cards on the mat. Merge by action identity, never by title or price.
export function encounterOffers(panel: Action[], quick: Action[], fullGrip: (a: Action) => boolean,
  inspecting: boolean, live: number) {
  const all = [...new Set([...quick, ...panel])]
  const full = all.filter(a => a.dynamic === 'auto-pump-and-break' || (!inspecting && fullGrip(a)))
  const covered = new Set(full.map(a => a.card))
  const other = all.filter(a => !full.includes(a) &&
    !(a.fullBreakActivation && covered.has(a.card) && (live === 1 || (!inspecting && a.breakQuote))))
  return { full, other }
}

// Only the Runner can forecast from the grip. The firing instruction
// supplies the condition, and the printed cost is independent of discounts.
export function damageRisk(v: View, remaining: number, oddEnds: boolean) {
  if (!remaining || v.side !== 'runner') return
  const grip = v.runner.hand
  if (remaining > grip.length) return 'flatline'
  if (!oddEnds || !v.run || grip.some(c => !c.id)) return
  const odd = grip.filter(c => (cards[c.id!].cost ?? 0) % 2).length
  if (odd) return odd === grip.length ? 'end' : 'possible'
}

// A target's artwork does not make a basic action or a card pick into
// an ability. Access tools name their source separately from the target.
export function printedAbility(a: Action) {
  return a.kind === 'ability' || a.kind === 'runner-ability' || a.kind === 'dynamic-ability' || a.kind === 'expend'
}

export function abilitySource(v: View, a: Action) {
  if (a.accessSource && a.mode !== 'skip-faceup') return { uid: a.accessUid ?? '', id: a.accessSource }
  if ((printedAbility(a) || a.trigger) && a.id) return { uid: a.card ?? '', id: a.id }
  if (a.kind !== 'choice' || a.cardPick || a.mode === 'done' || a.mode === 'decline' ||
    isDeclineRestMode(a.mode)) return
  // The focus of a reaction can be its target. Early offers, however,
  // belong to the card that asked the pending question.
  const id = a.earlyAnswer ? v.focus?.id : v.reaction?.source ?? v.focus?.id
  if (!id) return
  const source = cards[id]
  const optional = a.answer === true && a.pickPurpose !== 'jackOut'
  // A card can offer one mode without a multi-step effect list. Choosing
  // how to pay an opponent's toll or suffer a subroutine is an answer.
  const mode = a.pickPurpose === 'mode' && (v.effectChoices?.rows.some(r => r.mode === a.mode) ||
    (typeof a.mode === 'string' && source?.type !== 'ice' &&
      (source?.side === v.side || source?.type === 'event' || source?.type === 'operation')))
  if (optional || mode) {
    if (v.focus?.id === id) return v.focus
    // An identity has one physical copy even when its prompt focuses a target.
    if (source?.type === 'identity' && v[source.side].identity.id === id) return v[source.side].identity
    return { uid: '', id }
  }
}
