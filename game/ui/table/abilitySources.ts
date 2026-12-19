import { isDeclineRestMode } from '../../engine/gameplayMessages.ts'
import { cards } from '../../catalog.ts'
import type { Action, Face, View } from '../../types.ts'

// Share inspection only for several offers from one known physical copy.
export function sharedAbilitySource(faces: (Face | undefined)[]) {
  const first = faces[0]
  if (faces.length < 2 || !first?.id || !first.uid) return
  return faces.every(f => f?.uid === first.uid && f.id === first.id) ? first : undefined
}

// A target's artwork does not make a basic action or a card pick into
// an ability. Access tools name their source separately from the target.
export function printedAbility(a: Action) {
  return a.kind === 'ability' || a.kind === 'runner-ability' || a.kind === 'dynamic-ability' || a.kind === 'expend'
}

// Only the question owns the source. Both answers can carry consequences,
// and a decline can come first or be the only legal early answer.
function questionSource(v: View, answers: Action[]): Face | undefined {
  if (!answers.length) return
  const id = answers[0].earlyAnswer ? v.focus?.id : v.reaction?.source ?? v.focus?.id
  if (!id) return
  const source = cards[id]
  const choices = answers.filter(a => !isDeclineRestMode(a.mode))
  if (!choices.length || !choices.every(a => a.earlyAnswer === choices[0].earlyAnswer)) return
  const binary = choices.every(a => typeof a.answer === 'boolean' && a.pickPurpose !== 'jackOut')
  // Amount pickers and ice tolls belong to the decision. Only a card's
  // own mode menu (including its decline) represents card activations.
  const modes = choices.every(a => a.pickPurpose === 'mode') &&
    (v.effectChoices || (choices.every(a => typeof a.mode === 'string') &&
      source?.type !== 'ice' && (source?.side === v.side || source?.type === 'event' || source?.type === 'operation')))
  if (!binary && !modes) return
  if (v.focus?.id === id) return v.focus
  if (source?.type === 'identity' && v[source.side].identity.id === id) return v[source.side].identity
  return { uid: '', id }
}

// Select the renderer for peer answers together. Never borrow a prompt's
// source for another paid action, a target, a priority pass or completion.
export function panelAbilitySources(v: View, actions: Action[]) {
  const sources = new Map<Action, Face>()
  const answers: Action[] = []
  for (const a of actions) {
    if (a.accessSource && a.mode !== 'skip-faceup') {
      sources.set(a, { uid: a.accessUid ?? '', id: a.accessSource })
    } else if (printedAbility(a) || a.trigger) {
      // An agenda expended from HQ carries only its copy handle. Resolve
      // it from this seat's visible hand, never the other player's cards.
      const id = a.id ?? v[v.side].hand.find(f => f.uid === a.card)?.id
      if (id) sources.set(a, { uid: a.card ?? '', id })
    } else if (a.kind === 'choice' && !a.trigger && !a.access && !a.cardPick && a.subIndex == null &&
      a.mode !== 'done' && !a.defaultDecline && a.mode !== 'skip-faceup') {
      answers.push(a)
    }
  }
  const face = questionSource(v, answers)
  if (face) for (const a of answers) {
    if (!isDeclineRestMode(a.mode) || a.id === face.id) sources.set(a, face)
  }
  return sources
}

// A literal yes/no question fits on one line in every language. Authored
// alternatives such as losing clicks or taking damage need full rows.
export function simpleConfirmation(actions: Action[]) {
  return actions.length === 2 && actions[0].answer !== actions[1].answer &&
    actions.every(a => typeof a.answer === 'boolean' && a.labelMessage?.key === (a.answer ? 'Yes' : 'No'))
}
