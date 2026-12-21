import { english, type Message } from '../engine/messageFormat.ts'
import { baseDesign } from '../reboot.ts'
import { cards } from '../catalog.ts'
import { cardHints } from '../registry.ts'
import { central } from '../engine/state.ts'
import type { Action, Face, Server, View } from '../types.ts'

export type InstallChoice = { card?: string; server?: string; power?: number }
export type PreparedInstall = InstallChoice & { sacrifice?: string; target?: string }
export type BoundaryChoice = { source: string; mode: string | number }

export type Plan = {
  score: number
  reason: string
  reasonMessage?: Message
  /** Points reachable from known cards with the priced runs and clicks. */
  prize?: number
  /** Planned run target, which can differ from the site of a delayed score. */
  breachServer?: string
  /** Parameters of the current physical install, never a queued future play. */
  installChoice?: PreparedInstall
  /** Legal approach payments or breach replacements selected at movement. */
  boundaryChoices?: BoundaryChoice[]
  /** Expected next-turn Corp points and winning scores prevented on reaching the objective. */
  window?: { server: string; points: number; wins: number }
  /** The last-resort affirmative score, after any card-specific vetoes. */
  genericYes?: true
  // An operation can commit cards other than the one named by the action.
  install?: { agenda: Face; cover?: Face; reclaim?: { cost: number; tool: string } }
}
export type Pick = Plan & {
  action: Action
  /** Reward selected by the scoring search for this action's immediate trigger. */
  distinctMode?: 'action' | 'gain'
  sequence?: string[]
  /** Payoff after all payments, and maximum visits needed on a reply. */
  itinerary?: { server: string; value: number; visits: number; changed: boolean; goals: string[]; resources: string[]; guide?: string[] }
  objective?: 'reset'
  /** Internal continuation evidence. Source UIDs distinguish physical copies. */
  sources?: string[]
  nextTurn?: boolean
  tutor?: string
  /** Alternative continuations under disjoint observations, never an action queue. */
  contingent?: { observation: string; probability: number; path: string[] }[]
  /** Draw probability. When targeting a server, reach prices a paid
   *  route through all layers conditional on the indicated tools. */
  coverage?: { turn: number; draws: number; probability: number; tools: string[]; bank: number; server?: string; reach?: number }
  /** Share of possible pairs where paying for the first stop disables the second. */
  pressure?: { server: string; via: string; probability: number }
  dig?: { probability: number; outs: string[]; sets?: string[][]; draws: number; followDraw?: boolean }
}
// Analysis uses the canonical description. The hint panel can translate
// parameterized reasons in the current language, even after a locale switch.
export function plan(score: number, reason: string | Message): Plan {
  return typeof reason === 'string' ? { score, reason } : { score, reason: english(reason), reasonMessage: reason }
}
export const skip = plan(-100, 'Keep your resources for the next window.')
export const spec = (c?: Face) => cards[c?.id ?? '']

// Compact comparisons of seat-visible positions in the saved bot memory.
// FNV-1a is only a policy heuristic, never an identity or rules check.
export function fingerprint(fields: unknown[]) {
  const text = JSON.stringify(fields)
  let hash = 0x811c9dc5
  for (let i = 0; i < text.length; i++) hash = Math.imul(hash ^ text.charCodeAt(i), 0x01000193)
  return hash >>> 0
}

export { visitRig } from '../engine/visitRig.ts'

// A hosted suppressor leaves printed subroutines in place, but removes
// abilities on the ice, including both click breaks and restrictions.
export const iceBlank = (ice: Face) => !!ice.suppressed || !!ice.hosted?.some(t => t.suppressesHost)
export const fracterOnly = (ice: Face) => cardHints[ice.id!]?.fracterOnly && !iceBlank(ice)
export const counters = (c?: Face, type = 'advancement') => c?.counters?.[type] ?? 0
// Each response must be paid for or absorbed in full.
export function responsesCovered(hit: { damage: number; preventCost: number }, grip: number, cash: number) {
  return Math.floor(Math.max(0, grip) / hit.damage) + Math.floor(Math.max(0, cash) / hit.preventCost)
}

export function upkeepTag(f: Face) {
  const rule = cardHints[f.id!]?.optional
  return rule?.kind === 'upkeep' && rule.cost === 'tag' && !f.suppressed && !f.facedown && counters(f, 'credit') + rule.atStart >= rule.threshold
}
export function firstAgendaDamage(f: Face, afterCorpTurn = false) {
  const effect = cardHints[f.id!]?.firstAgendaDamage
  const charge = afterCorpTurn ? effect?.turnEndPower ?? 0 : 0
  return effect && !f.suppressed ? effect.base + Math.min(effect.maxPower, counters(f, 'power') + charge) : 0
}
export function printedScoreDamage(v: View, id: string, tags = v.runner.tags) {
  const hit = cardHints[id]?.scoreDamage, tagged = cardHints[id]?.tagDamage
  if (hit?.perStolenAgenda) return hit.base + v.runner.scored.length
  const copies = hit?.perRunnerCopy ? v.runner.scored.filter(f => f.id === id).length : 0
  return (hit?.base ?? 0) + copies + (tags && tagged?.onScore ? tagged.max : 0)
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
// Share a tactic across related prints. Use exact IDs for eligibility,
// tutoring and counter/price lookups.
export const hasDesign = (list: Face[], design: string) => list.some(c => baseDesign(c.id ?? '') === design)
const variants = new Map<string, string[]>()
for (const id of Object.keys(cards)) {
  const design = baseDesign(id)
  if (design !== id) variants.set(design, [...(variants.get(design) ?? []), id])
}
export function designCount(list: Record<string, number> | undefined, design: string) {
  if (!list) return 0
  let n = list[design] ?? 0
  for (const id of variants.get(design) ?? []) n += list[id] ?? 0
  return n
}
export const strength = (c: Face) => c.strength ?? spec(c)?.strength ?? 0

export const bank = (v: View, id: string) =>
  counters(
    v.rig.find((f) => f.id === id),
    'credit',
  )
export const subtypes = (v: View, name: string) => v.rig.filter((f) => spec(f)?.subtypes.includes(name)).length
export const threat = (v: View) => Math.max(v.corp.points, v.runner.points)
