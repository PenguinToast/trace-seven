import { cards } from '../../catalog.ts'
import type { Face, Server, View } from '../../types.ts'
import { counters, has, isAgenda, spec } from '../shared.ts'

function combinations(n: number, k: number) {
  if (k < 0 || k > n) return 0
  let count = 1
  for (let i = 1; i <= Math.min(k, n - k); i++) count = count * (n - i + 1) / i
  return count
}

function stealValue(id: string, archives = false) {
  if (id === 'project_vacheron' && !archives) return 0
  return (cards[id].points ?? 0) - Number(id === 'let_them_dream')
}

// Recover the multiset, never the order. Incomplete lists and scripted
// positions with extra cards can make this unknowable from the seat.
function remaining(v: View) {
  if (!v.decklist) return
  const pool = { ...v.decklist }
  const c = v.corp
  const outside = [...c.hand, ...c.discard, ...c.scored, ...c.other, ...v.runner.scored, ...v.rig,
    ...v.servers.flatMap(s => [...s.root, ...s.ice])]
  for (const f of outside) {
    if (f.hosted) outside.push(...f.hosted)
    if (f.id && spec(f)?.side === 'corp') {
      if (!pool[f.id]) return
      pool[f.id]--
    }
  }
  let size = 0
  const points: number[] = []
  for (const [id, count] of Object.entries(pool)) {
    size += count
    if (cards[id]?.type === 'agenda')
      for (let i = 0; i < count; i++) points.push(stealValue(id))
  }
  if (size === c.deck) return points
}

// Conditional on a normal breach and the Runner taking every agenda.
// Count unordered samples without replacement. Several smaller agendas
// can combine for the win even when none wins on its own.
export function agendaRisk(v: View, s: Server, accesses: number, removed?: Face) {
  if (v.side !== 'corp') return
  const need = v.runner.goal - v.runner.points
  const value = (f: Face) => stealValue(f.id!, s.id === 'archives')
  if (s.id !== 'hq' && s.id !== 'rd') {
    const exposed = s.id === 'archives' ? [...s.root, ...v.corp.discard] : s.root
    const agendas = exposed.filter(isAgenda)
    return { hit: Number(agendas.length > 0), win: Number(agendas.reduce((n, f) => n + value(f), 0) >= need) }
  }
  const hand = v.corp.hand.filter(f => f.uid !== removed?.uid)
  const size = s.id === 'hq' ? hand.length : v.corp.deck
  const draws = Math.min(size, accesses)
  if (!draws) return { hit: 0, win: 0 }
  const points = s.id === 'hq' ? hand.filter(isAgenda).map(value) : remaining(v)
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

// Estimate the next ordinary central run from public tools. Sources in
// an unseen grip don't count. A declared event can replace a Conduit run.
export function centralAccesses(v: View, s: Server) {
  const hq = s.id === 'hq'
  const live = v.run?.server === s.id
  const source = live ? v.runSource?.id : undefined
  const available = (f: Face) => !live || !f.turnLimits?.[0]?.used
  const id = v.runner.identity
  let count = 1
  if (id.id === 'mercury_chrome_libertador' && !id.suppressed && available(id) && !s.ice.length) count++
  const system = hq ? 'switchboard' : 'index'
  const systems = v.heist?.systems
  if (systems?.runner.includes(system) && (!live || !systems.used.includes(system))) count++
  let conduit = 0
  for (const f of v.rig) {
    const power = counters(f, 'power')
    if (f.id === 'the_twinning') count += Math.min(2, power)
    if (f.id === 'rotary' || (f.id === 'manuel_lattes_de_moura' && v.runner.tags)) count++
    if (hq) {
      if (f.id === 'docklands_pass' && available(f)) count++
      if (f.id === 'virtuoso' && s.marked && available(f)) count++
      if (f.id === 'cupellation' && f.hosted?.length && v.runner.credits) count += 2
    } else {
      if (f.id === 'conduit' && (!live || v.runSource?.uid === f.uid)) conduit = Math.max(conduit, counters(f, 'virus'))
      if (f.id === 'devadatta_drone' && power) count++
      if (f.id === 'wake_implant_v2a_jrj') count += Math.min(3, power)
    }
  }
  if (source === 'jailbreak' || (hq ? source === 'eye_for_an_eye' : source === 'trick_shot')) count++
  if (hq && source === 'tailgate') count += 2
  if (!hq && source === 'finality') count += 3
  count += conduit
  if (!hq && count > 1 && has(v.rig, 'pretty_mary_da_silva')) count++
  return count
}
