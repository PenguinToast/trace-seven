import type { Decision, Flow, Run } from './api.ts'
import type { Match } from './match.ts'
import type { ResourceSource } from './resources.ts'
import type { CascadeRow, Side } from '../types.ts'

import { primitive, type Result, type ResultFacts } from './instructions.ts'
import { identity, type Intent, type Outcome, type Choice } from './intents.ts'

// A runtime answer function is never a durable instruction. The same
// request or transaction can be implemented by different code on restore.
export type PendingEffect = { intent: Intent; data: object; ability?: Ability }

// Who is resolving the ability, and what the players knew about its source
// when it began. A cost or operation can change attribution alone.
export type Ability = {
  g: Match
  side?: Side
  source?: ResourceSource
  subroutine?: { row?: CascadeRow; boosts?: Run['boosts']; outerAdded?: true; blocksSpend?: true }
}
type AbilityFlow<A> = Flow<A> & { ability?: Ability }
const exits = new WeakMap<Ability, () => void>()

function enter(ability: Ability) {
  exits.set(ability, ability.g.enterAbility(ability))
}

function leave(ability?: Ability) {
  if (!ability) return
  const exit = exits.get(ability)
  if (!exit) throw Error('Missing active ability')
  exits.delete(ability)
  exit()
}

// The obligation that consumes an ability's outcome owns its lifetime.
// Native execution and restored questions unwind the same scopes, including
// when resolving an ability throws before it reaches its first question.
export function abilityFlow(ability: Ability, resolve: () => Flow): AbilityFlow<void> {
  function* run(): Flow {
    enter(ability)
    try {
      return yield* resolve()
    } finally {
      leave(ability)
    }
  }
  return Object.assign(run(), { ability })
}

// Analysis tools can exercise a single phase with a native iterator.
// Limit only the current call, so abandoning an iterator cannot change the
// next move and no test or analysis cursor ever enters a saved match.
const isolated = new WeakMap<Match, Side>()
export const isolatedSeat = (g: Match) => isolated.get(g)
export function* isolatedPhase(g: Match, side: Side, phase: Flow): Flow {
  let input: number | undefined
  while (true) {
    let step: IteratorResult<Decision, void>
    isolated.set(g, side)
    try {
      step = phase.next(input!)
    } finally {
      isolated.delete(g)
    }
    if (step.done) return
    input = yield step.value
  }
}

type Answer<D, A, T> = (data: D, result: A) => Flow<T>
type Handler<D, A, T> = {
  intent: Outcome
  resolve: Answer<D, A, T>
  validate?: (data: D) => void
  cleanup?: (data: D, aborted: boolean) => void
}
type Question<D> = { intent: Choice; build: (data: D) => Offer<any>; answer: Answer<D, any, any> }
type Selection = { decision: Decision; index: number }
type Rule = Handler<any, any, any> | Question<any>
const rules = new Map<string, Rule>()
const live = new WeakMap<Intent, Rule>()
const pending = new WeakMap<Decision, PendingEffect[]>()

function register<T extends Rule>(entry: T): T {
  const key = identity(entry.intent)
  if (rules.has(key)) throw Error('Duplicate rule declaration ' + key)
  Object.freeze(entry.intent)
  rules.set(key, entry)
  live.set(entry.intent, entry)
  return entry
}

// A named reply, like an inline answer, exists only inside its question.
// It cannot be queued by follow() or encountered in a saved game.
export function reply<D extends object, A, T>(answer: Answer<D, A, T>) { return answer }

export function after<D extends object, A, T>(
  intent: Outcome, resolve: Answer<D, A, T>, cleanup?: (data: D, aborted: boolean) => void,
): Handler<D, A, T> {
  return register({ intent, resolve, cleanup })
}

// Interpret the same operands a save carries. A quoted amount remains
// binding if a later edition of the card changes its printed value.
export function result<const T extends Result>(intent: T) {
  const op = primitive(intent, true)
  if (!op) throw Error('Invalid printed instruction ' + identity(intent))
  return register<Handler<ResultFacts<T>, unknown, void>>(op)
}

// An offer cannot be yielded directly or passed to follow(). It only
// exists while presenting a registered question. Disclosure and automatic
// choices run once at the start, never when reopening an existing decision.
export type Offer<T> = {
  open: () => Decision
  take: (index: number, decision: Decision) => T
  begin?: () => { value: T } | undefined
}

export function offer<T>(open: Offer<T>['open'], take: Offer<T>['take'], begin?: Offer<T>['begin']): Offer<T> {
  return { open, take, begin }
}

const answers = new WeakMap<Decision, Offer<unknown>['take']>()

function present(choice: Offer<unknown>, effects: PendingEffect[]) {
  const decision = choice.open()
  answers.set(decision, choice.take)
  pending.set(decision, effects)
  return decision
}

// One definition owns both the question and its outcome. The only durable
// inputs are the domain facts passed to the returned function.
export function ask<D extends object, T, R>(
  intent: Choice, build: (data: D) => Offer<T>,
  answer: Answer<NoInfer<D>, NoInfer<T>, R>,
): (data: D) => Flow<R> {
  register({ intent, build, answer })
  return function* (data): Flow<R> {
    const choice = build(data)
    const automatic = choice.begin?.()
    if (automatic) return yield* answer(data, automatic.value)
    const decision = present(choice, [{ intent, data }])
    const index = yield decision
    return yield* answer(data, choice.take(index, decision))
  }
}

export function domainQuestion<D extends object, T, S extends boolean = false>(
  intent: Choice, open: (data: D) => Decision,
  reply: Answer<NoInfer<D>, S extends true ? Selection : number, T>, selection?: S,
): (data: D) => Flow<T> {
  return ask(intent, (data: D) => offer(() => open(data), (index, decision) =>
    (selection ? { decision, index } : index) as S extends true ? Selection : number), reply)
}

export function pendingFor(decision: Decision): PendingEffect[] {
  const effects = pending.get(decision)
  if (!effects?.length) throw Error('Missing pending effect')
  return effects
}

// Each caller only retains what must happen after its child resolves. The
// innermost entry is the current question. All later entries consume the
// previous result in order, including any enclosing resource scopes.
export function* follow<D extends object, A, T>(
  child: AbilityFlow<A>, handler: Handler<D, A, T>, data: D,
): Flow<T> {
  let step: IteratorResult<Decision, A>
  let completed = false
  try {
    step = child.next()
    while (!step.done) {
      pendingFor(step.value).push({ intent: handler.intent, data, ability: child.ability })
      step = child.next(yield step.value)
    }
    completed = true
  } finally {
    handler.cleanup?.(data, !completed)
  }
  return yield* handler.resolve(data, step.value)
}

function lookup(intent: Intent): Rule | undefined {
  const cached = live.get(intent)
  if (cached) return cached
  const rule = rules.get(identity(intent)) ?? primitive(intent)
  if (rule) live.set(intent, rule)
  return rule
}

function questionFor(first: PendingEffect) {
  const prompt = first && lookup(first.intent)
  if (!prompt || !('build' in prompt)) throw Error('Unknown pending question')
  return prompt
}

function handlerFor(effect: PendingEffect) {
  const handler = lookup(effect.intent)
  if (!handler || !('resolve' in handler)) throw Error('Unknown pending effect ' + identity(effect.intent))
  return handler
}

// Check the whole chain before opening the question. A valid menu with a
// missing parent effect would otherwise let a player make an unusable move.
export function restoreQuestion(effects: PendingEffect[]): Decision {
  const [first, ...rest] = effects
  const prompt = questionFor(first)
  for (const effect of rest) handlerFor(effect).validate?.(effect.data)
  for (const entry of rest.reverse()) if (entry.ability) enter(entry.ability)
  return present(prompt.build(first.data), effects)
}

// Both live and cold games answer the offered question directly. Keep no
// iterator between inputs. When a handler asks another question, its new
// effects take precedence over outstanding work from the original decision.
export function answerQuestion(decision: Decision, index: number): IteratorResult<Decision, void> {
  const effects = pendingFor(decision)
  const [first] = effects
  let next = 1
  try {
    const result = answers.get(decision)!(index, decision)
    let step = questionFor(first).answer(first.data, result).next()
    while (true) {
      if (!step.done) {
        pendingFor(step.value).push(...effects.slice(next))
        return step
      }
      if (next === effects.length) break
      const entry = effects[next++]
      const handler = handlerFor(entry)
      leave(entry.ability)
      handler.cleanup?.(entry.data, false)
      step = handler.resolve(entry.data, step.value).next()
    }
  } catch (error) {
    // A terminal result can unwind nested payments, control and access.
    for (const entry of effects.slice(next)) {
      leave(entry.ability)
      handlerFor(entry).cleanup?.(entry.data, true)
    }
    throw error
  }
  return { done: true, value: undefined }
}

// A rule can skip an optional cost and continue with the same next stage.
export function resolved(): Flow
export function resolved<T>(value: T): Flow<T>
export function* resolved<T>(value?: T): Flow<T | undefined> { return value }

// Audit the complete catalog, including declarations made by shared card builders.
export function declaredIntents() {
  return [...rules.values()].map(rule => rule.intent)
}
