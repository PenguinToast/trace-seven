import type { PendingEffect } from '../engine/effects.ts'
import { activeTrigger, isTrigger, resumeTrigger } from '../engine/reactions.ts'
import type { Match } from '../engine.ts'

type Facts = Record<string, unknown>
type Obligation = Facts & { rule: string; acting?: Facts }
type Effects = { consequences?: Obligation[] }
type Trigger = Effects & { ability: Facts; occurrence?: Facts }
export type ResolutionState = Effects & {
  waiting: Obligation
  triggers?: Trigger[]
}

// Each occurrence has its own set of matched abilities. A nested occurrence
// may interrupt a card with more instructions still due, so keep that work
// with the ability that owns it. The event determines what the game does
// when the last trigger finishes, even if that rule changes between builds.
export function saveResolution(game: Match, encode: (value: object) => Facts): ResolutionState {
  function facts(data: object) {
    const row = encode(data)
    if ('g' in data && data.g === game) delete row.g
    return row
  }
  function save({ effect, stage, data, ability }: PendingEffect): Obligation {
    const row = facts(data)
    if ('rule' in row || 'acting' in row) throw Error('Reserved obligation field')
    const saved = Object.assign(row, { rule: effect + ':' + stage }) as Obligation
    if (ability) saved.acting = facts(ability)
    return saved
  }
  const [question, ...work] = game.pendingEffects()
  const state: ResolutionState = { waiting: save(question) }
  let current = game.resolving
  let due: Obligation[] = []
  for (let i = 0; i < work.length; ++i) {
    const entry = work[i]
    if (!isTrigger(entry)) {
      due.push(save(entry))
      continue
    }
    if (!current) throw Error('Missing trigger')
    const trigger: Trigger = { ability: facts(activeTrigger(current, entry)) }
    if (due.length) trigger.consequences = due
    due = []
    const parent = work[i + 1]
    if (parent?.effect === 'event' && parent.stage === current.event && !parent.ability) {
      trigger.occurrence = facts(parent.data)
      i++
    }
    state.triggers ??= []
    state.triggers.unshift(trigger)
    current = current.parent
  }
  if (current) throw Error('Missing active ability')
  if (due.length) state.consequences = due
  return state
}

// Allocate the referenced objects first. Infer controllers, card identities
// and event rules only once the graph (including cards in hidden zones) is live.
export function loadResolution(game: Match, state: ResolutionState, read: (row: Facts, obligation: boolean) => any) {
  function facts(row: Facts, obligation = false) {
    const value = read(row, obligation)
    if (!row.$ref && !row.$piece && !row.$type && !row.$rule) value.g = game
    return value
  }
  function load(row: Obligation): PendingEffect {
    const { rule, acting } = row
    const colon = rule.lastIndexOf(':')
    const effect = rule.slice(0, colon), stage = rule.slice(colon + 1)
    if (colon <= 0 || !stage || isTrigger({ effect, stage })) throw Error('Invalid saved obligation')
    const entry: PendingEffect = { effect, stage, data: facts(row, true) }
    if (acting) entry.ability = facts(acting)
    return entry
  }
  if (!state?.waiting || state.waiting.acting) throw Error('Missing pending decision')
  for (const field of Object.keys(state))
    if (field !== 'waiting' && field !== 'consequences' && field !== 'triggers')
      throw Error('Unknown resolution field')
  const waiting = load(state.waiting)
  const triggers = state.triggers?.map(t => ({
    ability: read(t.ability, false), occurrence: t.occurrence && facts(t.occurrence),
    due: t.consequences?.map(load),
  })) ?? []
  const outstanding = state.consequences?.map(load) ?? []
  return () => {
    for (const { ability, occurrence, due } of triggers) {
      if (occurrence) outstanding.unshift({ effect: 'event', stage: ability.event, data: occurrence })
      outstanding.unshift(resumeTrigger(game, ability))
      if (due) outstanding.unshift(...due)
    }
    return [waiting, ...outstanding]
  }
}
