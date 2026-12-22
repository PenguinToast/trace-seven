// Only live rule facts cross the synchronous boundary. Account identity,
// ownership, public labels and the actual card callbacks stay with the Match.
import type { Funding, FundingPlan } from '../types.ts'
import type { Allocation } from './payments.ts'
import type { Price, PricePart } from './priceDetails.ts'
import { InvalidPick } from './errors.ts'
import { nativePayments } from './native.ts'

export type Account = { source: Allocation['remaining'][number]; total: number; used: number }
const operation = { quote: 1, plan: 2, allocation: 3, advice: 4, debit: 5 } as const
const errors = [
  '', 'Invalid outstanding payment', 'Invalid funding sources', 'Invalid funding source',
  'Invalid funding commitment', 'Invalid funding decision', 'Unpayable cost',
]

// Never coerce a numeric-looking string, null or boolean from an untrusted
// plan or a damaged save into a credit amount.
const number = (v: number) => typeof v === 'number' ? v : NaN
const short = nativePayments && new Float64Array(128)
export function buffer(length: number) {
  return short && length <= short.length ? short : new Float64Array(length)
}
export function run(op: keyof typeof operation, words: Float64Array, length: number) {
  const error = nativePayments!(operation[op], words, length)
  if (error === 7) throw new InvalidPick('That action is unavailable')
  if (error) throw Error(errors[error] ?? 'Invalid payment data')
}

export function nativeQuote(base: number, parts: PricePart[], minimum: number): Price {
  const length = 3 + 2 * parts.length
  const words = buffer(length)
  words[0] = base
  words[1] = minimum
  for (let i = 0; i < parts.length; i++) {
    words[3 + 2 * i] = Number(parts[i].source !== null)
    words[4 + 2 * i] = parts[i].amount
  }
  run('quote', words, length)
  const applied: PricePart[] = []
  for (let i = 0; i < parts.length; i++) {
    const amount = words[4 + 2 * i]
    if (amount) applied.push(amount === parts[i].amount ? parts[i] : { source: parts[i].source, amount })
  }
  if (words[2]) applied.push({ source: null, amount: words[2] })
  return { base, paid: words[0], parts: applied }
}

export function nativePlan(cost: number, sources: Funding['sources'], plan: FundingPlan): FundingPlan | undefined {
  if (plan.length > sources.length) return
  const offset = 2 + sources.length * 3
  const length = offset + plan.length * 2
  const words = buffer(length)
  words[0] = cost
  words[1] = sources.length
  // Most payments have two or three accounts. Avoid building a map for
  // those, but keep large splits linear even with adversarial plan order.
  const indices = sources.length > 12 ? new Map<string, number>() : undefined
  for (let i = 0; i < sources.length; i++) {
    const { kind, uid, total, assigned } = sources[i]
    indices?.set(uid ?? kind, i)
    words[2 + 3 * i] = number(total)
    words[3 + 3 * i] = assigned === undefined ? -1 : assigned === -1 ? NaN : number(assigned)
  }
  for (let i = 0; i < plan.length; i++) {
    const part = plan[i]
    if (!part) return
    let slot = 0
    if (indices) slot = indices.get(part.source) ?? -1
    else while (slot < sources.length && (sources[slot].uid ?? sources[slot].kind) !== part.source) slot++
    words[offset + 2 * i] = slot
    words[offset + 2 * i + 1] = number(part.amount)
  }
  if (nativePayments!(operation.plan, words, length)) return
  const ordered: FundingPlan = []
  for (let i = 0; i < sources.length; i++) {
    const index = words[4 + 3 * i]
    if (index >= 0) ordered.push(plan[index])
  }
  return ordered
}

export function nativeAllocation(offered: Account[], cost: number, saved: Allocation | undefined,
  settle: boolean, answer?: number) {
  const length = 9 + 4 * offered.length
  const words = buffer(length)
  words[0] = number(cost)
  words[1] = saved?.assigned.length ?? -1
  words[2] = settle ? answer === undefined ? 1 : 2 : 0
  words[3] = answer ?? 0
  let accounts = offered
  if (saved) {
    const { assigned, remaining } = saved
    if (assigned.length + remaining.length !== offered.length) throw Error('Invalid funding sources')
    const indices = offered.length > 12 ? new Map(offered.map((a, i) => [a.source, i])) : undefined
    const event = saved.g.run?.source
    accounts = new Array<Account>(offered.length)
    for (let i = 0; i < offered.length; i++) {
      const slot = 9 + i * 4
      const source = i < assigned.length ? assigned[i].source : remaining[i - assigned.length]
      let index = 0
      if (indices) index = indices.get(source) ?? -1
      else while (index < offered.length && offered[index].source !== source) index++
      const expected = offered[i].source
      words[slot] = number(offered[index]?.total)
      words[slot + 1] = Number(typeof expected === 'string' || expected === event && event.card.type === 'event')
      words[slot + 2] = index
      words[slot + 3] = i < assigned.length ? number(assigned[i].used) : 0
      accounts[i] = offered[index]
    }
  } else {
    for (let i = 0; i < offered.length; i++) {
      const slot = 9 + i * 4
      words[slot] = number(offered[i].total)
      words[slot + 3] = 0
    }
  }
  run('allocation', words, length)
  const at = words[6]
  for (let i = 0; i < at; i++) accounts[i].used = words[12 + i * 4]
  return { accounts, owed: words[4], available: words[5], at, min: words[7], max: words[8] }
}
