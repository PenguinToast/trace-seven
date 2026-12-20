import type { Action } from '../types.ts'

export type Budget = { clicks: number; credits: number; grip: number; drawn: number }
export type Move<S extends Budget> = {
  /** Exclusive physical source. Omit for repeatable actions. */
  source?: string
  label: string
  /** Only actions offered by the engine can start a line. */
  action?: Action
  step: (before: S) => S | undefined
  /** Mutually exclusive effects chosen after paying the common costs. */
  resolve?: (before: S, paid: S) => S[]
}
export type Line<S> = { action: Action; path: string[]; sources: string[]; value: number; state: S }
type Node<S> = { state: S; used: bigint; parent?: Node<S>; via?: string; first?: Action; depth: number }

// Breadth first over small, seat-visible resource states. Different orders of
// the same payments often converge. Keep the shortest visit, but distinguish
// remaining copies and timing locks even when the balances are identical.
export function search<S extends Budget>(start: S, moves: Move<S>[], goal: (s: S) => number | undefined, limit = 256, first?: Action): Line<S> | undefined {
  const sources = new Map<string, bigint>()
  const edges = moves.map(move => {
    const id = move.source
    if (id && !sources.has(id)) sources.set(id, 1n << BigInt(sources.size))
    return { move, bit: id ? sources.get(id)! : 0n }
  })
  // A continuation may start just after a real offer resolved. Its
  // source must already be removed or marked spent in the projection.
  const queue: Node<S>[] = [{ state: start, used: 0n, depth: 0, first }]
  const seen = new Set(['0/' + JSON.stringify(start)])
  let winner: Node<S> | undefined, value = -Infinity
  for (let i = 0; i < queue.length; i++) {
    const node = queue[i]
    const score = node.first && goal(node.state)
    if (score !== undefined) {
      if (score > value) { value = score; winner = node }
      continue
    }
    if (node.depth === 8 || queue.length >= limit) continue
    for (const { move, bit } of edges) {
      const first = node.first ?? move.action
      if (!first || (node.used & bit)) continue
      const paid = move.step(node.state)
      if (!paid || paid.clicks < 0 || paid.credits < 0 || paid.grip < 0) continue
      const branches = move.resolve?.(node.state, paid)
      for (let j = 0; j < (branches?.length ?? 1); j++) {
        const state = branches ? branches[j] : paid
        if (branches && (state.credits < 0 || state.grip < 0 || state.clicks < 0)) continue
        const used = node.used | bit
        const key = used + '/' + JSON.stringify(state)
        if (seen.has(key)) continue
        seen.add(key)
        queue.push({ state, used, parent: node, via: move.label, first, depth: node.depth + 1 })
        if (queue.length === limit) break
      }
      if (queue.length >= limit) break
    }
  }
  if (!winner?.first) return
  const path: string[] = []
  for (let n = winner; n.parent; n = n.parent) path.push(n.via!)
  const spent: string[] = []
  for (const [id, bit] of sources) if (winner.used & bit) spent.push(id)
  return { action: winner.first, path: path.reverse(), sources: spent, value, state: winner.state }
}

type Outcome<T> = { observation: T; probability: number }
type Response<U> = { value: number; choice: U }

// One first move, many possible observations. Maximize *after* learning
// the observation, averaging over still-hidden information within respond.
// Supply disjoint masses. Misses, illegal or unsearched branches keep the
// fallback value; never renormalize the search to just its successful hits.
export function contingencies<T, U>(outcomes: Iterable<Outcome<T>>,
    respond: (observation: T) => Response<U> | undefined, fallback: number) {
  const branches: (Outcome<T> & Response<U>)[] = []
  let probability = 0, value = 0
  for (const outcome of outcomes) {
    if (outcome.probability <= 0) continue
    const response = respond(outcome.observation)
    if (!response) continue
    probability += outcome.probability
    value += outcome.probability * response.value
    branches.push({ ...outcome, ...response })
  }
  return { branches, probability, value: value + Math.max(0, 1 - probability) * fallback }
}
