/** CPU inference for the frozen, independent assignment model in generative.py. */
import { readFileSync } from 'node:fs'
import { cards } from '../../catalog.ts'

type Description = { state: number[]; board: number[][]; slots: number[][] }

type Layer = 'piece' | 'context' | 'slot' | 'mix'
type Params = {
  cards: number[][]
  'zone.weight': number[][]
  'kind.weight': number[][]
  'out.weight': number[][]
} & Record<`${Layer}.weight`, number[][]> & Record<`${Layer}.bias`, number[]>

export type Model = {
  version: number
  width: number
  cardIds: string[]
  params: Params
  training: {
    checkpoint: string
    teacher_free: boolean
    seed: number | string
    games: number
    version: number
    observations: number
    proposals: number
    digest: string
  }
}

export function loadModel(path: string): Model {
  const model: Model = JSON.parse(readFileSync(path, 'utf8'))
  const { width: w, params: p } = model
  const ids = Object.keys(cards).sort()
  if (model.version !== 1 || !Number.isInteger(w) || w < 1 || ids.length !== model.cardIds.length
      || ids.some((id, i) => id !== model.cardIds[i])) throw Error('Model version or catalog mismatch')
  function matrix(m: number[][], rows: number, cols: number) {
    if (m.length !== rows || !m.every(row => row.length === cols && row.every(Number.isFinite)))
      throw Error('Invalid assignment model parameters')
  }
  matrix(p.cards, ids.length + 1, w)
  matrix(p['zone.weight'], 30, w)
  matrix(p['kind.weight'], 6, w)
  matrix(p['out.weight'], 1, w)
  for (const [key, size] of [['piece', 28], ['context', 48 + 4*w], ['slot', 13 + 2*w], ['mix', w]] as const) {
    matrix(p[`${key}.weight`], w, size)
    matrix([p[`${key}.bias`]], 1, w)
  }
  return model
}

function dot(x: number[], y: number[]) {
  let n = 0
  for (let j = 0; j < x.length; j++) n += x[j] * y[j]
  return n
}

function linear(p: Params, key: Layer, x: number[]) {
  const weights = p[`${key}.weight`], y = p[`${key}.bias`].slice()
  for (let j = 0; j < y.length; j++) y[j] += dot(weights[j], x)
  return y
}

function encode(model: Model, d: Description) {
  const { params: p, width: w } = model
  const zero = () => Array<number>(w).fill(0)
  const pooled = [zero(), zero(), zero(), zero()], totals = [0, 0, 0, 0], rows = [zero()]
  for (const b of d.board) {
    const [id, z] = b, print = p.cards[id]
    const pool = z <= 2 ? z - 1 : z === 19 || z === 20 || z >= 28 ? 2 : 3
    const count = z <= 2 ? b[4] : 1
    let row = print
    if (z > 2) {
      row = linear(p, 'piece', b.slice(2, 20).concat(b.slice(22)).map(Math.asinh))
      const zone = p['zone.weight'][z]
      for (let j = 0; j < w; j++) row[j] = Math.tanh(row[j] + print[j] + zone[j])
    }
    rows.push(row)
    totals[pool] += count
    for (let j = 0; j < w; j++) pooled[pool][j] += count * row[j]
  }
  const fields = d.state.map(Math.asinh)
  for (const [i, pool] of pooled.entries()) for (const n of pool) fields.push(n / Math.max(1, totals[i]))
  const context = linear(p, 'context', fields)
  return d.slots.map(s => {
    const kind = p['kind.weight'][s[0]]
    const q = linear(p, 'slot', s.slice(3).map(Math.asinh).concat(rows[s[1]], rows[s[2]]))
    for (let j = 0; j < w; j++) q[j] = Math.tanh(q[j] + context[j] + kind[j])
    return q
  })
}

/** Log density ratios up to a shared constant. Softmax over proposal draws,
 * preserving duplicates. The scoring interface never needs a dealt position. */
export function score(model: Model, d: Description, assignments: readonly (readonly number[])[]): number[] {
  const { params: p, width: w } = model
  const q = encode(model, d)
  const hand = d.slots.flatMap(([kind], i) => kind === 3 ? [i] : [])
  return assignments.map(input => {
    if (input.length !== q.length) throw Error('Assignment length mismatch')
    if (!q.length) return 0
    const sorted = hand.map(i => input[i]).sort((a, b) => a - b)
    const pooled = Array<number>(w).fill(0)
    let local = 0, next = 0
    for (let i = 0; i < q.length; i++) {
      const id = d.slots[i][0] === 3 ? sorted[next++] : input[i], card = p.cards[id]
      if (!id || !card) throw Error('Invalid candidate card')
      for (let j = 0; j < w; j++) {
        const pair = q[i][j] * card[j]
        local += pair
        pooled[j] += pair
      }
    }
    const n = Math.sqrt(q.length)
    const mixed = linear(p, 'mix', pooled.map(v => v / n)).map(Math.tanh)
    return local / Math.sqrt(w) + dot(mixed, p['out.weight'][0])
  })
}
