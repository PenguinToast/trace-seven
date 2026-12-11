import type { Side, View } from '../types.ts'
import {
  choiceValue, registry, sourcePiece, type CardContext, type Decision, type Game,
  type Option, type Piece, type PriorityIntent,
} from './api.ts'
import { offerKey } from './choices.ts'
import { nextIce } from './priority.ts'
import type { ChoiceWindow } from './publicQuestion.ts'
import { joinMessages } from './messages.ts'
import type { Offer } from './effects.ts'
import { publicCard, type Viewer } from './projection.ts'
import { precedesIce, type Stop } from './timing.ts'

export type EarlyQuestion = { source: Piece; unavailable: boolean }

// Only for the current apply(). Even if a prepared play ends the run
// immediately, playback must record an uncommitted answer as a pass.
export const deferredChoices = new WeakSet<Game>()

function queue(g: Game, intent: PriorityIntent) {
  g.priorityIntent = intent
  deferredChoices.add(g)
}

export function commitIntent(g: Game) {
  delete g.priorityIntent
  deferredChoices.delete(g)
}

export function clearIntent(g: Game, window: Stop) {
  if (g.priorityIntent?.window === window) delete g.priorityIntent
}

export function clearIceIntent(g: Game) {
  const window = g.priorityIntent?.window
  if (precedesIce(window)) clearIntent(g, window)
}

export function openMovement(g: Game) {
  g.priorityIntent = { window: 'movement', side: 'runner', state: 'open' }
}

export function queueMovement(g: Game, choice: 'continue' | 'jack-out') {
  queue(g, { window: 'movement', side: 'runner', state: 'queued', choice })
}

export function interruptIntent(g: Game, window: Stop, side: Side, o: Option) {
  const intent = g.priorityIntent
  if (intent?.window !== window) return
  if (intent.side === side) {
    // Movement must keep offering the decision after the Runner acts.
    if (window === 'movement') openMovement(g)
    else delete g.priorityIntent
  } else if (intent.state === 'queued') {
    intent.state = 'interrupted'
    const p = o[sourcePiece] ?? (o.card ? g.activeCards().find(p => p.uid === o.card) : undefined)
    if (intent.window === 'movement') {
      if (publicCard(p)) intent.id = p.id
    } else intent.interruptedBy = p
  }
}

// Ask and pass on one menu. A plain pass still leaves the trigger unanswered.
export function withEarlyQuestion(g: Game, d: Decision, { source: p, unavailable }: EarlyQuestion): Decision {
  const menu = registry[p.id].earlyChoice!.offer({ g, p }, 'preview').open()
  const answers = unavailable ? menu.options.filter(o => o.answer === false) : menu.options
  return { ...menu, phase: d.phase === 'action' ? d.phase : menu.phase,
    window: d.window, priority: d.priority, pause: d.pause, earlyChoice: true, options: [...answers, ...d.options] }
}

function quotedAmount(g: Game, p: Piece) {
  const d = registry[p.id]
  return (d.earlyChoice?.amount ?? d.approachToll)?.(g, p)
}

export function queueEarlyAnswer(g: Game, d: Decision, answer: Option) {
  const source = d.focus!
  const choice = answer[choiceValue]
  if (choice === undefined || !answer.labelMessage) throw Error('Missing early answer')
  const original = { side: d.side, phase: 'choice', focus: source, options: d.options.filter(o => o.kind === 'choice') }
  // The actual approach will set run.ice to this copy. Bind the answer to
  // that ice without advancing the run or revealing the facedown card.
  const run = g.run && precedesIce(d.window)
    ? { ...g.run, ice: nextIce(g) } : g.run
  queue(g, {
    window: (d.window ?? 'response') as ChoiceWindow, state: 'queued', source, side: d.side, choice,
    answer: answer.labelMessage, amount: quotedAmount(g, source), quote: offerKey(run, original),
    // A bare Yes/No needs the original question while the other seat acts.
    ...((answer.labelMessage.key === 'Yes' || answer.labelMessage.key === 'No') && { prompt: d.promptMessage }),
  })
}

// Only the matching card's actual trigger may use the answer. Rebuild
// its menu, including costs, and let the normal rule take the choice.
export function useEarlyAnswer<T>({ g, p }: CardContext, offer: Offer<T>): Offer<T> {
  const intent = g.priorityIntent
  if (intent?.window === 'movement' || intent?.source !== p) return offer
  return {
    ...offer,
    begin() {
      if (intent.state === 'queued') {
        const d = offer.open()
        const i = d.options.findIndex(o => o[choiceValue] === intent.choice)
        if (i !== -1 && quotedAmount(g, p) === intent.amount && offerKey(g.run, d) === intent.quote) {
          commitIntent(g)
          return { value: offer.take(i, d) }
        }
        intent.state = 'interrupted'
      }
      return offer.begin?.()
    },
    take(i, d) {
      delete g.priorityIntent
      return offer.take(i, d)
    },
  }
}

export function intentView(g: Game, d: Decision, viewer: Viewer): Pick<View, 'earlyChoice' | 'movementChoice'> {
  const intent = g.priorityIntent
  if (intent?.side === viewer) {
    if (intent.window === 'movement') {
      const { window, side, ...movementChoice } = intent
      if (intent.state !== 'open' || (d.phase === 'movement' && !d.window)) return { movementChoice }
    } else {
      const { state, source: p, prompt, interruptedBy } = intent
      const answer = prompt && state === 'queued' ? joinMessages([prompt, intent.answer]) : intent.answer
      return { earlyChoice: { state, id: p.id, answer, ...(publicCard(interruptedBy) && { interruptedBy: interruptedBy.id }) } }
    }
  }
  if (d.earlyChoice && viewer === d.side) return { earlyChoice: { state: 'open', id: d.focus!.id } }
  return {}
}
