import type { Action } from '../types.ts'

export type Budget = { clicks: number; credits: number; grip: number; drawn: number }
export type Move<S extends Budget> = {
  /** Exclusive physical source. Omit for repeatable actions. */
  source?: string
  label: string
  /** Only actions offered by the engine can start a line. */
  action?: Action
  step: (before: S) => S | undefined
}
export type Line<S> = { action: Action; path: string[]; sources: string[]; value: number; state: S }
type Node<S> = { state: S; used: bigint; parent?: Node<S>; via?: string; first?: Action; depth: number }

// Breadth first over small, seat-visible resource states. Different orders of
// the same payments often converge. Keep the shortest visit, but distinguish
// remaining copies and timing locks even when the balances are identical.
export function search<S extends Budget>(start: S, moves: Move<S>[], goal: (s: S) => number | undefined, limit = 256): Line<S> | undefined {
  const sources = new Map<string, bigint>()
  const edges = moves.map(move => {
    const id = move.source
    if (id && !sources.has(id)) sources.set(id, 1n << BigInt(sources.size))
    return { move, bit: id ? sources.get(id)! : 0n }
  })
  const queue: Node<S>[] = [{ state: start, used: 0n, depth: 0 }]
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
      const state = move.step(node.state)
      if (!state || state.clicks < 0 || state.credits < 0 || state.grip < 0) continue
      const used = node.used | bit
      const key = used + '/' + JSON.stringify(state)
      if (seen.has(key)) continue
      seen.add(key)
      queue.push({ state, used, parent: node, via: move.label, first, depth: node.depth + 1 })
      if (queue.length === limit) break
    }
  }
  if (!winner?.first) return
  const path: string[] = []
  for (let n = winner; n.parent; n = n.parent) path.push(n.via!)
  const spent: string[] = []
  for (const [id, bit] of sources) if (winner.used & bit) spent.push(id)
  return { action: winner.first, path: path.reverse(), sources: spent, value, state: winner.state }
}
