// Observe the first Runner turn each agenda spends installed. Physical
// identities stay in the evaluator. Forecasts use only the Corp seat.
import { context } from '../ai/context.ts'
import { gripAnswerRisk, scoringDefense } from '../ai/corp/defense.ts'
import { defaultServer } from '../ai/corp/scoring.ts'
import type { Memory } from '../ai/memory.ts'
import type { OpponentList } from '../ai/opponent.ts'
import { isAgenda, remote, spec } from '../ai/shared.ts'
import type { Match } from '../engine.ts'
import type { Piece } from '../engine/api.ts'
import type { Action, View } from '../types.ts'

function exposure(g: Match, site: string, agenda: Piece, memory: Memory, list: OpponentList) {
  const v = g.project('corp')
  const x = context(v, 'hard', memory, list)
  const s = x.server(site)!
  return {
    turn: g.turn, site, agenda: agenda.id, ice: s.ice.map(t => t.id),
    bank: v.corp.credits, runnerCredits: v.runner.credits,
    ...scoringDefense(x, s, v.corp.credits),
    gripRisk: s.ice.length === 1 ? gripAnswerRisk(x, s.ice[0], s) : undefined,
    contested: false, stolen: false, scored: false,
    runnerAfter: undefined as number | undefined,
    followUp: undefined as string | undefined,
  }
}

export function remoteReview(list: OpponentList) {
  const windows = new Map<Piece, ReturnType<typeof exposure>>()
  const beforeSteal = new Map<Piece, Set<Piece>>()
  let choices = 0, missedStops = 0
  function action(v: View, a: Action, g: Match, memory: Memory) {
    // Compare legal alternatives on the same server at the moment
    // of placement. Later draws and future rez funds do not count.
    if (v.side === 'corp' && v.phase === 'action' && a.kind === 'play' && a.server &&
        !a.secondary && v.corp.hand.some(isAgenda)) {
      const x = context(v, 'hard', memory, list)
      const site = a.server === 'new' ? defaultServer : x.server(a.server)
      if (site && remote(site) && spec(x.face(a.card))?.type === 'ice') {
        const options = v.actions.filter(t => t.kind === 'play' && t.server === a.server &&
          !t.secondary && spec(x.face(t.card))?.type === 'ice')
        const stops = (t: Action) => scoringDefense(x, { ...site, ice: [...site.ice, x.face(t.card)!] },
          t.poolAfter ?? v.corp.credits - site.ice.length).stop
        if (options.length > 1) {
          choices++
          if (!stops(a) && options.some(stops)) missedStops++
        }
      }
    }
    if (v.active === 'corp' && g.active === 'runner') {
      for (const s of g.servers) for (const target of s.root) {
        if (target.card.type === 'agenda' && !windows.has(target))
          windows.set(target, exposure(g, s.id, target, memory, list))
      }
    }
    for (const [target, w] of windows) {
      if (g.turn === w.turn && g.active === 'runner') {
        if (g.run?.server === w.site || v.run?.server === w.site) w.contested = true
        if (!w.stolen && g.runner.scored.includes(target)) {
          w.stolen = true
          beforeSteal.set(target, new Set(g.corp.scored))
        }
      }
      // Net bank after the whole Runner turn includes run rewards and
      // clicks spent rebuilding. A game-ending steal has no next turn.
      if (g.active !== 'corp' || g.turn <= w.turn || g.turn > w.turn + 2) continue
      if (g.turn === w.turn + 1) {
        w.runnerAfter ??= g.runner.credits
        if (g.corp.scored.includes(target)) w.scored = true
      }
      const prior = beforeSteal.get(target)
      if (prior && !w.followUp)
        w.followUp = g.corp.scored.find(t => t !== target && t.card.type === 'agenda' && !prior.has(t))?.id
    }
  }
  return { action, finish: () => ({ choices, missedStops, windows: [...windows.values()] }) }
}
