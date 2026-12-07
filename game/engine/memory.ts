import { after, follow } from './effects.ts'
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

type Memory = { g: Game; excess: number; selected: Piece[] }

export function* enforceMemory(g: Game): Flow {
  const excess = g.memory() - g.maxMemory()
  if (excess > 0) return yield* selectProgram({ g, excess, selected: [] })
}

function* selectProgram(data: Memory): Flow {
  const { g, excess, selected } = data
  const smallest = Math.min(...selected.map(p => p.card.memory!))
  const remaining = g.rig.filter(p => (printed(p)?.memory ?? 0) > 0 && !selected.includes(p))
  const valid = remaining.filter(p => canCompleteSelection(remaining, p, excess, smallest))
  const pick = g.pick('runner', msg('Free memory · Trash a program'), valid, false, undefined, { purpose: 'trash' })
  return yield* follow(pick, selectedProgram, data)
}

const selectedProgram = after('memory', 'selected-program', function* (data: Memory, program?: Piece): Flow {
  if (!program) throw Error('No legal selection to free memory')
  data.selected.push(program)
  data.excess -= program.card.memory!
  if (data.excess > 0) return yield* selectProgram(data)
  return yield* data.g.trashMany(data.selected, 'game')
})
