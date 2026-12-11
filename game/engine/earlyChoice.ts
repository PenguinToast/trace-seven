import type { View } from '../types.ts'
import { choiceValue, registry, sourcePiece, type CardContext, type Decision, type Game, type Option } from './api.ts'
import { offerKey } from './choices.ts'
import type { Offer } from './effects.ts'
import { publicCard, type Viewer } from './projection.ts'

// Only for the current apply(). Even if a prepared play ends the run
// immediately, playback must record an uncommitted answer as a pass.
export const deferredChoices = new WeakSet<Game>()

export function interruptionSource(g: Game, o: Option) {
  return o[sourcePiece] ?? (o.card ? g.activeCards().find(p => p.uid === o.card) : undefined)
}

export function queueEarlyAnswer(g: Game, d: Decision, answer: Option) {
  const source = d.focus!
  const choice = answer[choiceValue]
  if (typeof choice !== 'string') throw Error('Missing approach answer')
  const original = { side: d.side, phase: 'choice', focus: source, options: d.options.filter(o => o.kind === 'choice') }
  const toll = registry[source.id].approachToll?.(g, source)
  g.run!.earlyChoice = { toll, state: 'queued', source, side: d.side, choice, quote: offerKey(g.run, original) }
  deferredChoices.add(g)
}

// Only the matching card's actual trigger may use the answer. Rebuild
// its menu, including costs, and let the normal rule take the choice.
export function useEarlyAnswer<T>({ g, p }: CardContext, offer: Offer<T>): Offer<T> {
  const r = g.run
  const intent = r?.earlyChoice
  if (!r || intent?.source !== p) return offer
  return {
    ...offer,
    begin() {
      if (intent.state === 'queued') {
        const d = offer.open()
        const i = d.options.findIndex(o => o[choiceValue] === intent.choice)
        if (i !== -1 && registry[p.id].approachToll?.(g, p) === intent.toll && offerKey(r, d) === intent.quote) {
          delete r.earlyChoice
          deferredChoices.delete(g)
          return { value: offer.take(i, d) }
        }
        intent.state = 'interrupted'
      }
      return offer.begin?.()
    },
    take(i, d) {
      delete r.earlyChoice
      return offer.take(i, d)
    },
  }
}

export function earlyChoiceView(g: Game, d: Decision, viewer: Viewer): View['earlyChoice'] {
  const intent = g.run?.earlyChoice
  if (intent?.side === viewer) {
    const { state, source: p, choice, interruptedBy } = intent
    const menu = registry[p.id].earlyChoice!({ g, p, toll: intent.toll }, 'all').open()
    const answer = menu.options.find(o => o[choiceValue] === choice)?.labelMessage
    if (answer) return { state, id: p.id, answer, ...(publicCard(interruptedBy) && { interruptedBy: interruptedBy.id }) }
  }
  if (d.earlyChoice && viewer === d.side) return { state: 'open', id: d.focus!.id }
}
