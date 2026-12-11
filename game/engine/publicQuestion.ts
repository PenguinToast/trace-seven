import { optionalWhen, type CardContext, type Definition, type Effect, type Flow, type Game, type Piece, type OrderHint } from './api.ts'
import type { Choice } from './decisionIdentity.ts'
import { ask, type Offer } from './effects.ts'
import { useEarlyAnswer } from './earlyChoice.ts'

export const nextEvents = {
  initiation: ['approachIce'],
  inward: ['approachIce'],
  'approach-server': ['beforeApproach', 'approachServer'],
  'start-window': ['turnStart'],
  'end-window': ['turnEnd'],
  response: ['actionEnd'],
} as const

export type ChoiceWindow = keyof typeof nextEvents
type NextEvent = (typeof nextEvents)[ChoiceWindow][number]
type Condition = NonNullable<Definition['when']>[string]
type Build<D, T> = (data: D, mode?: 'preview') => Offer<T> & { unavailable?: boolean }
type Preview<T> = {
  offer: Build<CardContext, T>
  canAsk?: Condition
  amount?: (g: Game, p: Piece) => number
}
// Derived during registration. Card authors only declare the actual effect.
export type RegisteredDefinition = Definition & { earlyChoice?: Preview<unknown> & { event: NextEvent } }
const publicConditions = new WeakSet<Condition>()
const questions = new WeakMap<Effect, Preview<unknown>>()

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

function trigger<D extends CardContext, T>(question: (data: D) => Flow, rule: Trigger<D, T>): Effect {
  const { offer, canAsk, order, amount } = rule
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
  questions.set(effect, { offer, canAsk, amount })
  return effect
}

// The offer and guards use public facts and remain valid across the event
// boundary (including turn-start refills). Effects run only at the trigger.
export function publicQuestion<T, D extends CardContext = CardContext>(id: Choice, rule: Trigger<D, T> & {
  resolve: (data: NoInfer<D>, answer: NoInfer<T>) => Flow
}): Effect {
  const question = ask(id, (data: D) => useEarlyAnswer(data, rule.offer(data)), rule.resolve)
  return trigger(question, rule)
}

// A repeating menu has one saved choice identity. Only its first step
// starts a trigger. Later steps use the same question with accumulated facts.
export function repeatedQuestion<D extends CardContext, T>(
  id: Choice, build: Build<D, T>, resolve: (data: NoInfer<D>, answer: NoInfer<T>) => Flow,
) {
  const question = ask(id, (data: D) => useEarlyAnswer(data, build(data)), resolve)
  return Object.assign(question, {
    first(data: (g: Game, p: Piece) => D, amount: Preview<T>['amount']) {
      return trigger(question, { data, amount, offer: ({ g, p }, mode) => build(data(g, p), mode) })
    },
  })
}

const events = new Set(Object.values(nextEvents).flat())

// Compile to the existing timing metadata once, without executing card code.
export function inferQuestion(definition: Definition): RegisteredDefinition {
  let earlyChoice: RegisteredDefinition['earlyChoice']
  for (const event of events) {
    const effect = definition.on?.[event]
    const question = effect && questions.get(effect)
    const when = definition.when?.[event]
    if (!question || (when && !publicConditions.has(when))) continue
    // Existing saved intents identify one question per source.
    if (earlyChoice) return definition
    earlyChoice = { event, ...question }
  }
  return earlyChoice ? { ...definition, earlyChoice } : definition
}
