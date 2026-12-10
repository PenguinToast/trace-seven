import type { Funding } from '../../types.ts'

export type Split = { amounts: number[]; edited: number[] }

// A saved payment can already have committed exact amounts, including zero.
export function paymentRanges({ sources, cost }: Funding) {
  const capacity = sources.reduce((n, s) => n + (s.assigned ?? s.total), 0)
  const owed = sources.reduce((n, s) => n - (s.assigned ?? 0), cost)
  return sources.map(s => ({
    min: s.assigned ?? Math.max(0, cost - capacity + s.total),
    max: s.assigned ?? Math.min(owed, s.total),
  }))
}

// Transfer only the difference. Use the pool as the balancing source,
// then untouched cards, then earlier edits starting with the oldest.
// Changing one source never requires knowing a particular credit type.
export function adjustSplit(payment: Funding, split: Split, index: number, requested: number): Split {
  const { sources } = payment
  const { min, max } = paymentRanges(payment)[index]
  const n = Math.min(max, Math.max(min, requested))
  const amounts = split.amounts.slice()
  let delta = amounts[index] - n
  amounts[index] = n
  const edited = split.edited.filter(i => i !== index)
  const others = sources.map((_, i) => i).filter(i => i !== index && sources[i].assigned == null)
  others.sort((a, b) => edited.indexOf(a) - edited.indexOf(b) ||
    Number(sources[b].kind === 'pool') - Number(sources[a].kind === 'pool') ||
    // Return credits to later sources first (e.g. preserve expiring run credits).
    (delta < 0 ? b - a : a - b))
  for (const i of others) {
    const shift = Math.min(sources[i].total - amounts[i], Math.max(-amounts[i], delta))
    amounts[i] += shift
    delta -= shift
    if (!delta) break
  }
  return { amounts, edited: [...edited, index] }
}
