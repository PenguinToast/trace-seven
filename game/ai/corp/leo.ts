import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, has, isAgenda, plan, skip, spec } from '../shared.ts'
import { iceThreat } from './defense.ts'

// Losing a rezzed layer opens this route on every subsequent run. Prefer
// a replaceable root card or ice that the installed rig already beats.
export function bioroidCost(x: Context, s: Server, f: Face) {
  const replacement = (spec(f).cost ?? 0) / 2
  return replacement + (spec(f).type === 'ice' ? iceThreat(x, f, s) : 1)
}

export function leoStop(x: Context) {
  const { v } = x, { corp, runner } = v
  const s = x.server(v.run?.server)
  // Another ability can open an earlier window. Let the ice fire or
  // collect its tax before deciding whether to spend this once-per-turn stop.
  if (!s || v.window !== 'approach-server') return skip
  const gate = s.root.find(f => f.id === 'manegarm_skunkworks')
  if (gate && (gate.rezzed || v.actions.some(a => a.kind === 'rez' && a.card === gate.uid)) &&
      runner.clicks < 2 && runner.credits + (v.run?.credits ?? 0) < 5)
    return skip
  if (s.root.some(isAgenda) || (s.id === 'archives' && corp.discard.some(isAgenda)))
    return plan(15, 'Spend a bioroid to keep the Runner from reaching a known agenda.')

  // Denying one random access is rarely worth opening a central server,
  // especially if the Runner can retry or attack a scoring remote next.
  if (runner.clicks && x.roots.some(isAgenda)) return skip
  const remaining = runner.goal - runner.points
  if (s.id === 'hq') {
    const agendas = corp.hand.filter(isAgenda)
    const winning = agendas.some(f => (spec(f).points ?? 0) >= remaining)
    if (!winning && agendas.length * 2 < corp.hand.length) return skip
    if (!agendas.length || (!winning && !has(v.rig, 'docklands_pass'))) return skip
  } else if (s.id === 'rd') {
    if (remaining > 2 || !corp.deck) return skip
  } else return skip
  const candidates = [...s.ice, ...s.root].filter(f => f.rezzed && spec(f).subtypes.includes('bioroid'))
  const cheap = candidates.some(f => bioroidCost(x, s, f) <= 3)
  const multiple = s.id === 'hq' ? has(v.rig, 'docklands_pass')
    : counters(v.rig.find(f => f.id === 'conduit'), 'virus') >= 2
  if (!runner.clicks || (cheap && multiple))
    return plan(15, 'Spend a bioroid to deny this dangerous central access.')
  return skip
}
