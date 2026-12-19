import { reply, ask } from './effects.ts'
import { msg } from './messages.ts'
import { def, printed } from './pieces.ts'
import type { Flow, Game, Piece } from './api.ts'

export function programMemory(g: Game, p: Piece, host = p.host) {
  if (host?.faceup && def(host).freeHostedMemory || def(p).memoryWaived?.(g)) return 0
  const memory = (p.card.memory ?? 0) + (def(p).extraMemory?.(p) || 0)
  if (!memory) return 0
  const type = p.card.subtypes.includes('caissa') ? 'caissa' : p.card.subtypes.includes('virus') ? 'virus' : undefined
  if (!type) return memory
  let reserved = g.mod(type + 'Memory', undefined, 'runner')
  for (const t of g.rig) {
    if (t === p || reserved <= 0) break
    if (t.faceup && t.card.subtypes.includes(type) && !def(t).memoryWaived?.(g) && !(t.host?.faceup && def(t.host).freeHostedMemory))
      reserved -= t.card.memory ?? 0
  }
  return Math.max(0, memory - Math.max(0, reserved))
}

// Unused restricted MU still counts for card text referring to all unused MU.
export function unusedMemory(g: Game) {
  const restricted = g.mod('virusMemory', undefined, 'runner') + g.mod('caissaMemory', undefined, 'runner')
  if (!restricted) return g.maxMemory() - g.memory()
  const occupied = g.rig.reduce((total, t) => total + (printed(t) &&
    !(t.host?.faceup && def(t.host).freeHostedMemory) && !def(t).memoryWaived?.(g) ? t.card.memory || 0 : 0), 0)
  return g.maxMemory() + restricted - occupied
}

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

const selectedProgram = reply(function* (data: Memory, program?: Piece): Flow {
  if (!program) throw Error('No legal selection to free memory')
  data.selected.push(program)
  data.excess -= program.card.memory!
  if (data.excess > 0) return yield* selectProgram(data)
  return yield* data.g.trashMany(data.selected, 'game')
})

const selectProgram = ask({ choose: 'free-memory' }, (data: Memory) => {
  const { g, excess, selected } = data
  const smallest = Math.min(...selected.map(p => p.card.memory!))
  const remaining = g.rig.filter(p => printed(p) && programMemory(g, p) > 0 && !selected.includes(p))
  const valid = remaining.filter(p => canCompleteSelection(remaining, p, excess, smallest))
  return g.pick('runner', msg('Free memory · Trash a program'), valid, false, undefined, { purpose: 'trash' })
}, selectedProgram)
