import type { Piece } from '../../api.ts'
import { nativeCards } from '../../native.ts'

// The worker reuses this buffer only during synchronous reductions. Neither
// the returned plans nor the saved choices retain views into the buffer.
const words = nativeCards && new Float64Array(1040)
type Task =
  | { kind: 'select'; count: number; minimum: number; optional: boolean; distinct: boolean }
  | { kind: 'arrange'; includeLast: boolean }
  | { kind: 'sabotage'; count: number; deck: number }

export function targetPlan(pool: Piece[], picked: Piece[], task: Task) {
  const count = task.kind === 'arrange' ? pool.length : task.count
  const distinct = task.kind === 'select' && task.distinct
  const len = 7 + picked.length + pool.length
  if (nativeCards && words && len <= words.length) {
    words[0] = task.kind === 'select' ? 0 : task.kind === 'arrange' ? 1 : 2
    words[1] = pool.length
    words[2] = picked.length
    words[3] = count === Infinity ? pool.length : count
    words[4] = Number(task.kind === 'arrange' ? task.includeLast : task.kind === 'select' && task.optional)
    words[5] = task.kind === 'sabotage' ? task.deck : task.kind === 'select' ? task.minimum : 0
    words[6] = Number(distinct)
    let cursor = 7
    for (const p of picked) words[cursor++] = pool.indexOf(p)
    if (distinct) {
      const groups = new Map<string, number>()
      for (const { id } of pool) {
        if (!groups.has(id)) groups.set(id, groups.size)
        words[cursor++] = groups.get(id)!
      }
    }
    if (nativeCards(4, words, len)) {
      const cards: Piece[] = []
      for (let i = 0; i < words[5]; i++) cards.push(pool[words[7 + i]])
      return {
        limit: words[0], required: words[1], mayStop: !!words[2], complete: !!words[3], fromDeck: words[4],
        remaining: task.kind === 'arrange' ? cards.slice(picked.length) : cards, ordered: cards,
      }
    }
  }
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
  const len = 6 + Math.max(taken.length, modes.length * 2)
  if (nativeCards && words && len <= words.length) {
    words[0] = count
    words[1] = modes.length
    words[2] = taken.length
    words[3] = Number(repeat)
    words[4] = Number(optional)
    words[5] = Number(manual)
    for (let i = 0; i < taken.length; i++) words[6 + i] = modes.indexOf(taken[i])
    if (nativeCards(5, words, len)) {
      const available: string[] = []
      for (let i = 0; i < words[5]; i++) available.push(modes[words[6 + modes.length + i]])
      return { limit: words[0], step: words[1], pending: !!words[2], resolving: !!words[3], automatic: !!words[4],
        available, counts: modes.map((_, i) => words[6 + i]) }
    }
  }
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
