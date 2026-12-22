import { estimates } from './native.ts'

type Hit = { needs: string[]; value: number }

export function combinations(n: number, k: number) {
  if (k < 0 || k > n) return 0
  let count = 1
  for (let i = 1; i <= Math.min(k, n - k); i++) count = count * (n - i + 1) / i
  return count
}

// Each unknown hand is an unordered sample without replacement. A known
// draw is already absent from pool and pays for exactly one required copy.
// Credit only the best available line, breaking ties in input order.
export function drawOdds(pool: Record<string, number>, unknown: number, draws: number,
    fixed: string[], hits: Hit[], fallback: number) {
  draws = Math.min(draws, unknown)
  const result = estimates?.draw(pool, unknown, draws, fixed, hits, fallback)
  if (result) return result
  const probable = hits.map(() => 0)
  const order = hits.map((_, i) => i).sort((a, b) => hits[b].value - hits[a].value)
  let miss = 1
  if (hits.every(h => h.needs.length <= 1)) {
    // The decrease in the chance of missing every title seen so far is
    // exactly the chance that this title is the best one in the draw.
    const seen = new Set<string>()
    let outs = 0
    for (const i of order) {
      const [id] = hits[i].needs
      if (seen.has(id)) continue
      seen.add(id)
      outs += pool[id] ?? 0
      let next = !id || fixed.includes(id) ? 0 : 1
      for (let k = 0; k < draws && next; k++) next *= Math.max(0, unknown - outs - k) / (unknown - k)
      probable[i] = miss - next
      miss = next
      if (!miss) break
    }
  } else {
    const titles: string[] = [], cap: number[] = []
    const lines: { i: number; need: [number, number][] }[] = []
    for (const i of order) {
      const left = [...hits[i].needs]
      for (const id of fixed) {
        const pos = left.indexOf(id)
        if (pos >= 0) left.splice(pos, 1)
      }
      if (left.length > draws) continue
      const counts = new Map<string, number>()
      for (const id of left) counts.set(id, (counts.get(id) ?? 0) + 1)
      if ([...counts].some(([id, n]) => n > (pool[id] ?? 0))) continue
      const need: [number, number][] = []
      for (const [id, n] of counts) {
        if (!titles.includes(id)) titles.push(id)
        const t = titles.indexOf(id)
        cap[t] = Math.max(cap[t] ?? 0, n)
        need.push([t, n])
      }
      lines.push({ i, need })
      if (!left.length) break // A lower-ranked line can never be best.
    }
    if (!lines.length) return { probability: 0, score: fallback, probable }
    if (!lines[0].need.length || draws === unknown) {
      const { i } = lines[0]
      probable[i] = 1
      return { probability: 1, score: hits[i].value, probable }
    }

    // Choose k of n physical copies. All irrelevant titles form a single
    // group. For each relevant title, extra copies above the largest need
    // consume draw slots but cannot change which line wins.
    const choose = (n: number) => {
      const ways = [1]
      for (let k = 1; k <= Math.min(n, draws); k++) ways.push(ways[k - 1] * (n - k + 1) / k)
      return ways
    }
    const copies = titles.map(id => choose(pool[id]))
    const filler = choose(unknown - titles.reduce((n, id) => n + pool[id], 0))
    const have: number[] = []
    const scratch = titles.map(() => new Float64Array(draws + 1))
    miss = 0
    // At most four buckets per title for triple needs, and eight titles.
    // ways[k] counts k-card subsets consistent with the buckets so far.
    function visit(t: number, min: number, ways: ArrayLike<number>) {
      if (t === titles.length) {
        const mass = ways[draws]
        if (!mass) return
        const line = lines.find(l => l.need.every(([j, n]) => have[j] >= n))
        if (line) probable[line.i] += mass
        else miss += mass
        return
      }
      const next = scratch[t], group = copies[t]
      for (let n = 0; n <= Math.min(cap[t], draws - min); n++) {
        have[t] = n
        next.fill(0)
        const most = n === cap[t] ? Math.min(group.length - 1, draws - min) : n
        for (let k = n; k <= most; k++)
          for (let j = min; j < ways.length && j + k <= draws; j++)
            next[j + k] += ways[j] * group[k]
        visit(t + 1, min + n, next)
      }
    }
    visit(0, 0, filler)
    const total = probable.reduce((a, b) => a + b, miss)
    for (const i of order) probable[i] /= total
    miss /= total
  }
  const score = order.reduce((sum, i) => sum + probable[i] * hits[i].value, 0) + miss * fallback
  return { probability: 1 - miss, score, probable }
}
