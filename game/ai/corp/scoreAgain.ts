import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, isAgenda, left, spec } from '../shared.ts'
import { scoringDefense, blocksByClicks } from './defense.ts'
import { winningContest } from './contest.ts'
import { agendaRoom, incomeOnAdvance, scoringPoints } from './scoring.ts'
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
    const targets = hand.filter(t => isAgenda(t) && credits - guard.paid + incomeOnAdvance(x) >= left(t))
    if (install) targets.sort((a, b) => scoringPoints(next, b) - scoringPoints(next, a))
    const target = targets.find(t => agendaRoom(next, room, t).score >= 10)
    if (!target) continue
    // The first counter tells the Runner where to attack. Keep it
    // concealed if a likely answer in their deck opens the server.
    if (!counters(first) && !blocksByClicks(x, s, first, funds) &&
        winningContest(x, s, first, guard, funds)) return
    return { now, wins: points + scoringPoints(next, target) >= c.goal }
  }
}
