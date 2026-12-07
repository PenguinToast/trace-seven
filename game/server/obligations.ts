import type { PendingEffect } from '../engine/effects.ts'
import type { Activity, Choice, Instruction } from '../engine/intents.ts'
import { activeTrigger, resumeTrigger } from '../engine/reactions.ts'
import type { Stop } from '../engine/timing.ts'
import type { Match } from '../engine.ts'

type Facts = Record<string, unknown>
type Operands = { facts?: Facts; by?: Facts }
type Due = { effects?: (Instruction & Operands)[]; during?: Situation }
type Transaction = Exclude<Activity, { trigger: true } | { isolated: true } | { window: Stop }>
type Situation = Due & (
  | { trigger: Facts; occurrence?: Facts }
  | (Transaction & Operands & { origin?: Facts })
)
export type ResolutionState = Due & {
  choice: Choice
  facts?: Facts
  origin?: Facts
}

// A priority holder, the number of passes, and the timing point are one
// window. The two routes towards a server have the same completion rule.
function windowOf(data: object) {
  const state = 'state' in data ? data.state : data
  const { window } = state as { window: Stop }
  return window === 'approach-server' ? 'inward' : window
}

// The current decision and each interrupted transaction own the remaining
// printed instructions in resolution order. There is no instruction for
// returning to a window, ending a trigger or finishing a successful run.
export function saveResolution(game: Match, encode: (value: object) => Facts): ResolutionState {
  function facts(data: object) {
    const row = encode(data)
    if ('g' in data && data.g === game) delete row.g
    return row
  }
  function operands({ data, ability }: PendingEffect): Operands {
    return {
      facts: facts(data),
      ...(ability && { by: facts(ability) }),
    }
  }
  const [question, ...work] = game.pendingEffects()
  if (!('choose' in question.intent) || question.ability) throw Error('Missing pending decision')
  let i = 0
  function origin(data: object) {
    const parent = work[i]
    if (!parent || !('window' in parent.intent)) return {}
    if (parent.intent.window !== windowOf(data) || parent.ability) throw Error('Mismatched priority window')
    i++
    return { origin: facts(parent.data) }
  }
  const state: ResolutionState = { choice: question.intent, ...operands(question) }
  if (state.choice.choose === 'paid-ability') Object.assign(state, origin(question.data))

  let owner: Due = state
  let current = game.resolving
  while (i < work.length) {
    const entry = work[i++]
    const { intent } = entry
    if ('choose' in intent || 'window' in intent || 'isolated' in intent)
      throw Error('Invalid pending transaction')
    if ('do' in intent) {
      owner.effects ??= []
      owner.effects.push({ ...intent, ...operands(entry) })
      continue
    }
    const parent = work[i]
    if ('trigger' in intent) {
      if (!current) throw Error('Missing trigger')
      const trigger = facts(activeTrigger(current, entry))
      const occurrence = parent && 'event' in parent.intent && parent.intent.event === current.event && !parent.ability
        ? facts(work[i++].data) : undefined
      owner.during = { trigger, ...(occurrence && { occurrence }) }
      owner = owner.during
      current = current.parent
      continue
    }
    const transaction: Situation = { ...intent, ...operands(entry) }
    if ('priority' in intent) Object.assign(transaction, origin(entry.data))
    owner = owner.during = transaction
  }
  if (current) throw Error('Missing active ability')
  // The encoder may have assigned an anchor to a previously empty row
  // when another instruction referred to it. Prune only after all links exist.
  for (let item: Due & Operands | undefined = state; item; item = item.during) {
    if (item.facts && !Object.keys(item.facts).length) delete item.facts
    for (const effect of item.effects ?? []) {
      if (effect.facts && !Object.keys(effect.facts).length) delete effect.facts
    }
  }
  return state
}

// Allocate referenced objects before inferring sources or timing points.
// Reading a save never opens a new timing window or rematches an event.
export function loadResolution(game: Match, state: ResolutionState, read: (row: Facts) => any) {
  function facts(row?: Facts) {
    if (!row) return { g: game }
    const value = read(row)
    if (!row.$ref && !row.$piece && !row.$type && !row.$subroutine) value.g = game
    return value
  }
  if (!state?.choice?.choose || Object.keys(state).some(k => !['choice','facts','origin','effects','during'].includes(k)))
    throw Error('Invalid pending decision')
  const waiting = { intent: state.choice, data: facts(state.facts) }
  const entries: (() => PendingEffect)[] = [() => waiting]
  function window(data: object, origin?: Facts) {
    if (!origin) return
    const path = facts(origin)
    entries.push(() => ({ intent: { window: windowOf(data) }, data: path }))
  }
  if (state.origin && state.choice.choose !== 'paid-ability') throw Error('Unexpected window origin')
  window(waiting.data, state.origin)
  function add(intent: Instruction | Transaction, row?: Facts, by?: Facts) {
    const data = facts(row), ability = by && facts(by)
    entries.push(() => ({ intent, data, ability }))
    return data
  }
  function restore(owner: Due) {
    for (const { facts, by, ...effect } of owner.effects ?? []) {
      if (!effect.do) throw Error('Missing card instruction')
      add(effect, facts, by)
    }
    if (!owner.during) return
    const { during, effects, ...activity } = owner.during
    if ('trigger' in activity) {
      if (Object.keys(activity).some(k => k !== 'trigger' && k !== 'occurrence')) throw Error('Invalid trigger')
      const trigger = read(activity.trigger)
      entries.push(() => resumeTrigger(game, trigger))
      if (activity.occurrence) {
        const data = facts(activity.occurrence)
        entries.push(() => ({ intent: { event: trigger.event }, data }))
      }
    } else {
      const { facts: row, by, origin, ...intent } = activity
      if ('choose' in intent || 'do' in intent || 'isolated' in intent || 'window' in intent)
        throw Error('Invalid shared transaction')
      const data = add(intent, row, by)
      if (origin && !('priority' in intent)) throw Error('Unexpected window origin')
      window(data, origin)
    }
    restore({ during, effects })
  }
  restore(state)
  // Establish enclosing trigger ownership before any nested ability.
  return () => entries.reverse().map(entry => entry()).reverse()
}
