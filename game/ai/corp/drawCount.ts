import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { remainingDeck } from '../remaining.ts'
import { isAgenda, spec } from '../shared.ts'

// Points end the game before score triggers. Otherwise Midnight's three
// draws are compulsory, even if the Corp would prefer to skip them.
export function unsafeArcology(x: Context, f: Face, draws = 0) {
  const c = x.v.corp
  return !!x.opponent?.list && f.id === 'midnight_3_arcology' &&
    c.points + spec(f).points! < c.goal && c.deck - draws < 3
}

// Each spare card can buy a whole turn. Budget one mandatory draw per
// remaining score, using the largest known prize in HQ or on the board.
// Without a target, leave room to search and still take another turn.
export function spendsLastTurns(x: Context, draws: number) {
  if (!x.opponent?.list) return false
  const c = x.v.corp, needed = c.goal - c.points
  if (c.deck >= needed + draws + 3) return false
  let largest = 0, forced = 0
  for (const f of [...c.hand, ...x.roots]) {
    if (!isAgenda(f)) continue
    largest = Math.max(largest, spec(f).points ?? 0)
    if (f.id === 'midnight_3_arcology' && x.roots.includes(f) && needed > spec(f).points!) forced = 3
  }
  return c.deck - draws < forced + (largest ? Math.ceil(needed / largest) : 1)
}

// Sprint and Mindscaping put cards back *after* drawing. The damage
// mode of Mindscaping remains available even when R&D is empty.
export function unsafeOperation(x: Context, id: string) {
  if (!x.opponent?.list) return false
  switch (id) {
    case 'corporate_hospitality':
    case 'sudden_commandment':
    case 'top_down_solutions':
      return spendsLastTurns(x, 2)
    case 'sprint':
      return x.v.corp.deck < 3 || spendsLastTurns(x, 1)
    case 'mindscaping':
      return !x.v.runner.tags && (x.v.corp.deck < 2 || spendsLastTurns(x, 1))
    default: return false
  }
}

// Numeric draw menus offer zero through the printed limit. Keep one
// card for the next mandatory draw, even when fishing for the last point.
export function drawCount(x: Context, a: Action): number | undefined {
  if (a.pickPurpose !== 'draw' || !Number.isInteger(Number(a.mode))) return
  const { v } = x, c = v.corp
  const safe = Math.max(0, Math.min(c.deck - 1, v.actions.length - 1))
  const score = (want: number) => 10 - Math.abs(Number(a.mode) - Math.min(safe, Math.max(0, want)))
  const room = c.handSize - c.hand.length
  const bonus = cardHints[v.focus?.id ?? '']?.drawForAgenda
  const pool = remainingDeck(v)
  if (bonus) {
    // The scored agenda's own points are already in the total. An
    // eligible card immediately leaves HQ without spending a click.
    const eligible = (points: number) => points > 0 && points <= bonus
    const held = c.hand.find(f => isAgenda(f) && eligible(spec(f).points ?? 0))
    if (held) return score(c.points + spec(held).points! >= c.goal ? 0 : room + 1)
    if (pool && Object.keys(pool).some(id => pool[id] && cards[id].type === 'agenda' && eligible(cards[id].points ?? 0)))
      return score(c.points + bonus >= c.goal ? safe : room + 1)
  }

  // A pending HQ access can justify overfilling a flooded hand, or
  // leaving a clean hand alone. Upcoming multiaccess matters most when
  // HQ is already close to full and there is little reason to dig.
  const live = v.run?.server === 'hq'
  const pressure = x.strategy.multiHQ || x.strategy.repeatHQ > x.strategy.repeatRD
  if (pool && (live || (pressure && room <= 1))) {
    const agendas = Object.entries(pool).reduce((n, [id, count]) => n + (cards[id].type === 'agenda' ? count : 0), 0)
    const change = agendas * Math.max(1, c.hand.length) - c.hand.filter(isAgenda).length * c.deck
    if (change > 0) return score(0)
    if (change < 0 && live) return score(safe)
  }
  return score(room)
}
