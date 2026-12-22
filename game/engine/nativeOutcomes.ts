// One checkpoint covers both seats and every site. A successful score leaves
// the board untouched for receipts, solved objectives and winning breaches.
import type { Side, Winner } from '../types.ts'
import type { Match } from './match.ts'
import type { Objective } from './puzzle.ts'
import { nativeOutcomes } from './native.ts'
import { clearIntent } from './earlyChoice.ts'
import { def } from './pieces.ts'
import { pointTotal, winGoal } from './playerStats.ts'
import { central, sides } from './state.ts'

type Award = { side: Side; receipt: { source: string; from?: string } }
// Score inputs are followed by [printed, bonus] pairs and packed site flags.
// The same buffer returns both totals, the winner mask, the retained site
// count, any run effects, then retained indices starting at the header.
const header = 10
const scratch = nativeOutcomes && new Float64Array(64)
const winners = [undefined, 'corp', 'runner', 'draw'] as const

// Modifiers can depend on the current score area, hosted cards and blanked
// text. One scan lets a plain board skip rebuilding the active-card list
// for every scored card and four separate goal checks.
function scoreModifiers(g: Match) {
  if (g.heistEffects || g.run?.persistent?.length) return true
  for (const p of g.activeCards()) {
    const m = def(p).mod
    if (m && (m.points || m.goal || m.sharedGoal || m.noCorpWin)) return true
  }
  return false
}

function evaluate(g: Match, ordinary: boolean, windowOpen: boolean) {
  const modified = !ordinary || scoreModifiers(g)
  let goal = g.goal, target = goal, blocked = false
  if (modified) {
    // Dynamic callbacks see the two updated totals before either goal.
    for (const side of sides) g[side].points = pointTotal(g, g[side])
    goal = winGoal(g, 'corp')
    blocked = g.corp.points >= goal && !!g.mod('noCorpWin')
    target = winGoal(g, 'runner')
  }
  const corp = modified ? 0 : g.corp.scored.length, runner = modified ? 0 : g.runner.scored.length
  const n = header + (corp + runner) * 2 + g.servers.length
  const w = scratch && n <= scratch.length ? scratch : new Float64Array(n)
  w[0] = modified ? g.corp.points : g.corp.extraPoints
  w[1] = modified ? g.runner.points : g.runner.extraPoints
  w[2] = goal
  w[3] = target
  w[4] = +blocked
  w[5] = corp
  w[6] = runner
  w[7] = +(!!g.run && !g.run.flags.offRun)
  w[8] = +!!(g.run?.ended || g.run?.successful)
  w[9] = +windowOpen
  let i = header
  if (corp || runner) for (const side of sides) for (const p of g[side].scored) {
    w[i++] = p.card.points ?? 0
    w[i++] = p.marks.bonusPoints || 0
  }
  for (const site of g.servers) {
    w[i++] = +central(site.id) | (site.ice.length ? 2 : 0) | (site.root.length ? 4 : 0) |
      (g.installs.pending.has(site) ? 8 : 0) | (site.id === g.run?.server ? 16 : 0)
  }
  if (nativeOutcomes!(1, w, n)) throw Error('Invalid game checkpoint')
  g.corp.points = w[0]
  g.runner.points = w[1]
  return w
}

export function checkpoint(g: Match, ordinary: boolean, windowOpen: boolean, objective?: Objective, scored?: Award): Winner | 'solved' | undefined {
  const w = nativeOutcomes && evaluate(g, ordinary, windowOpen)
  let winner: Winner | undefined
  if (w) winner = winners[w[2]]
  else {
    for (const side of sides) g[side].points = pointTotal(g, g[side])
    const corp = g.corp.points >= winGoal(g, 'corp') && !g.mod('noCorpWin')
    const runner = g.runner.points >= winGoal(g, 'runner')
    winner = corp ? runner ? 'draw' : 'corp' : runner ? 'runner' : undefined
  }
  // Simultaneous points take priority. Otherwise check an objective before
  // that seat's ordinary win, in the same Corp-first order as other awards.
  if (winner === 'draw') return winner
  if (scored && (winner !== 'corp' || scored.side === 'corp') &&
      objective?.collected(scored.side, scored.receipt.source, scored.receipt.from)) return 'solved'
  if (winner) return winner
  const r = g.run
  if (w) {
    const kept = w[3], effects = w[4]
    // Preserve the list snapshot held by effects spanning this checkpoint.
    if (kept === g.servers.length) g.servers = g.servers.slice()
    else {
      const sites = []
      for (let i = 0; i < kept; i++) sites.push(g.servers[w[header + i]])
      g.servers = sites
    }
    if (r && effects) {
      if (effects & 2) r.flags.vanished = 1
      if (effects & 1) clearIntent(g, 'movement')
      if (effects & 4) r.ended = true
    }
    return
  }
  g.servers = g.servers.filter(s => central(s.id) || s.ice.length || s.root.length || g.installs.pending.has(s))
  if (r && !r.flags.offRun && !g.servers.some(s => s.id === r.server)) {
    // CR 4.6.8e. Finish this paid window, but the queued move can never happen.
    if (!r.ended && !r.successful) r.flags.vanished = 1
    clearIntent(g, 'movement')
    if (!windowOpen) r.ended = true
  }
}
