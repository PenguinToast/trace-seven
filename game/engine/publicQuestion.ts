import { optionalWhen, type CardContext, type Definition, type Effect, type Flow, type Game, type Piece, type OrderHint } from './api.ts'
import { selectionKey, type Choice } from './decisionIdentity.ts'
import { ask, type Offer } from './effects.ts'
import { useEarlyAnswer } from './earlyChoice.ts'
import { nextEvents, type NextEvent } from './timing.ts'

type Condition = NonNullable<Definition['when']>[string]
type Build<D, T> = (data: D, mode?: 'preview') => Offer<T> & { unavailable?: boolean }
type Preview<T> = {
  offer: Build<CardContext, T>
  canAsk?: Condition
  amount?: (g: Game, p: Piece) => number
  // Target eligibility depends only on public facts, even for facedown slots.
  publicTargets?: true
}
// Derived during registration. Card authors only declare the actual effect.
export type RegisteredQuestion = Preview<unknown> & { key: string }
export type RegisteredDefinition = Definition & { questions?: Partial<Record<NextEvent, RegisteredQuestion>> }
const publicConditions = new WeakSet<Condition>()
const questions = new WeakMap<Effect, RegisteredQuestion>()

// This test uses public facts and is valid before the event is counted.
export function publicCondition<T extends Condition>(test: T): T {
  publicConditions.add(test)
  return test
}

type Trigger<D, T> = Preview<T> & {
  data?: (g: Game, p: Piece, target?: Piece) => D
  optionalWhen?: Condition
  otherwise?: Effect
  order?: OrderHint
}

function trigger<D extends CardContext, T>(key: string, question: (data: D) => Flow, rule: Trigger<D, T>): Effect {
  const { offer, canAsk, order, amount, publicTargets } = rule
  const run: Effect = function* (g, p, target) {
    if (canAsk?.(g, p, target) === false) {
      if (rule.otherwise) yield* rule.otherwise(g, p, target)
      return
    }
    const data = rule.data ? rule.data(g, p, target) : { g, p } as D
    if (rule.otherwise && offer(data).unavailable) return yield* rule.otherwise(g, p, target)
    return yield* question(data)
  }
  run.order = order
  const effect = rule.optionalWhen ? optionalWhen(rule.optionalWhen, run) : run
  // Wrappers can run other instructions first. Only the exact effect qualifies.
  questions.set(effect, { key, offer, canAsk, amount, publicTargets })
  return effect
}

// The offer and guards use public facts and remain valid across the event
// boundary (including turn-start refills). Effects run only at the trigger.
export function publicQuestion<T, D extends CardContext = CardContext>(id: Choice, rule: Trigger<D, T> & {
  resolve: (data: NoInfer<D>, answer: NoInfer<T>) => Flow
}): Effect {
  const key = selectionKey(id)
  const question = ask(id, (data: D) => useEarlyAnswer(data, key, rule.offer(data)), rule.resolve)
  return trigger(key, question, rule)
}

// Only the occurrence belongs in "when". A sibling reaction can enable or
// disable the Yes answer before this question resolves. No early preview.
export function optionalQuestion<D extends CardContext = CardContext>(id: Choice, rule: {
  data?: (g: Game, p: Piece, target?: Piece) => D
  ready: (data: D) => boolean
  offer: (data: D) => Offer<boolean>
  resolve: (data: D, yes: boolean) => Flow
}): Effect {
  const data = rule.data ?? ((g: Game, p: Piece) => ({ g, p }) as D)
  const question = ask<D, boolean, void>(id, d => {
    const offer = rule.offer(d)
    if (rule.ready(d)) return offer
    // Older saves can already be inside the question. Reprojection skips
    // the trigger guard. Preserve No and any grouped decline, with their keys.
    return { ...offer, open() {
      const menu = offer.open()
      return { ...menu, options: menu.options.filter(o => o.answer !== true) }
    } }
  }, rule.resolve)
  return optionalWhen(
    (g, p, t) => rule.ready(data(g, p, t)),
    (g, p, t) => question(data(g, p, t)),
  )
}

// A repeating menu has one saved choice identity. Only its first step
// starts a trigger. Later steps use the same question with accumulated facts.
export function repeatedQuestion<D extends CardContext, T>(
  id: Choice, build: Build<D, T>, resolve: (data: NoInfer<D>, answer: NoInfer<T>) => Flow,
) {
  const key = selectionKey(id)
  const question = ask(id, (data: D) => useEarlyAnswer(data, key, build(data)), resolve)
  return Object.assign(question, {
    first(data: (g: Game, p: Piece) => D, amount: Preview<T>['amount']) {
      return trigger(key, question, { data, amount, offer: ({ g, p }, mode) => build(data(g, p), mode) })
    },
  })
}

const events = new Set(Object.values(nextEvents).flat())

// Compile to the existing timing metadata once, without executing card code.
export function inferQuestion(definition: Definition): RegisteredDefinition {
  let registered: RegisteredDefinition['questions']
  for (const event of events) {
    const effect = definition.on?.[event]
    const question = effect && questions.get(effect)
    const when = definition.when?.[event]
    if (!question || (when && !publicConditions.has(when))) continue
    registered ??= {}
    registered[event] = question
  }
  return registered ? { ...definition, questions: registered } : definition
}
