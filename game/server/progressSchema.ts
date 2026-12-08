import { cards } from '../catalog.ts'
import { Match } from '../engine.ts'
import type { Piece } from '../engine/api.ts'
import { def } from '../engine/pieces.ts'
import { LiveCascadeRow, Resolution } from '../engine/cascades.ts'
import { EncounterRow, subroutineDefinitions } from '../engine/encounterSubs.ts'
import type { Owner } from '../engine/effects.ts'
import { selectionKey, type Choice } from '../engine/decisionIdentity.ts'
import { TurnOrder } from '../engine/turnOrder.ts'
import { Effects } from '../heist/effects.ts'
import { HeistRules } from '../heist/rules.ts'
import { both, expect, psiBid, type Data } from './positionSchema.ts'
import contracts from './progressContracts.json' with { type: 'json' }

// These are closed data shapes, produced by tests/checkProgressSchema.mjs.
// All fields must be present unless marked optional. Validate after resolving
// owner links, before the current choice or any parent ability can execute.
const arrows = subroutineDefinitions()
// A nested contest can interrupt payment only after both outer bids.
const outerBids = both(psiBid)
const isRecord = (v: unknown): v is Data => !!v && typeof v === 'object' && !Array.isArray(v) && !(v instanceof Map || v instanceof Set)
function atom(type: string, v: any): boolean {
  switch (type) {
    case 'string': return typeof v === 'string'
    case 'boolean': return typeof v === 'boolean'
    case 'number': return Number.isSafeInteger(v) || v === Infinity
    case 'true': return v === true
    case 'false': return v === false
    case 'null': return v === null
    case 'Game': return v instanceof Match
    case 'Piece': return !!v?.uid && !!v.card && v.card === cards[v.id] && !!v.marks && !!v.counters
    case 'Card': return !!v && v === cards[v.id]
    case 'Run': return matches(contracts.records.Run, v)
    case 'Site': return !!v?.id && Array.isArray(v.ice) && Array.isArray(v.root)
    case 'Subroutine': return arrows.has(v) || v instanceof EncounterRow
    case 'EncounterSub': return v instanceof EncounterRow
    case 'CascadeRow': return v instanceof LiveCascadeRow
    case 'Resolution': return v instanceof Resolution
    case 'TurnOrder': return v instanceof TurnOrder
    case 'Effects': return v instanceof Effects
    case 'HeistRules': return v instanceof HeistRules
    default: throw Error('Unknown progress type ' + type)
  }
}

type Schema = string | Data
function matches(rule: Schema, value: any, root = false): boolean {
  if (typeof rule === 'string') return atom(rule, value)
  if (rule.$values) return rule.$values.includes(value)
  if (rule.$oneOf) return rule.$oneOf.some((r: Schema) => matches(r, value, root))
  if (rule.$list) return Array.isArray(value) && value.every(item => matches(rule.$list, item))
  if (rule.$tuple) return Array.isArray(value) && value.length === rule.$tuple.length &&
    value.every((item, i) => matches(rule.$tuple[i], item))
  if (rule.$dictionary) return isRecord(value) && Object.values(value).every(item => item === undefined || matches(rule.$dictionary, item))
  if (rule.$map) return value instanceof Map &&
    [...value].every(([k, v]) => matches(rule.$map[0], k) && matches(rule.$map[1], v))
  if (rule.$set) return value instanceof Set && [...value].every(item => matches(rule.$set, item))
  if (!isRecord(value)) return false
  for (const name of Object.keys(rule)) {
    const optional = name.endsWith('?'), key = optional ? name.slice(0, -1) : name
    if (optional && value[key] === undefined) continue
    if (!Object.hasOwn(value, key) || !matches(rule[name], value[key])) return false
  }
  return Object.keys(value).every(key => (root && key === 'g') || Object.hasOwn(rule, key) || Object.hasOwn(rule, key + '?'))
}

// Report the schema location only. Card identities, bids, private hands and
// other player data never appear in validation errors.
function mismatch(rule: Schema, value: any): string {
  if (typeof rule === 'string') return ' (expected ' + rule + ')'
  if (rule.$list && Array.isArray(value)) {
    const bad = value.find(item => !matches(rule.$list, item))
    return '[]' + mismatch(rule.$list, bad)
  }
  if (isRecord(value) && !Object.keys(rule).some(k => k.startsWith('$'))) {
    for (const name of Object.keys(rule)) {
      const key = name.replace(/\?$/, '')
      if (key !== name && value[key] === undefined) continue
      if (!matches(rule[name], value[key])) return '.' + key + mismatch(rule[name], value[key])
    }
    return ' (unexpected field)'
  }
  return ' (invalid value)'
}

function check(shapes: Record<string, Schema>, key: string, data: Data) {
  expect(Object.hasOwn(shapes, key), 'unknown domain ' + key)
  if (!matches(shapes[key], data, true)) throw Error('Invalid saved progress for ' + key + mismatch(shapes[key], data))
}

export function validateSelection(choice: Choice, data: Data) {
  check(contracts.selections, selectionKey(choice), data)
  if (choice.contest === 'psi' && data.outerBids !== undefined) outerBids.read(data.outerBids)
  if (choice.choose === 'prevent-damage') {
    const { g, offered, side, type, asked, pending, passes } = data
    const active = new Set(g.activeCards(side))
    expect((passes === 0 || passes === 1) && g.flags['damage:' + type] > 0 &&
      offered.length > 1 && new Set(offered).size === offered.length &&
      offered.every((p: Piece) => active.has(p) && !asked.has(p) && def(p).on?.beforeDamage &&
        (def(p).paidPrevention || pending.get(p) === p.marks)), 'offered damage prevention')
  }
  if (choice.choose === 'trigger-order') {
    const { ready, reactions: { list } } = data
    const offered = ready ?? list
    expect(offered.length && new Set(offered).size === offered.length &&
      offered.every((ability: unknown) => list.includes(ability)), 'offered abilities')
  }
}

export function validateProgress(owner: Owner, data: Data) {
  if ('mechanic' in owner) {
    check(contracts.mechanics, owner.mechanic, data)
    if (owner.mechanic === 'psi' && data.outerBids !== undefined) outerBids.read(data.outerBids)
    if (owner.mechanic === 'draw' && data.drawing === 'individual') expect(data.n > 0, 'draw count')
    return
  }
  check(contracts.cards, owner.card, data)
}
