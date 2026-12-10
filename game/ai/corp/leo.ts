import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, has, isAgenda, plan, skip, spec } from '../shared.ts'
import { bioroidClicks, iceThreat } from './defense.ts'

// Losing a rezzed layer opens this route on every subsequent run. Prefer
// a replaceable root card or ice that the installed rig already beats.
export function bioroidCost(x: Context, s: Server, f: Face) {
  const replacement = (spec(f).cost ?? 0) / 2
  if (spec(f).type !== 'ice') return replacement + 1
  const retry = x.opponent?.list && x.v.runner.clicks > 0 && s.root.some(isAgenda)
  // On a retry all subroutines refresh. Preserve mandatory clicks
  // before considering the replacement cost of the sacrificed layer.
  const clicks = retry ? bioroidClicks(x, s, f)?.single ?? 0 : 0
  return replacement + iceThreat(x, f, s) + 10 * clicks
}

export function leoStop(x: Context, subtype: string) {
  const { v } = x, { corp, runner } = v
  const s = x.server(v.run?.server)
  // Another ability can open an earlier window. Let the ice fire or
  // collect its tax before deciding whether to spend this once-per-turn stop.
  if (!s || v.window !== 'approach-server') return skip
  if (s.root.some(isAgenda) || (s.id === 'archives' && corp.discard.some(isAgenda)))
    return plan(15, 'Stop the run to keep the Runner from reaching a known agenda.')
  if (x.opponent?.list && (s.id === 'rd' || s.id === 'hq') && x.strategy.breach(s)?.win === 1)
    return plan(15, 'Stop the winning breach before the Runner reaches the known points.')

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
  const candidates = [...s.ice, ...s.root].filter(f => f.rezzed && spec(f).subtypes.includes(subtype))
  const cheap = candidates.some(f => bioroidCost(x, s, f) <= 3)
  const multiple = s.id === 'hq' ? has(v.rig, 'docklands_pass')
    : counters(v.rig.find(f => f.id === 'conduit'), 'virus') >= 2
  if (!runner.clicks || (cheap && multiple))
    return plan(15, 'End the run to deny this dangerous central access.')
  return skip
}
