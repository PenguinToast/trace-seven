import { cards } from '../../catalog.ts'
import { projectedAccesses } from '../../engine/accessHints.ts'
import { cardHints } from '../../registry.ts'
import type { Face, Server, View } from '../../types.ts'
import { remainingDeck } from '../remaining.ts'
import { isAgenda, stealValue } from '../shared.ts'

function combinations(n: number, k: number) {
  if (k < 0 || k > n) return 0
  let count = 1
  for (let i = 1; i <= Math.min(k, n - k); i++) count = count * (n - i + 1) / i
  return count
}

function remaining(v: View, affordable?: (id: string) => boolean) {
  const pool = remainingDeck(v)
  if (!pool) return
  const points: number[] = []
  for (const [id, count] of Object.entries(pool)) {
    if (cards[id]?.type === 'agenda' && (!affordable || affordable(id)))
      for (let i = 0; i < count; i++) points.push(stealValue(id))
  }
  return points
}

// Conditional on a normal breach and the Runner taking every eligible agenda.
// In a payment window an unaffordable card still occupies a draw.
// Count unordered samples without replacement. Several smaller agendas
// can combine for the win even when none wins on its own.
export function agendaRisk(v: View, s: Server, accesses: number, removed?: Face, affordable?: (id: string) => boolean) {
  if (v.side !== 'corp') return
  const need = v.runner.goal - v.runner.points
  const value = (f: Face) => stealValue(f.id!, s.id === 'archives')
  const eligible = (f: Face) => isAgenda(f) && (!affordable || affordable(f.id!))
  if (s.id !== 'hq' && s.id !== 'rd') {
    const exposed = s.id === 'archives' ? [...s.root, ...v.corp.discard] : s.root
    const agendas = exposed.filter(eligible)
    return { hit: Number(agendas.length > 0), win: Number(agendas.reduce((n, f) => n + value(f), 0) >= need) }
  }
  const hand = v.corp.hand.filter(f => f.uid !== removed?.uid)
  const size = s.id === 'hq' ? hand.length : v.corp.deck
  const draws = Math.min(size, accesses)
  if (!draws) return { hit: 0, win: 0 }
  const points = s.id === 'hq' ? hand.filter(eligible).map(value) : remaining(v, affordable)
  if (!points) return
  const blanks = size - points.length
  const total = combinations(size, draws)
  const hit = 1 - combinations(blanks, draws) / total
  if (draws === 1) return { hit, win: points.filter(p => p >= need).length / size }
  if (need <= 1 && points.every(p => p > 0)) return { hit, win: hit }
  if (points.reduce((n, p) => n + p, 0) < need) return { hit, win: 0 }

  // ways[k][p] counts subsets of k agendas worth p points, with all
  // winning totals collapsed into the final column. Fill the rest with blanks.
  const ways = Array.from({ length: Math.min(draws, points.length) + 1 }, () => Array<number>(need + 1).fill(0))
  ways[0][0] = 1
  for (const p of points)
    for (let k = ways.length - 1; k > 0; k--)
      for (let n = 0; n <= need; n++) ways[k][Math.min(need, n + p)] += ways[k - 1][n]
  const wins = ways.reduce((n, row, k) => n + row[need] * combinations(blanks, draws - k), 0)
  return { hit, win: wins / total }
}

// An alternate breach attacks this server's ice but accesses R&D.
// It replaces the normal breach and doesn't stack with another run ability.
export function alternateAccesses(v: View, s: Server, points = v.corp.points) {
  let count = 0
  for (const f of v.rig) {
    const via = cardHints[f.id!]?.alternateAccess
    if (!via || f.suppressed || f.facedown || via.from !== s.id) continue
    if (v.run && v.runSource?.uid !== f.uid) continue
    const bonus = Math.max(points, v.runner.points) >= (via.threat ?? 0) ? via.bonus : 0
    count = Math.max(count, 1 + bonus)
  }
  return count
}

// Estimate the next ordinary central run from public tools. Sources in
// an unseen grip don't count. A declared event can replace a Conduit run.
export function centralAccesses(v: View, s: Server) {
  const live = v.run?.server === s.id
  const system = s.id === 'hq' ? 'switchboard' : 'index'
  const systems = v.heist?.systems
  const bonus = systems?.runner.includes(system) && (!live || !systems.used.includes(system))
  return projectedAccesses(v, s, cardHints, bonus ? 2 : 1)
}
