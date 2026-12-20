import { baseDesign } from '../reboot.ts'
import type { Interruption } from './interruption.ts'
import type { Decision, Flow, Option, Run, Piece, RezPayment } from './api.ts'
import type { Match } from './match.ts'
import type { ResourceSource } from './resources.ts'
import type { CascadeRow, Side } from '../types.ts'

import { decisionKind, selectionKey, type Choice } from './decisionIdentity.ts'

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

// A transaction owns its commitments. Its direct child may record a fact
// before reactions start. A nested trigger can never commit to its grandparent.
export type Settlement =
  | { kind: 'installed'; card: Piece }
  | { kind: 'trashed' | 'damage' | 'ordered' | 'drawn'; cards: Piece[] }
  | { kind: 'rez-quote'; cost: number; discount?: { payment: RezPayment; amount: number } }
  | { kind: 'rez-extra'; payment: RezPayment }
  | { kind: 'advance-payer'; payer: Piece | 'pool' }
  | { kind: 'combined-window' }

export type Owner = { mechanic: string } | { card: string }
export type Activity = { owner: Owner; state: object; control?: Ability }
export type Position = { choice: Choice; selection: object; active: Activity[] }
// Return facts implied by the interruption to omit them from storage.
// In memory the same facts are checked against the actual transaction.
type Boundary<S extends object> = (child: Interruption, state: NoInfer<S>) => boolean | object
// When a printed ability always owns an operation, the same predicate
// also rejects that operation directly under its controller (lost owner).
type Owned = (child: Interruption) => boolean | object
type Domain<S extends object, R> = {
  owns?: Owned
  allows: Boundary<S>
  settle: (state: S) => Flow<R>
  close?: (state: S, aborted: boolean) => void
  record?: (state: S, event: Settlement) => void
}
type Question<D> = {
  build: (data: D) => Offer<any>
  answer: (data: D, answer: any) => Flow<unknown>
}
type Selection = { decision: Decision; index: number }
const mechanics = new Map<string, Domain<any, unknown>>()
const prints = new Map<string, Domain<any, unknown>>()
const questions = new Map<string, Question<any>>()
const positions = new WeakMap<Decision, Position>()
const choices: Choice[] = []

function domain(owner: Owner) {
  const rule = 'card' in owner ? prints.get(owner.card) : mechanics.get(owner.mechanic)
  if (!rule) throw Error('Unsupported active game rule')
  return rule
}

export function checkInterruption(child: Interruption, loading: boolean) {
  const { owner, state } = child.parent
  const implied = domain(owner).allows(child, state)
  const name = 'card' in owner ? owner.card : owner.mechanic
  if (!implied) throw Error('Invalid ' + name + ' progress at interruption')
  if (implied === true) return []
  const fields = Object.keys(implied)
  for (const field of fields) {
    if (loading ? Object.hasOwn(state, field) : Reflect.get(state, field) !== Reflect.get(implied, field))
      throw Error('Invalid ' + name + ' progress at interruption')
    if (loading) Reflect.set(state, field, Reflect.get(implied, field))
  }
  return fields
}

// Only synchronous execution has a current owner. Suspended generators
// and their locals are never required to answer the next decision.
let active: Activity[] = []
let settling: Activity | undefined
export function currentActivity() { return active.at(-1) }
export function settlingActivity() { return settling }

function advance<R>(owners: Activity[], flow: Flow<R>, input?: number, outcome?: Activity) {
  const previous = active, prior = settling
  active = owners
  settling = outcome
  try { return flow.next(input!) }
  finally { active = previous; settling = prior }
}

// The direct outcome of a paid action can be separated from its payment
// by nested effects. A child has its own scope, including after a restore.
function* outcome<R>(activity: Activity, flow: Flow<R>): Flow<R> {
  let step = advance(active, flow, undefined, activity)
  while (!step.done) step = advance(active, flow, yield step.value, activity)
  return step.value
}

export function publish(event: Settlement) {
  const current = active.at(-1)
  if (current) domain(current.owner).record?.(current.state, event)
}

export function publishRez<T extends RezPayment>(payment: T): T {
  publish({ kind: 'rez-extra', payment })
  return payment
}

type Close<S> = (state: S, aborted: boolean) => void
type RecordEvent<S> = (state: S, event: Settlement) => void
function register<S extends object, R>(
  owner: Owner, settle: (state: S) => Flow<R>, allows: Boundary<S>, close?: Close<S>, record?: RecordEvent<S>, owns?: Owned,
) {
  const [map, id] = 'card' in owner ? [prints, owner.card] : [mechanics, owner.mechanic]
  if (map.has(id)) throw Error('Duplicate domain rule: ' + id)
  map.set(id, { allows, settle, close, record, owns })
  return {
    *resolve(state: S, child: AbilityFlow<unknown>): Flow<R> {
      const owners = [...active, { owner, state, control: child.ability }]
      let completed = false
      try {
        let step = advance(owners, child)
        while (!step.done) step = advance(owners, child, yield step.value)
        completed = true
      } finally {
        close?.(state, !completed)
      }
      return yield* outcome(owners.at(-1)!, settle(state))
    },
  }
}

export function mechanic<S extends object, R>(
  name: string, settle: (state: S) => Flow<R>, allows: Boundary<S>, close?: Close<S>, record?: RecordEvent<S>,
) { return register({ mechanic: name }, settle, allows, close, record) }

export function cardRule<S extends object, R>(
  card: string, settle: (state: S) => Flow<R>, boundary: Boundary<S> | { owns: Owned; allows?: Boundary<S> },
  close?: Close<S>, record?: RecordEvent<S>,
) {
  if (typeof boundary === 'function') return register({ card }, settle, boundary, close, record)
  return register({ card }, settle, boundary.allows ?? boundary.owns, close, record, boundary.owns)
}

export function requiresProgress(print: string, child: Interruption) {
  return !!(prints.get(print) ?? prints.get(baseDesign(print)))?.owns?.(child)
}

type Answer<D, A, T> = (data: D, result: A) => Flow<T>
export function reply<D extends object, A, T>(answer: Answer<D, A, T>) { return answer }

export type Offer<T> = {
  open: () => Decision
  take: (index: number, decision: Decision) => T
  begin?: () => { value: T } | undefined
}

export function offer<T>(open: Offer<T>['open'], take: Offer<T>['take'], begin?: Offer<T>['begin']): Offer<T> {
  return { open, take, begin }
}

const answers = new WeakMap<Decision, Offer<unknown>['take']>()
function present(choice: Offer<unknown>, position: Position) {
  const decision = choice.open()
  answers.set(decision, choice.take)
  positions.set(decision, position)
  return decision
}

export function ask<D extends object, T, R>(
  definition: Choice, build: (data: D) => Offer<T>,
  answer: Answer<NoInfer<D>, NoInfer<T>, R>,
): (data: D) => Flow<R> {
  const choice = decisionKind(definition)
  const key = selectionKey(choice)
  if (questions.has(key)) throw Error('Duplicate choice ' + key)
  questions.set(key, { build, answer })
  choices.push(choice)
  return function* (data): Flow<R> {
    const offer = build(data)
    const automatic = offer.begin?.()
    if (automatic) return yield* answer(data, automatic.value)
    const decision = present(offer, { choice, selection: data, active })
    const index = yield decision
    return yield* answer(data, offer.take(index, decision))
  }
}

export function domainQuestion<D extends object, T, S extends boolean = false>(
  intent: Choice, open: (data: D) => Decision,
  reply: Answer<NoInfer<D>, S extends true ? Selection : Option, T>, selection?: S,
): (data: D) => Flow<T> {
  return ask(intent, (data: D) => offer(() => open(data), (index, decision) =>
    (selection ? { decision, index } : decision.options[index]) as S extends true ? Selection : Option), reply)
}

export function positionAt(decision: Decision): Position {
  const position = positions.get(decision)
  if (!position) throw Error('Missing decision state')
  return position
}

function question(choice: Choice) {
  const rule = questions.get(selectionKey(choice))
  if (!rule) throw Error('Unsupported game decision')
  return rule
}

// Rebuild the offer alone when its active abilities are already entered.
export function reprojectDecision(position: Position) {
  return present(question(position.choice).build(position.selection), position)
}

export function projectDecision(position: Position) {
  for (const { owner, control } of position.active) {
    domain(owner)
    if (control) enter(control)
  }
  return reprojectDecision(position)
}

export function settleActivity(activity: Activity): Flow<unknown> {
  return outcome(activity, domain(activity.owner).settle(activity.state))
}

// Settle one active game entity at a time. A new decision retains only
// entities that are still active. No return value crosses a decision boundary.
export function answerQuestion(decision: Decision, index: number): IteratorResult<Decision, void> {
  const { active, choice, selection } = positionAt(decision)
  let owners = active
  try {
    const value = answers.get(decision)!(index, decision)
    let play = question(choice).answer(selection, value)
    while (true) {
      const step = advance(owners, play)
      if (!step.done) return step
      const parent = owners.at(-1)
      if (!parent) return { done: true, value: undefined }
      owners = owners.slice(0, -1)
      if (parent.control) leave(parent.control)
      domain(parent.owner).close?.(parent.state, false)
      play = settleActivity(parent)
    }
  } catch (error) {
    for (let i = owners.length - 1; i >= 0; i--) {
      const entity = owners[i]
      if (entity.control) leave(entity.control)
      domain(entity.owner).close?.(entity.state, true)
    }
    throw error
  }
}

export function resolved(): Flow
export function resolved<T>(value: T): Flow<T>
export function* resolved<T>(value?: T): Flow<T | undefined> { return value }

export function catalog() {
  return { choices, mechanics: [...mechanics.keys()], cards: [...prints.keys()] }
}
