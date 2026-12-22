import { cards } from '../../catalog.ts'
import { projectedAccesses } from '../../engine/accessHints.ts'
import { cardHints } from '../../registry.ts'
import type { Face, Server, View } from '../../types.ts'
import { estimates } from '../native.ts'
import { remainingDeck } from '../remaining.ts'
import { isAgenda, stealValue } from '../shared.ts'
import { combinations } from '../drawOdds.ts'

function remaining(v: View, affordable?: (id: string) => boolean, known?: readonly string[]) {
  const pool = remainingDeck(v)
  if (!pool) return
  for (const id of known ?? []) {
    if (!id) continue
    if (!pool[id]) return
    pool[id]--
  }
  const points: number[] = []
  for (const [id, count] of Object.entries(pool)) {
    if (cards[id]?.type === 'agenda' && (!affordable || affordable(id)))
      for (let i = 0; i < count; i++) points.push(stealValue(id))
  }
  return points
}

// Deep Dive reveals eight but offers only the best one or two steals.
// Count samples by their highest-ranked unknown agendas. Once the second
// is fixed, any lower-ranked cards can fill the rest of the sample.
export function divePrizes(v: View, top: readonly string[], picks: number, eligible: (id: string) => boolean) {
  const known = top.slice(0, 8).filter(Boolean)
  const fixed = known.filter(id => cards[id].type === 'agenda' && eligible(id)).map(id => stealValue(id))
  const size = v.corp.deck - top.filter(Boolean).length
  const draws = Math.min(8, v.corp.deck) - known.length
  const points = remaining(v, eligible, top) ?? []
  const need = v.runner.goal - v.runner.points
  const result = estimates?.dive(size, draws, need, points, picks, fixed)
  if (result) return result
  points.sort((a, b) => b - a)
  const blanks = size - points.length
  const total = combinations(size, draws)
  const tail = Array<number>(need + 1).fill(0)
  function count(ways: number, first = 0, second = 0) {
    if (!ways) return
    const best = [...fixed, first, second].sort((a, b) => b - a)
    const prize = best[0] + (picks === 2 ? best[1] : 0)
    for (let k = 1; k < tail.length && k <= prize; k++) tail[k] += ways
  }
  count(combinations(blanks, draws))
  for (let i = 0; i < points.length; i++) {
    count(combinations(picks === 1 ? size - i - 1 : blanks, draws - 1), points[i])
    if (picks === 2) for (let j = 0; j < i; j++)
      count(combinations(size - i - 1, draws - 2), points[j], points[i])
  }
  return tail.map((ways, k) => k ? ways / total : 1)
}

// Conditional on a normal breach and the Runner taking every eligible agenda.
// In a payment window an unaffordable card still occupies a draw.
// Count unordered samples without replacement. Several smaller agendas
// can combine for the win even when none wins on its own.
export function agendaRisk(v: View, s: Server, accesses: number, removed?: Face, affordable?: (id: string) => boolean, top?: readonly string[]) {
  if (v.side !== 'corp') return
  const need = v.runner.goal - v.runner.points
  const value = (f: Face) => stealValue(f.id!, s.id === 'archives')
  const eligible = (f: Face) => isAgenda(f) && (!affordable || affordable(f.id!))
  if (s.id !== 'hq' && s.id !== 'rd') {
    const exposed = s.id === 'archives' ? [...s.root, ...v.corp.discard] : s.root
    const agendas = exposed.filter(eligible)
    return { hit: Number(agendas.length > 0), win: Number(agendas.reduce((n, f) => n + value(f), 0) >= need) }
  }
  if (s.id === 'hq') {
    const hand = v.corp.hand.filter(f => f.uid !== removed?.uid)
    return sample(hand.length, Math.min(hand.length, accesses), hand.filter(eligible).map(value), need)
  }
  const draws = Math.min(v.corp.deck, accesses)
  if (!draws) return { hit: 0, win: 0 }
  // Known cards below the access window are unavailable in the random
  // sample too. A gap in a filtered menu still consumes an unknown draw.
  const fixed = top?.slice(0, draws).filter(Boolean) ?? []
  const prizes = fixed.filter(id => cards[id].type === 'agenda' && (!affordable || affordable(id)))
  const left = need - prizes.reduce((n, id) => n + stealValue(id), 0)
  if (left <= 0 || draws === fixed.length) return { hit: Number(!!prizes.length), win: Number(left <= 0) }
  const points = remaining(v, affordable, top)
  if (!points) return
  const unknown = sample(v.corp.deck - (top?.filter(Boolean).length ?? 0), draws - fixed.length, points, left)
  return prizes.length ? { ...unknown, hit: 1 } : unknown
}

function sample(size: number, draws: number, points: number[], need: number) {
  if (!draws) return { hit: 0, win: 0 }
  const result = estimates?.breach(size, draws, need, points)
  if (result) return result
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

// An alternate breach attacks this server's ice but accesses a different pile.
// It replaces the normal breach and doesn't stack with another run ability.
export function alternateAccesses(v: View, s: Server, points = v.corp.points, pile = 'rd') {
  let count = 0
  for (const f of v.rig) {
    const via = cardHints[f.id!]?.alternateAccess
    if (!via || via.breach !== pile || f.suppressed || f.facedown || via.from !== s.id) continue
    if (v.run && v.runSource?.uid !== f.uid) continue
    const bonus = Math.max(points, v.runner.points) >= (via.threat ?? 0) ? via.bonus : 0
    const hq = pile === 'hq' && v.servers.find(t => t.id === 'hq')
    count = Math.max(count, hq ? projectedAccesses(v, hq, cardHints, 1, {
      via: f.id!, credits: v.runner.credits, usable: () => true,
    }) : 1 + bonus)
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
