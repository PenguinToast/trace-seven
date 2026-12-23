import type { Side } from '../types.ts'

type Bids = { corp?: number; runner?: number }
type PsiState = Bids & { payer?: Side; revealed?: true }
type PsiStep =
  | { kind: 'bid'; side: Side; limit: number; max: number; automatic: boolean }
  | { kind: 'pay'; side: Side; amount: number }
  | { kind: 'reveal' | 'resolve'; different: boolean }

export function psiStep({ corp, runner, payer, revealed }: PsiState, available?: Record<Side, number>,
    restricted = false, operation = false): PsiStep {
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
type TraceResult = 'bid' | 'traceWon' | 'bonus' | 'failure'

export function traceStep({ base, corp, runner, runnerFirst, noLink }: TraceState, link = 0, repeatAt?: number) {
  const first = runnerFirst ? runner : corp
  const complete = corp !== undefined && runner !== undefined
  const opening = first === undefined || complete
  const side: Side = (runnerFirst ? opening : !opening) ? 'runner' : 'corp'
  const paid: Side | undefined = first === undefined ? undefined : side === 'corp' ? 'runner' : 'corp'
  const strength = base + (corp ?? 0)
  const resistance = (noLink ? 0 : link) + (runner ?? 0)
  const bonus = complete && repeatAt !== undefined && strength >= repeatAt
  const outcome: TraceResult = !complete ? 'bid' : strength > resistance ? 'traceWon' : bonus ? 'bonus' : 'failure'
  return { side, paid, incomeBid: paid === 'runner' ? runner ?? 0 : 0, strength, resistance, outcome, bonus }
}

// Printed rules name their instruction once. Resolve against the live grip
// and credit balance after payments, income and secret-bid reactions.
type Rule =
  | 'endRun' | 'draw' | 'lose' | 'gripDamage' | 'coreInstead' | 'restrictAccess' | 'preventSteal'
  | 'selectHQ' | 'extraAccess' | 'power' | 'damageThenTrash' | 'question' | 'installed' | 'duringRun'
export type PsiQuestion = 'question' | 'installed' | 'duringRun'
export type PsiRule = Exclude<Rule, PsiQuestion>
type Result =
  | 'none' | 'endRun' | 'draw' | 'lose' | 'net' | 'core' | 'only' | 'skip' | 'preventSteal'
  | 'selectHQ' | 'extraAccess' | 'power' | 'ask'
type Award = { effect: Result; amount: number }

export function psiAward(rule: PsiRule | PsiQuestion, different: boolean, printed: number,
    credits: number, grip: number, installed = false, duringRun = false): Award {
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
