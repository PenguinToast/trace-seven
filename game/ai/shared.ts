import { cards } from '../catalog.ts'
import { cardHints } from '../registry.ts'
import { central } from '../engine/state.ts'
import type { Action, Face, Server, View } from '../types.ts'

export type Plan = {
  score: number
  reason: string
  /** The last-resort affirmative score, after any card-specific vetoes. */
  genericYes?: true
  // An operation can commit cards other than the one named by the action.
  install?: { agenda: Face; cover?: Face; reclaim?: { cost: number; tool: string } }
}
export const plan = (score: number, reason: string): Plan => ({ score, reason })
export const skip = plan(-100, 'Keep your resources for the next window.')
export const spec = (c?: Face) => cards[c?.id ?? '']
export const counters = (c?: Face, type = 'advancement') => c?.counters?.[type] ?? 0
export function upkeepTag(f: Face) {
  const rule = cardHints[f.id!]?.optional
  return rule?.kind === 'upkeep' && rule.cost === 'tag' && !f.suppressed && !f.facedown && counters(f, 'credit') + rule.atStart >= rule.threshold
}
export function firstAgendaDamage(f: Face) {
  const effect = cardHints[f.id!]?.firstAgendaDamage
  return effect && !f.suppressed ? effect.base + Math.min(effect.maxPower, counters(f, 'power')) : 0
}
export function runServer(a: Action) {
  return a.server ?? (a.pickPurpose === 'run' && typeof a.mode === 'string' ? a.mode : undefined)
}

export const remote = (s: Server) => !central(s.id)
export const isAgenda = (c: Face) => spec(c)?.type === 'agenda'

// Points the Runner gains immediately when stealing a known agenda.
export function stealValue(id: string, archives = false) {
  const points = cardHints[id]?.stolenPoints
  if (points?.delayedOutsideArchives && !archives) return 0
  return (cards[id].points ?? 0) + (points?.adjustment ?? 0)
}

export const left = (c: Face) => (c.advancement ?? spec(c)?.advancement ?? 0) - counters(c)
export const has = (list: Face[], id: string) => list.some((c) => c.id === id)
export const strength = (c: Face) => c.strength ?? spec(c)?.strength ?? 0

export const bank = (v: View, id: string) =>
  counters(
    v.rig.find((f) => f.id === id),
    'credit',
  )
export const subtypes = (v: View, name: string) => v.rig.filter((f) => spec(f)?.subtypes.includes(name)).length
export const threat = (v: View) => Math.max(v.corp.points, v.runner.points)
