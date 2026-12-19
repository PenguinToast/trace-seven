import type { Side, View } from '../types.ts'
import {
  choiceValue, registry, sourcePiece, type CardContext, type Decision, type Game,
  type Option, type Piece, type PriorityIntent,
} from './api.ts'
import { offerKey } from './choices.ts'
import { nextIce } from './priority.ts'
import { joinMessages } from './messages.ts'
import type { Offer } from './effects.ts'
import { publicCard, type Viewer } from './projection.ts'
import { nextEvents, precedesIce, type ChoiceWindow, type NextEvent, type Stop } from './timing.ts'

export type EarlyQuestion = { source: Piece; unavailable: boolean; event?: NextEvent }

// Before v5 only one question on a card could be queued.
export function legacyEvent(p: Piece, window: ChoiceWindow) {
  const event = nextEvents[window].find(e => registry[p.id].questions?.[e])
  if (!event) throw Error('Missing saved trigger')
  return event
}

// Only for the current apply(). Even if a prepared play ends the run
// immediately, playback must record an uncommitted answer as a pass.
export const deferredChoices = new WeakSet<Game>()

// Finished puzzle walkthroughs can show a solver answer once it actually
// resolved. Clearing an intent on interruption or redirection is not a commit.
const committed = new WeakSet<PriorityIntent>()
export const wasCommitted = (intent: PriorityIntent) => committed.has(intent)

function queue(g: Game, intent: PriorityIntent) {
  g.priorityIntent = intent
  deferredChoices.add(g)
}

export function commitIntent(g: Game) {
  if (g.priorityIntent?.state === 'queued') committed.add(g.priorityIntent)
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
export function withEarlyQuestion(g: Game, d: Decision, trigger: EarlyQuestion): Decision {
  const { source: p, unavailable, event = legacyEvent(p, (d.window ?? 'response') as ChoiceWindow) } = trigger
  const menu = registry[p.id].questions![event]!.offer({ g, p }, 'preview').open()
  const answers = unavailable ? menu.options.filter(o => o.answer === false) : menu.options
  for (const o of answers) o.earlyAnswer = true
  return { ...menu, focus: p, phase: d.phase === 'action' ? d.phase : menu.phase,
    window: d.window, cardWindow: d.cardWindow, priority: d.priority, pause: d.pause, earlyChoice: event, options: [...answers, ...d.options] }
}

function quotedAmount(g: Game, p: Piece, event: NextEvent) {
  const d = registry[p.id]
  return (d.questions?.[event]?.amount ?? (event === 'approachServer' ? d.approachToll : undefined))?.(g, p)
}

// Target selections use the physical copy, never its title or list index.
const answerValue = (o: Option) => o.kind === 'select' ? o.card : o[choiceValue]

export function queueEarlyAnswer(g: Game, d: Decision, answer: Option) {
  const source = d.focus!, event = d.earlyChoice!
  const choice = answerValue(answer)
  if (choice === undefined || !answer.labelMessage) throw Error('Missing early answer')
  const original = { side: d.side, phase: 'choice', focus: source, options: d.options.filter(o => o.earlyAnswer) }
  // The actual approach will set run.ice to this copy. Bind the answer to
  // that ice without advancing the run or revealing the facedown card.
  const run = g.run && precedesIce(d.window)
    ? { ...g.run, ice: nextIce(g) } : g.run
  // Keep the original slot in the private notice even if a response
  // moves the card. A title alone can't distinguish identical ice.
  const slot = answer.kind === 'select' && answer.id && g.installed('corp').find(p => p.uid === answer.card)
  queue(g, {
    window: (d.window ?? 'response') as ChoiceWindow, state: 'queued', source, side: d.side, choice,
    event, key: registry[source.id].questions![event]!.key,
    answer: slot ? joinMessages([answer.labelMessage, g.hiddenMessage(slot)]) : answer.labelMessage,
    amount: quotedAmount(g, source, event), quote: offerKey(run, original, g.legacyChoices),
    // A bare Yes/No needs the original question while the other seat acts.
    ...((answer.labelMessage.key === 'Yes' || answer.labelMessage.key === 'No') && { prompt: d.promptMessage }),
  })
}

// Only the matching card's actual trigger may use the answer. Rebuild
// its menu, including costs, and let the normal rule take the choice.
export function useEarlyAnswer<T>({ g, p }: CardContext, key: string, offer: Offer<T>): Offer<T> {
  const intent = g.priorityIntent
  if (intent?.window === 'movement' || intent?.source !== p) return offer
  const { event } = intent
  if (g.resolving?.activeCard !== p || g.resolving.event !== event) return offer
  return {
    ...offer,
    begin() {
      if (intent.state === 'queued') {
        const d = offer.open()
        const i = d.options.findIndex(o => answerValue(o) === intent.choice)
        const quoted = d.focus ? d : { ...d, focus: p }
        if (intent.key === key && i !== -1 &&
            quotedAmount(g, p, event) === intent.amount && offerKey(g.run, quoted, g.legacyChoices) === intent.quote) {
          commitIntent(g)
          return { value: offer.take(i, d) }
        }
        intent.state = 'interrupted'
        intent.changed = true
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
      return { earlyChoice: { state, id: p.id, answer, ...(intent.changed && { changed: true }),
        ...(publicCard(interruptedBy) && { interruptedBy: interruptedBy.id }) } }
    }
  }
  if (d.earlyChoice && viewer === d.side) return { earlyChoice: { state: 'open', id: d.focus!.id } }
  return {}
}
