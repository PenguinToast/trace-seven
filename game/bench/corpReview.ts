import { cards } from '../catalog.ts'
import { isAgenda, remote } from '../ai/shared.ts'
import type { Match } from '../engine.ts'
import type { Action, View } from '../types.ts'

// Count completed decisions outside the pilots. An HQ backlog or an open
// central on the last steal is a lead for replay review, not a cause.
export function corpReview() {
  let placed = 0, rezzed = 0, installed = 0, declined = 0, flooded = 0, waiting = 0
  function action(v: View, a: Action) {
    if (v.side !== 'corp') return
    const type = a.id && cards[a.id]?.type
    if (a.kind === 'play' && a.server) {
      if (type === 'ice') placed++
      if (type === 'agenda') installed++
    }
    if (a.kind === 'rez' && type === 'ice') rezzed++
    if (v.phase === 'approach-ice' && a.kind === 'continue' &&
        v.actions.some(t => t.kind === 'rez' && t.card === v.run?.ice)) declined++
  }
  function endTurn(g: Match) {
    const n = g.corp.hand.filter(f => f.card.type === 'agenda').length
    if (n >= 2 && 2 * n >= g.corp.hand.length) flooded++
    if (n && !g.servers.some(s => s.root.some(f => f.card.type === 'agenda'))) waiting++
  }
  function finish(g: Match) {
    const v = g.project('corp')
    const source = v.agendaWin?.from
    const site = v.servers.find(s => s.id === source)
    return {
      placed, rezzed, installed, declined, flooded, waiting,
      condition: v.winCondition, source: source?.startsWith('remote') ? 'remote' : source,
      layers: site?.ice.length, active: site?.ice.filter(t => t.rezzed).length,
      corpPoints: v.corp.points, runnerPoints: v.runner.points, credits: v.corp.credits,
      agendas: v.corp.hand.filter(isAgenda).length, deployed: v.servers.some(s => remote(s) && s.root.some(isAgenda)),
    }
  }
  return { action, endTurn, finish }
}
