// Score the actual shipping forward pass against held-out observation labels.
// Brier score is mean squared error on a probability; lower is better.
import { createInterface } from 'node:readline'
import { probability } from '../ai/remoteBelief.ts'
import model from '../data/belief.json' with { type: 'json' }
const groups: Record<
  string,
  {
    games: number
    seen: number
    hits: number
    mean: number
    constant: number
    baseline: number
    trained: number
  }
> = {}
for await (const line of createInterface({ input: process.stdin })) {
  const { c, rows } = JSON.parse(line)
  for (const name of ['overall', c]) {
    const g = (groups[name] ??= { games: 0, seen: 0, hits: 0, mean: 0, constant: 0, baseline: 0, trained: 0 })
    g.games++
    for (const [y, ...x] of rows) {
      const pred = probability(x)
      const base = model.reference[2 * Number(x[0] > 0) + Number(x[4] > 0)]
      g.seen++
      g.hits += y
      g.mean += pred
      g.constant += (model.prior - y) ** 2
      g.baseline += (base - y) ** 2
      g.trained += (pred - y) ** 2
    }
  }
}
for (const g of Object.values(groups))
  for (const k of ['mean', 'constant', 'baseline', 'trained'] as const)
    g[k] = g.seen ? Number((g[k] / g.seen).toFixed(5)) : 0
console.log(JSON.stringify(groups, null, 2))
