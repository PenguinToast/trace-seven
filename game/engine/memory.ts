import { reply, ask } from './effects.ts'
import { msg } from './messages.ts'
import { def, printed } from './pieces.ts'
import type { Flow, Game, Piece } from './api.ts'

type Pool = 'virus' | 'caissa' | 'utility'
export function reservedMemory(g: Game, pool: Pool) {
  return Math.max(0, g.mod(pool + 'Memory', undefined, 'runner') - (g.flags[pool + 'MemoryPenalty'] || 0))
}

export function memoryPenalty(g: Game) {
  let penalty = g.flags.memoryPenalty || 0
  // If restricted MU disappears, the remaining penalty affects ordinary MU.
  if (penalty) for (const pool of ['virus', 'caissa', 'utility']) {
    const assigned = g.flags[pool + 'MemoryPenalty']
    if (assigned) penalty -= Math.min(assigned, g.mod(pool + 'Memory', undefined, 'runner'))
  }
  return penalty
}

const size = (p: Piece) => (p.card.memory || 0) + (def(p).extraMemory?.(p) || 0)
const pool = (p: Piece): Pool | undefined =>
  p.card.subtypes.includes('caissa') ? 'caissa' : p.card.subtypes.includes('virus') ? 'virus' :
  p.card.subtypes.includes('icebreaker') ? undefined : 'utility'

export function programMemory(g: Game, p: Piece, host = p.host) {
  if (host?.faceup && def(host).freeHostedMemory || def(p).memoryWaived?.(g)) return 0
  const memory = size(p)
  if (!memory) return 0
  const type = pool(p)
  if (!type) return memory
  const utility = type === 'virus' ? 0 : reservedMemory(g, 'utility')
  if (utility) return utilityAllocation(g, p, memory, utility)
  if (type === 'utility') return memory
  let reserved = reservedMemory(g, type)
  for (const t of g.rig) {
    if (t === p || reserved <= 0) break
    if (t.faceup && t.card.subtypes.includes(type) && !def(t).memoryWaived?.(g) && !(t.host?.faceup && def(t.host).freeHostedMemory))
      reserved -= size(t)
  }
  return Math.max(0, memory - Math.max(0, reserved))
}

// Knight can use only Caïssa MU. Other chess pieces can use either
// restricted pool. Charge each incoming program the increase in ordinary
// MU after assigning the most constrained programs first.
function utilityAllocation(g: Game, p: Piece, memory: number, utility: number) {
  let chess = reservedMemory(g, 'caissa')
  let flexible = 0
  const allocate = (t: Piece, amount: number) => {
    const type = pool(t)
    if (type === 'utility') utility -= amount
    if (type === 'caissa') {
      if (t.card.subtypes.includes('icebreaker') || t.card.subtypes.includes('virus')) chess -= amount
      else flexible += amount
    }
  }
  const ordinary = () => Math.max(0, -chess) + Math.max(0, -utility) +
    Math.max(0, flexible - Math.max(0, chess) - Math.max(0, utility))
  for (const t of g.rig) {
    if (t === p) break
    if (printed(t) && !def(t).memoryWaived?.(g) && !(t.host?.faceup && def(t.host).freeHostedMemory))
      allocate(t, size(t))
  }
  const before = ordinary()
  allocate(p, memory)
  return ordinary() - before
}

// Unused restricted MU still counts for card text referring to all unused MU.
export function unusedMemory(g: Game) {
  const restricted = reservedMemory(g, 'virus') + reservedMemory(g, 'caissa') + reservedMemory(g, 'utility')
  if (!restricted) return g.maxMemory() - g.memory()
  const occupied = g.rig.reduce((total, t) => total + (printed(t) &&
    !(t.host?.faceup && def(t.host).freeHostedMemory) && !def(t).memoryWaived?.(g) ? size(t) : 0), 0)
  return g.maxMemory() + restricted - occupied
}

// When a restricted program goes away, its slots can be reassigned.
// A pool can therefore free at most its current use of unrestricted MU.
type Group = { programs: Piece[]; cap: number }
function groups(g: Game) {
  const result = new Map<Pool | undefined, Group>()
  for (const p of g.rig) {
    if (!printed(p) || !size(p) || def(p).memoryWaived?.(g) ||
        p.host?.faceup && def(p.host).freeHostedMemory) continue
    const type = pool(p)
    let group = result.get(type)
    if (!group) result.set(type, group = { programs: [], cap: 0 })
    group.programs.push(p)
    group.cap += programMemory(g, p)
  }
  return [...result.values()].filter(group => group.cap)
}
const total = (ps: Piece[]) => ps.reduce((sum, p) => sum + size(p), 0)
const freed = (group: Group, selected: Piece[]) =>
  Math.min(group.cap, total(group.programs.filter(p => selected.includes(p))))

// CR 10.3.1e requires a minimal set. For each achievable amount of
// free MU, keep the largest possible contribution of the least necessary
// card. Taking even that card out must leave too little free MU.
function canCompleteSelection(groups: Group[], required: Piece[], needed: number) {
  let totals = new Map([[0, Infinity]])
  for (const { programs, cap } of groups) {
    const mandatory = programs.filter(p => required.includes(p))
    const subsets = new Map([[total(mandatory), Math.min(...mandatory.map(size))]])
    for (const p of programs) {
      if (required.includes(p)) continue
      const mu = size(p)
      for (const [n, smallest] of [...subsets]) {
        if (n >= cap || n >= needed) continue
        subsets.set(n + mu, Math.max(subsets.get(n + mu) ?? 0, Math.min(smallest, mu)))
      }
    }
    const next = new Map<number, number>()
    for (const [sum, smallest] of totals) for (const [n, minSize] of subsets) {
      const available = sum + Math.min(n, cap)
      const contribution = Math.min(smallest, minSize - Math.max(0, n - cap))
      if (contribution > 0 && available - contribution < needed)
        next.set(available, Math.max(next.get(available) ?? 0, contribution))
    }
    totals = next
  }
  return [...totals.keys()].some(sum => sum >= needed)
}

type Memory = { g: Game; excess: number; selected: Piece[] }

export function* enforceMemory(g: Game): Flow {
  const excess = g.memory() - g.maxMemory()
  if (excess > 0) return yield* selectProgram({ g, excess, selected: [] })
}

const selectedProgram = reply(function* (data: Memory, program?: Piece): Flow {
  if (!program) throw Error('No legal selection to free memory')
  const group = groups(data.g).find(value => value.programs.includes(program))!
  const before = freed(group, data.selected)
  data.selected.push(program)
  data.excess -= freed(group, data.selected) - before
  if (data.excess > 0) return yield* selectProgram(data)
  return yield* data.g.trashMany(data.selected, 'game')
})

const selectProgram = ask({ choose: 'free-memory' }, (data: Memory) => {
  const { g, excess, selected } = data
  const pools = groups(g)
  const needed = excess + pools.reduce((n, group) => n + freed(group, selected), 0)
  const valid = g.rig.filter(p => !selected.includes(p) && pools.some(group => group.programs.includes(p)) &&
    canCompleteSelection(pools, [...selected, p], needed))
  return g.pick('runner', msg('Free memory · Trash a program'), valid, false, undefined, { purpose: 'trash' })
}, selectedProgram)
