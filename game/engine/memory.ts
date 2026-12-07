import { msg } from './messages.ts'
import { printed } from './pieces.ts'
import type { Flow, Game, Piece } from './api.ts'

// CR 10.3.1e. A set is inclusion-minimal when removing even the
// smallest selected program from the set would free too little memory.
// Can a subset of the remaining programs complete this selection?
function canCompleteSelection(remaining: Piece[], candidate: Piece, excess: number, smallest: number) {
  const size = candidate.card.memory!
  const need = excess - size
  const limit = need + Math.min(size, smallest) - 1
  if (need <= 0) return limit >= 0

  // Try each program once. Working downwards avoids counting it twice.
  const possible = new Uint8Array(limit + 1)
  possible[0] = 1
  for (const program of remaining) {
    if (program === candidate) continue
    const mu = program.card.memory!
    for (let total = limit; total >= mu; total--) {
      if (!possible[total - mu]) continue
      if (total >= need) return true
      possible[total] = 1
    }
  }
  return false
}

export function* enforceMemory(g: Game): Flow {
  let excess = g.memory() - g.maxMemory()
  if (excess <= 0) return
  const programs = g.rig.filter((p) => (printed(p)?.memory ?? 0) > 0)
  const selected = new Set<Piece>()
  let smallest = Infinity
  while (excess > 0) {
    const remaining = programs.filter((p) => !selected.has(p))
    const valid = remaining.filter((p) => canCompleteSelection(remaining, p, excess, smallest))
    const program = yield* g.pick('runner', msg('Free memory · Trash a program'), valid, false, undefined, { purpose: 'trash' })
    if (!program) throw Error('No legal selection to free memory')
    selected.add(program)
    excess -= program.card.memory!
    smallest = Math.min(smallest, program.card.memory!)
  }
  yield* g.trashMany([...selected], 'game')
}
