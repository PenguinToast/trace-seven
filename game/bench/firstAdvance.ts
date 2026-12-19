import { decide, type Memory } from '../ai.ts'
import { context } from '../ai/context.ts'
import { scoringDefense } from '../ai/corp/defense.ts'
import { revealRisk } from '../ai/corp/revealRisk.ts'
import { incomeOnAdvance } from '../ai/corp/scoring.ts'
import { cards, type Deck } from '../catalog.ts'
import { Match } from '../engine.ts'
import type { Piece } from '../engine/api.ts'
import { policyRoll } from '../policyRoll.ts'
import type { Side } from '../types.ts'

// Use the historical pilot's own reason to distinguish a discretionary
// advance from one needed to finish the first score. Don't let a rejected
// decision enter its memory. Restore the full menu at each new decision.
const discretionary = (p: ReturnType<typeof decide>) =>
  p.action.kind === 'advance' && p.reason.startsWith('Advance now to score and install')
function hold(pilot: typeof decide, [view, level, memory, ...args]: Parameters<typeof decide>) {
  while (view.actions.some(a => a.kind === 'advance')) {
    const probe = pilot(view, level, structuredClone(memory), ...args)
    if (!discretionary(probe)) break
    view = { ...view, actions: view.actions.filter(a => a.key !== probe.action.key) }
  }
  return pilot(view, level, memory, ...args)
}

export function firstAdvance(seed: string, c: Deck, r: Deck, baseline: typeof decide, older: typeof decide) {
  let at = -1, turn = 0, server = '', uid = ''
  let start: { agenda: string; requirement: number; counters: number; ice: string[]; bank: number[]; risk: number } | undefined
  function play(branch: 'older' | 'advance' | 'hold' | 'fromDecision' | 'current') {
    const g = new Match(seed, c, r)
    const memory: Record<Side, Memory> = { corp: {}, runner: {} }, shadow: Memory = {}
    const stats = { run: false, setup: [] as string[], installedBeforeRun: 0, installsAtSteal: [] as string[], stolen: false,
      scored: false, clicksLeft: 0, follow: '', followStolen: false, followScored: false }
    let first: Piece | undefined, second: Piece | undefined, move = ''
    for (let k = 0; !g.winner && k <= 4000; k++) {
      const side = g.actingSeat, v = g.project(side), roll = policyRoll(seed, v, g.decisionNumber)
      const args: Parameters<typeof decide> = [v, 2, memory[side], side === 'corp' ? r.cards : c.cards, true, roll]
      const current = branch === 'current' || (branch === 'fromDecision' && k >= at)
      const corp = current ? decide : branch === 'older' || branch === 'fromDecision' ? older : baseline
      const { action: a, reason } = side === 'runner' ? older(...args)
        : branch === 'hold' && k >= at && v.active === 'corp' && v.turn === turn ? hold(baseline, args) : corp(...args)
      if (process.env.TRACE) console.error(seed, branch, k, v.turn, side, v.corp.credits, v.runner.credits, a.label, reason)
      if (branch === 'older' && at < 0 && side === 'corp') {
        const probe = baseline(v, 2, shadow, r.cards, true, roll)
        if (probe.action.key !== a.key) {
          if (!discretionary(probe)) return
          at = k
          turn = v.turn
          uid = probe.action.card!
          const site = v.servers.find(s => s.root.some(f => f.uid === uid))!
          const f = site.root.find(t => t.uid === uid)!
          server = site.id
          const x = context(v, 2, shadow, r.cards, true)
          const funds = v.corp.credits - 1 + (f.counters?.advancement ? 0 : incomeOnAdvance(x))
          start = { agenda: f.id!, requirement: (f.advancement ?? cards[f.id!].advancement)!,
            counters: f.counters?.advancement ?? 0, ice: site.ice.map(i => i.id!),
            bank: [v.corp.credits, v.runner.credits],
            risk: revealRisk(x, site, f, scoringDefense(x, site, funds), funds, 1) }
        }
      }
      // Current plays the whole deal independently and can diverge earlier.
      // Only compare the same actual copy on the branches with a shared start.
      if (k === at && branch !== 'current') {
        first = g.servers.flatMap(s => s.root).find(f => f.uid === uid)
        if (!first) throw Error('Divergent position at ' + seed)
        move = a.label
      }
      if (first && v.turn === turn && side === 'runner' && v.active === 'runner') {
        // Count ordinary installs, with the prefix before the first run on this server.
        if (v.phase === 'action' && a.kind === 'play' && a.id &&
            ['program', 'hardware', 'resource'].includes(cards[a.id].type)) stats.setup.push(a.id)
        if (!stats.run && v.run?.server === server) {
          stats.run = true
          stats.installedBeforeRun = stats.setup.length
        }
        if (v.run?.server === server && a.access === 'steal') {
          stats.stolen = true
          const installed = g.installed('runner').filter(t => t.installed === g.serial)
          stats.installsAtSteal = [...new Set([...stats.setup, ...installed.map(t => t.id)])]
        }
      }
      // Follow the first ordinary install after the score through one more turn.
      if (first && v.turn === turn + 1 && side === 'corp') {
        if (a.kind === 'score' && a.card === first.uid) {
          stats.scored = true
          stats.clicksLeft = v.corp.clicks
        }
        if (stats.scored && !second && a.kind === 'play' && a.server && cards[a.id!]?.type === 'agenda') {
          second = g.corp.hand.find(f => f.uid === a.card)
          stats.follow = a.id!
        }
      }
      if (second && v.turn === turn + 1 && a.access === 'steal' && v.run?.server === second.server) stats.followStolen = true
      if (second && v.turn <= turn + 2 && a.kind === 'score' && a.card === second.uid) stats.followScored = true
      g.apply(side, a.key)
    }
    const end = g.project('corp')
    return { winner: g.winner, condition: g.winCondition ?? 'limit', turn: g.turn, points: [end.corp.points, end.runner.points],
      ...(first && { move, ...stats }) }
  }
  const prior = play('older')
  if (at < 0) return
  return { seed, at, turn, server, start, older: prior, advance: play('advance'), hold: play('hold'),
    fromDecision: play('fromDecision'), current: play('current') }
}
