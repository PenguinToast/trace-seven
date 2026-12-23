// One checkpoint covers both seats and every site. A successful score leaves
// the board untouched for receipts, solved objectives and winning breaches.
import type { Side, Winner } from '../types.ts'
import type { Match } from './match.ts'
import type { Objective } from './puzzle.ts'
import { clearIntent } from './earlyChoice.ts'
import { pointTotal, winGoal } from './playerStats.ts'
import { central, sides } from './state.ts'

type Award = { side: Side; receipt: { source: string; from?: string } }
export function checkpoint(g: Match, windowOpen: boolean, objective?: Objective, scored?: Award): Winner | 'solved' | undefined {
  for (const side of sides) g[side].points = pointTotal(g, g[side])
  const corp = g.corp.points >= winGoal(g, 'corp') && !g.mod('noCorpWin')
  const runner = g.runner.points >= winGoal(g, 'runner')
  const winner = corp ? runner ? 'draw' : 'corp' : runner ? 'runner' : undefined
  // Simultaneous points take priority. Otherwise check an objective before
  // that seat's ordinary win, in the same Corp-first order as other awards.
  if (winner === 'draw') return winner
  if (scored && (winner !== 'corp' || scored.side === 'corp') &&
      objective?.collected(scored.side, scored.receipt.source, scored.receipt.from)) return 'solved'
  if (winner) return winner
  const r = g.run
  g.servers = g.servers.filter(s => central(s.id) || s.ice.length || s.root.length || g.installs.pending.has(s))
  if (r && !r.flags.offRun && !g.servers.some(s => s.id === r.server)) {
    // CR 4.6.8e. Finish this paid window, but the queued move can never happen.
    if (!r.ended && !r.successful) r.flags.vanished = 1
    clearIntent(g, 'movement')
    if (!windowOpen) r.ended = true
  }
}
