import type { DamageType, Side } from '../types.ts'
import type { Stop } from './timing.ts'

// These are rules concepts shared by saves and the live game. A choice
// requests information. An instruction describes a result still owed.
// Fixed operands belong to the declaration. Chosen cards, amounts and
// other variable operands belong to the individual instance.
type Terms = {
  card?: string
  mechanic?: string
  side?: Side
  damageType?: DamageType
  limit?: number
  discount?: number
  clicks?: number
  credits?: number
  cards?: number
  tags?: number
}
export type Choice = Readonly<Terms & {
  choose: string
  amount?: number
  contest?: 'psi' | 'trace'
  route?: string
  from?: string
  ordinal?: number
  surcharge?: number
  cost?: number
  reward?: string
  ignoreCosts?: boolean
  prohibitScoring?: boolean
  cardType?: string
  advancement?: number
  badPublicity?: number
  accesses?: number
  stealthCredits?: number
}>
export type Instruction = Readonly<Terms & {
  do: string
  amount?: number | 'variable'
  duration?: 'run' | 'encounter'
  counters?: number
  gainPerAdvancement?: number
  lossPerAdvancement?: number
  server?: string
  subtype?: string
  optional?: boolean
  power?: number
  position?: string
}>

// Shared mechanics describe a transaction in progress. Unlike card text,
// several different abilities can interrupt the same cost or event.
export type Activity =
  | { event: string }
  | { trigger: true }
  | { window: Stop }
  | { receipt: 'installed' | 'trashed' | 'advance' }
  | { priority: 'payment' | 'full-break' | 'ability' | 'hardware' | 'end-run' }
  | { contest: 'psi' | 'trace'; payer: 'corp' | 'runner' }
  | { rez: 'discount' | 'additional-cost' | 'credits' | 'payment-in-kind' | 'uniqueness' }
  | { install: 'corp' | 'runner'; cost: 'replacement' | 'memory' | 'credits' | 'uniqueness' }
  | { access: 'steal' | 'ability' | 'free-steal' }
  | { breach: 'server' }
  | { damage: 'prevention' | 'discard' }
  | { breaker: 'pump' | 'break' | 'ice' | 'per-subroutine' | 'batch' }
  | { agenda: 'additional-cost' | 'score-area' }
  | { play: 'credits' | 'additional-cost' | 'cost-triggers' | 'ability' | 'discard' }
  | { subroutine: 'instruction' | 'end-run' }
  | { simultaneous: 'memory' | 'uniqueness' | 'end-run' }
  | { turn: 'deal' | 'mulligan' | 'mandatory-draw' | 'action-cost' | 'memory' | 'raid-exit' | 'raid-end' }
  | { heist: 'extraction' | 'backup' | 'payout' }
  | { run: 'toll' | 'jack-out' }
  | { uninstall: 'hosted-cards' | 'memory' }
  | { isolated: true }

export type Outcome = Activity | Instruction
export type Intent = Choice | Outcome

// Property order in PostgreSQL or a delta is irrelevant. Registration is
// by rules meaning, with no module paths, function names or program labels.
export function identity(intent: Intent) {
  return JSON.stringify(Object.entries(intent).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0))
}
