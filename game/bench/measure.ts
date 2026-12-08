// Score the actual shipping forward pass against held-out observation labels.
// Brier score is mean squared error on a probability; lower is better.
import { createInterface } from 'node:readline'
import { probability } from '../ai/remoteBelief.ts'
import model from '../data/belief.json' with { type: 'json' }
import openModel from '../data/openBelief.json' with { type: 'json' }
const size = model.hidden[0].length - 1
let width: number | undefined
const groups: Record<
  string,
  {
    games: number
    seen: number
    hits: number
    mean: number
    constant: number
    baseline: number
    original?: number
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
      width ??= x.length
      if (width !== x.length) throw Error('Measure board-only and open-list datasets separately')
      const weights = x.length === size ? model : openModel
      const base = weights.reference[2 * Number(x[0] > 0) + Number(x[4] > 0)]
      g.seen++
      g.hits += y
      g.mean += pred
      g.constant += (weights.prior - y) ** 2
      if (weights === openModel) g.original = (g.original ?? 0) + (probability(x.slice(0, size)) - y) ** 2
      g.baseline += (base - y) ** 2
      g.trained += (pred - y) ** 2
    }
  }
}
for (const g of Object.values(groups))
  for (const k of ['mean', 'constant', 'baseline', 'original', 'trained'] as const)
    if (g[k] !== undefined) g[k] = g.seen ? Number((g[k] / g.seen).toFixed(5)) : 0
console.log(JSON.stringify(groups, null, 2))
