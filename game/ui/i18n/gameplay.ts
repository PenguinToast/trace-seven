import { cards } from '../../catalog.ts'
import {
  choiceText, gainedTypes, iceKinds, lycianSets, pumpCounters, stealthChanges, strengthText, trashTypes,
  type ChoiceMessage,
} from '../../engine/gameplayMessages.ts'
import type { Translate } from './messages.ts'

// Decisions saved to existing tapes, plus condensed board badges, have
// only their canonical labels. Generate that vocabulary from the same
// domains as the engine. No substring or translated-text matching.
const choices = new Map<string, ChoiceMessage>()
const subtypeLists = new Map<string, readonly string[]>()
const gains = new Map<string, (t: Translate) => string>()
function register(message: ChoiceMessage) {
  choices.set(choiceText(message), message)
}
for (const type of iceKinds) {
  register({ kind: 'iceType', type, present: false })
  register({ kind: 'iceType', type, present: true })
  gains.set(gainedTypes('{card}', [type], true), t => gainedTypes('{card}', [type], true, t))
}
for (const types of lycianSets) {
  register({ kind: 'iceTypes', types })
  subtypeLists.set(types.join(', '), types)
  gains.set(gainedTypes('{card}', types, false), t => gainedTypes('{card}', types, false, t))
}
for (const change of stealthChanges) register({ kind: 'stealth', change })
for (const type of pumpCounters) register({ kind: 'counterPump', type })
for (const type of trashTypes) register({ kind: 'noTarget', type })

// A placement can refer only to another card in HQ. Lampades uses the
// printed cost of an accessed card, including zero.
const costs = new Set<number>()
for (const card of Object.values(cards)) {
  if (card.side !== 'corp') continue
  for (const bottom of [true, false]) register({ kind: 'placement', bottom, card: card.title })
  if (card.cost !== null) costs.add(card.cost)
}
for (const cost of costs)
  for (const compact of [true, false]) register({ kind: 'lampades', cost, compact })

export const recordedChoice = (label: string) => choices.get(label)

// A menu may put the choice between a source and an explanation. Resolve
// it before a generic capture treats the list as an opaque card name.
export function gameplayFragment(label: string, t: Translate) {
  const choice = recordedChoice(label)
  if (choice) return choiceText(choice, t)
  return subtypeLists.get(label)?.map(type => t(type)).join(', ')
}

// Reuse the same choice wording for receipts while preserving the amount
// and the existing public links as separate slots for the log renderer.
export function gameplayClause(template: string, t: Translate) {
  const gain = gains.get(template)
  if (gain) return gain(t)
  const payment = /^Spend (\{(?:counter|credits)\}) for ([+−]\{n\}) strength$/.exec(template)
  if (payment) return strengthText(payment[1], payment[2], t)
}
