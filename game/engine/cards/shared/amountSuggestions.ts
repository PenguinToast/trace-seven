import { scoreCandidate, scoreRestriction } from '../../agenda.ts'
import { amounts, type Game, type Piece } from '../../api.ts'
import type { Match } from '../../match.ts'
import { msg, type Message } from '../../messages.ts'
import { pointValue, winGoal } from '../../playerStats.ts'

export { suggestAmount } from '../../amounts.ts'

// A suggestion only. The Corp still chooses both the amount and the target.
// Use the current requirements and values, without predicting score triggers.
export function advancesToScore(g: Game, max: number) {
  const game = g as Match
  const needed = g.mod('noCorpWin') ? Infinity : winGoal(g, 'corp') - g.corp.points
  return g.installed('corp').filter(p => scoreCandidate(p) && !scoreRestriction(game, p))
    .map(p => ({
      count: game.advancement(p) - (p.counters.advancement ?? 0),
      win: pointValue(g, p) >= needed,
    }))
    .filter(({ count }) => count > 0 && count <= max)
    .sort((a, b) => Number(b.win) - Number(a.win) || a.count - b.count)[0]?.count
}

function offers(max: number, preferred: number | undefined, describe: (n: number) => { preview: Message } | { pay: number }) {
  return amounts(max).map(o => ({
    ...o, amountOffer: { value: o.mode, preferred: o.mode === preferred, ...describe(o.mode) },
  }))
}

export const paidAdvancements = (g: Game, max: number) =>
  offers(max, advancesToScore(g, max), pay => ({ pay }))

// Keep enough cards for the next mandatory draw, including extra draws.
export function drawAmounts(g: Game, max: number) {
  const spare = g.corp.deck.length - 1 - g.mod('extraCorpDraw')
  return offers(max, Math.max(0, Math.min(max, spare)),
    n => ({ preview: n === 1 ? msg('Draw 1 card') : msg('Draw {0} cards', n) }))
}

export const takeAmounts = (max: number) => offers(max, max, n => ({ preview: msg('Take {0}₡', n) }))

// For an X event affecting rez costs, use the visible threshold if affordable.
// A play discount can raise X further without raising the actual payment.
export function runnerRezAmount(g: Game, p: Piece, adjustment: number, waiveAdditional: true | undefined,
  threshold: number, fallback = 0) {
  const max = g.money('runner', 'play', p) - adjustment
  const covered = (waiveAdditional ? 0 : g.mod('additionalPlayCost', p)) - adjustment
  const target = threshold <= max ? threshold : fallback
  return { max, prompt: msg('Rez cost'), suggested: Math.min(max, Math.max(target, covered)) }
}
