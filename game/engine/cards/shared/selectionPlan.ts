import type { Piece } from '../../api.ts'

type Task =
  | { kind: 'select'; count: number; minimum: number; optional: boolean; distinct: boolean }
  | { kind: 'arrange'; includeLast: boolean }
  | { kind: 'sabotage'; count: number; deck: number }

export function targetPlan(pool: Piece[], picked: Piece[], task: Task) {
  const count = task.kind === 'arrange' ? pool.length : task.count
  const distinct = task.kind === 'select' && task.distinct
  const remaining = pool.filter(p => !picked.some(q => distinct ? p.id === q.id : p === q))
  const ordered = task.kind === 'arrange' ? picked.concat(remaining) : remaining
  if (task.kind === 'sabotage') {
    const left = count - picked.length
    const required = Math.max(0, Math.min(remaining.length, left - task.deck))
    return {
      limit: Math.min(count, pool.length + task.deck), required, mayStop: !required,
      complete: left <= 0 || !remaining.length, fromDeck: Math.min(left, task.deck), remaining, ordered,
    }
  }
  const limit = Math.min(count, distinct ? new Set(pool.map(p => p.id)).size : pool.length)
  const required = task.kind === 'select' ? Math.max(0, task.minimum - picked.length) : 0
  const complete = task.kind === 'arrange' ? pool.length - picked.length <= Number(!task.includeLast) : picked.length >= limit
  return { limit, required, mayStop: task.kind === 'select' && task.optional && !required, complete,
    fromDeck: 0, remaining, ordered }
}

export function modePlan(modes: string[], taken: string[], count: number, repeat: boolean, optional: boolean, manual: boolean) {
  const available = modes.filter(mode => repeat || !taken.includes(mode))
  const limit = repeat ? count : Math.min(count, modes.length)
  const valid = taken.length <= limit && taken.every(mode => modes.includes(mode)) &&
    (repeat || new Set(taken).size === taken.length)
  return {
    limit, step: taken.length + 1, pending: valid && taken.length < limit, resolving: valid && !!taken.length,
    automatic: !!taken.length && taken.length < limit && available.length === 1 && !optional && !manual,
    available, counts: modes.map(mode => taken.filter(name => name === mode).length),
  }
}
