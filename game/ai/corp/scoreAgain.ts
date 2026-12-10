import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, isAgenda, left, spec, stealValue } from '../shared.ts'
import { scoringDefense, blocksByClicks } from './defense.ts'
import { centralExposure } from './centralAccess.ts'
import { winningContest } from './contest.ts'
import { revealRisk } from './revealRisk.ts'
import { agendaRoom, findScoringLine, incomeOnAdvance, scoringPoints } from './scoring.ts'
import { immediateIncome } from './turnAssets.ts'

// Find the fewest advances now that let the Corp score, install again
// next turn, and score the second agenda the turn after that. No
// speculative draws or repeated use of the same Seamless Launch.
export function nextScore(x: Context, s: Server, first: Face, install = false) {
  const { v } = x, c = v.corp
  const draws = first.id === 'midnight_3_arcology' ? 4 : 1
  if (!x.opponent?.list || v.phase !== 'action' || !s.ice.length || c.deck <= draws ||
      cardHints[first.id!]?.advancement || cardHints[first.id!]?.scoreTrashInstalled ||
      !c.hand.some(t => t !== first && isAgenda(t))) return
  const points = c.points + scoringPoints(x, first)
  if (points >= c.goal) return
  const limit = cardHints[first.id!]?.drawForAgenda
  const bonus = limit && c.hand.find(t => t !== first && isAgenda(t) && spec(t).points! <= limit)
  const scored = bonus ? [...c.scored, first, bonus] : [...c.scored, first]
  const room = { ...s, root: s.root.filter(t => t !== first) }
  const servers = v.servers.map(t => t === s ? room : t)
  const roots = x.roots.filter(t => t !== first)
  const start = { ...x, v: { ...v, phase: 'start-window' as const } }
  const income = roots.reduce((n, t) => n + (t.rezzed && !t.suppressed ? immediateIncome(start, t) : 0), 0)
  const payout = first.id === 'offworld_office' ? 7 : first.id === 'greenmail' ? 2 : 0
  const launches = c.hand.filter(t => t.id === 'seamless_launch')
  for (let now = 0; now <= c.clicks - Number(install) && now < left(first); now++) {
    const rest = left(first) - now
    const used = launches.slice(0, Math.floor(rest / 2))
    const actions = rest - used.length
    const clicks = 3 - actions + Number(first.id === 'melies_city_luxury_line')
    if (clicks < 1 || actions > 3) continue
    const funds = c.credits - now + (now && !counters(first) ? incomeOnAdvance(x) : 0)
    if (funds < 0 || (now && !c.credits)) continue
    const guard = scoringDefense(x, s, funds)
    if (!guard.tax || funds + income - guard.paid < actions) continue
    const credits = funds + income - actions + payout
    // Keep the rez liability for the next install too. A layer that
    // stays rezzed only needs to be funded once across the two scores.
    const hand = c.hand.filter(t => t !== first && t !== bonus && !used.includes(t))
    const corp = { ...c, hand, clicks, credits, points, deck: c.deck - draws, scored,
      discard: [...c.discard, ...used] }
    const next = { ...x, v: { ...v, servers, corp }, roots, rd: x.rd?.slice(draws) }
    const targets = hand.filter(isAgenda).sort((a, b) => scoringPoints(next, b) - scoringPoints(next, a))
    const target = targets.find(t => credits - guard.paid + incomeOnAdvance(x) >= left(t) &&
      agendaRoom(next, room, t).score >= 10)
    if (!target) continue
    const wins = points + scoringPoints(next, target) >= c.goal
    // Keep the existing check for soft ice and answers already in hand.
    if (!counters(first) && !blocksByClicks(x, s, first, funds) &&
        winningContest(x, s, first, guard, funds)) return
    const required = Math.max(0, left(first) - 3 - launches.length)
    if (now > required) {
      // Don't rush a small score at the expense of the winning one.
      // If the second agenda can be installed and scored in one full
      // turn anyway, the spare click doesn't bring that score forward.
      if (!wins && points + scoringPoints(next, targets[0]) >= c.goal) return
      const later = { ...next, v: { ...next.v, corp: { ...corp, clicks: 3, credits: credits - guard.paid } } }
      if (!findScoringLine(next, room, target, true) && findScoringLine(later, room, target, true)) return

      const firstCounter = !required && !counters(first)
      const signal = firstCounter && (install || first.facedown) && (!v.decklist ||
        Object.keys(v.decklist).some(id => cards[id].type === 'asset' || cards[id].type === 'upgrade'))
      const refund = firstCounter ? incomeOnAdvance(x) : 0
      // Three ordinary advances fit in the scoring turn. Keep the
      // disguise unless the extra click completes a winning pair or
      // advancing pays now. The second window may never materialize.
      if (signal && left(first) === 3 && !wins && !refund) return

      let risk = revealRisk(x, s, first, guard, funds, now)
      if (risk && v.runner.points + stealValue(first.id!) >= v.runner.goal) return
      // A steal on another server lets Hermes return this agenda to
      // HQ and wipe the counters, even if the remote can't be entered.
      if ((install || first.facedown) && v.rig.some(t => t.id === 'hermes' && !t.suppressed && !t.facedown)) {
        const paid = { ...x, v: { ...v, corp: { ...c, credits: funds } } }
        risk = Math.max(risk, centralExposure(paid, 'hq', install ? first : undefined).hit,
          centralExposure(paid, 'rd').hit)
      }
      // Price each optional counter as a click and a credit lost on
      // theft. A first counter can invite a run that costs the entire
      // scoring window. Discount the spare click unless the pair wins.
      const sunk = 2 * (now - required) - refund
      const loss = sunk + (signal ? 1 + left(first) : 0)
      if (risk * loss >= (1 - risk) * (wins ? 1 : 0.5)) return
    }
    return { now, wins }
  }
}
