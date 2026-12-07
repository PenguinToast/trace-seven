import type { PendingEffect } from '../engine/effects.ts'
import type { Match } from '../engine.ts'

// An offered decision can interrupt a reaction, encounter, run or turn.
// Give these independent lifetimes fixed fields: starting a nested card
// effect must not shift all of the outer state in the next database delta.
// Only genuinely ordered consequences (e.g. another card to deal damage
// after paying its cost) need a queue. The innermost one resolves first.
const scopes = ['turn', 'run', 'encounter', 'reactions'] as const
type Scope = typeof scopes[number]
type Facts = Record<string, unknown>
type Obligation = Facts & { rule: string; acting?: Facts }
export type ResolutionState = {
  waiting: Obligation
  consequences?: Obligation[]
} & Partial<Record<Scope, Obligation>>

export function saveResolution(game: Match, encode: (value: object) => Facts): ResolutionState {
  function facts(data: object) {
    const row = encode(data)
    // The table is implicit for each obligation, including its controller.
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
  for (const scope of scopes) {
    if (work.at(-1)?.effect === scope) state[scope] = save(work.pop()!)
  }
  if (work.length) state.consequences = work.map(save)
  return state
}

export function loadResolution(game: Match, state: ResolutionState, read: (row: Facts, obligation: boolean) => any): PendingEffect[] {
  function facts(row: Facts, obligation = false) {
    const value = read(row, obligation)
    if (!row.$ref && !row.$piece && !row.$type && !row.$rule) value.g = game
    return value
  }
  function load(row: Obligation, scope?: Scope): PendingEffect {
    const { rule, acting } = row
    const colon = rule.lastIndexOf(':')
    const effect = rule.slice(0, colon), stage = rule.slice(colon + 1)
    if (colon <= 0 || !stage || (scope && scope !== effect)) throw Error('Invalid saved obligation')
    const entry: PendingEffect = { effect, stage, data: facts(row, true) }
    if (acting) entry.ability = facts(acting)
    return entry
  }
  if (!state?.waiting || state.waiting.acting) throw Error('Missing pending decision')
  for (const field of Object.keys(state))
    if (field !== 'waiting' && field !== 'consequences' && !scopes.some(scope => scope === field))
      throw Error('Unknown resolution scope')
  const work = [load(state.waiting)]
  for (const item of state.consequences ?? []) work.push(load(item))
  for (const scope of scopes.slice().reverse()) if (state[scope]) work.push(load(state[scope], scope))
  return work
}
