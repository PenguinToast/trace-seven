import type { Side } from '../types.ts'
import { nativeCards } from './native.ts'

// The native contest reducers consume just the current commitments and
// public modifiers. The caller owns every continuation and game mutation.
// Missing bids use -1 so an actual zero bid survives a cold resume.
const words = new Float64Array(7)
const seat = (n: number): Side => n ? 'runner' : 'corp'
type Bids = { corp?: number; runner?: number }
type PsiState = Bids & { payer?: Side; revealed?: true }
type PsiStep =
  | { kind: 'bid'; side: Side; limit: number; max: number; automatic: boolean }
  | { kind: 'pay'; side: Side; amount: number }
  | { kind: 'reveal' | 'resolve'; different: boolean }

export function psiStep({ corp, runner, payer, revealed }: PsiState, available?: Record<Side, number>,
    restricted = false, operation = false): PsiStep {
  if (nativeCards) {
    words[0] = corp ?? -1
    words[1] = runner ?? -1
    words[2] = revealed ? 3 : payer === 'runner' ? 2 : payer === 'corp' ? 1 : 0
    words[3] = available?.corp ?? 0
    words[4] = available?.runner ?? 0
    words[5] = Number(restricted)
    words[6] = Number(operation)
    if (nativeCards(1, words, 7)) {
      if (words[0] === 0)
        return { kind: 'bid', side: seat(words[1]), limit: words[2], max: words[3], automatic: !!words[4] }
      if (words[0] === 1) return { kind: 'pay', side: seat(words[1]), amount: words[2] }
      return { kind: words[0] === 2 ? 'reveal' : 'resolve', different: !!words[1] }
    }
  }
  if (corp === undefined || runner === undefined) {
    const side = corp === undefined ? 'corp' : 'runner'
    const limit = restricted ? 1 : 2
    const cash = available?.[side] ?? 0
    return { kind: 'bid', side, limit, max: Math.min(limit, cash), automatic: operation && !cash }
  }
  if (!payer) return { kind: 'pay', side: 'corp', amount: corp }
  if (payer === 'corp') return { kind: 'pay', side: 'runner', amount: runner }
  return { kind: revealed ? 'resolve' : 'reveal', different: corp !== runner }
}

type TraceState = Bids & { base: number; runnerFirst?: true; noLink?: true }
const outcomes = ['bid', 'traceWon', 'bonus', 'failure'] as const

export function traceStep({ base, corp, runner, runnerFirst, noLink }: TraceState, link = 0, repeatAt?: number) {
  if (nativeCards) {
    words[0] = base
    words[1] = corp ?? -1
    words[2] = runner ?? -1
    words[3] = Number(!!runnerFirst)
    words[4] = Number(!!noLink)
    words[5] = link
    words[6] = repeatAt ?? -1
    if (nativeCards(2, words, 7)) return {
      side: seat(words[0]), paid: words[1] < 0 ? undefined : seat(words[1]), incomeBid: words[2],
      strength: words[3], resistance: words[4], outcome: outcomes[words[5]], bonus: !!words[6],
    }
  }
  const first = runnerFirst ? runner : corp
  const complete = corp !== undefined && runner !== undefined
  const opening = first === undefined || complete
  const side: Side = (runnerFirst ? opening : !opening) ? 'runner' : 'corp'
  const paid: Side | undefined = first === undefined ? undefined : side === 'corp' ? 'runner' : 'corp'
  const strength = base + (corp ?? 0)
  const resistance = (noLink ? 0 : link) + (runner ?? 0)
  const bonus = complete && repeatAt !== undefined && strength >= repeatAt
  const outcome = outcomes[!complete ? 0 : strength > resistance ? 1 : bonus ? 2 : 3]
  return { side, paid, incomeBid: paid === 'runner' ? runner ?? 0 : 0, strength, resistance, outcome, bonus }
}

// Printed rules name their instruction once. Resolve against the live grip
// and credit balance after payments, income and secret-bid reactions.
const stakes = {
  endRun: 1, draw: 2, lose: 3, gripDamage: 4, coreInstead: 5, restrictAccess: 6,
  preventSteal: 7, selectHQ: 8, extraAccess: 9, power: 10, damageThenTrash: 11,
  question: 12, installed: 13, duringRun: 14,
} as const
export type PsiQuestion = 'question' | 'installed' | 'duringRun'
export type PsiRule = Exclude<keyof typeof stakes, PsiQuestion>
const results = ['none', 'endRun', 'draw', 'lose', 'net', 'core', 'only', 'skip', 'preventSteal',
  'selectHQ', 'extraAccess', 'power', 'ask'] as const
type Award = { effect: typeof results[number]; amount: number }

export function psiAward(rule: PsiRule | PsiQuestion, different: boolean, printed: number,
    credits: number, grip: number, installed = false, duringRun = false): Award {
  if (nativeCards) {
    words[0] = stakes[rule]
    words[1] = Number(different)
    words[2] = credits
    words[3] = grip
    words[4] = printed
    words[5] = Number(installed)
    words[6] = Number(duringRun)
    if (nativeCards(3, words, 7)) return { effect: results[words[0]], amount: words[1] }
  }
  switch (rule) {
    case 'damageThenTrash': return { effect: 'net', amount: different ? 2 : 1 }
    case 'coreInstead': return { effect: different ? 'core' : 'net', amount: printed }
    case 'restrictAccess': return { effect: different ? 'only' : 'skip', amount: 0 }
    case 'extraAccess': return { effect: different ? 'none' : 'extraAccess', amount: different ? 0 : 1 }
  }
  if (!different) return { effect: 'none', amount: 0 }
  if (rule === 'question' || rule === 'installed' || rule === 'duringRun') {
    const eligible = rule === 'question' || (rule === 'installed' ? installed : duringRun)
    return { effect: eligible ? 'ask' : 'none', amount: 0 }
  }
  if (rule === 'gripDamage') return { effect: 'net', amount: grip }
  if (rule === 'lose') return { effect: 'lose', amount: Math.min(printed, credits) }
  return { effect: rule, amount: rule === 'draw' ? printed : rule === 'power' ? 1 : 0 }
}
