import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Action } from '../../types.ts'
import type { Context } from '../context.ts'
import { remainingDeck } from '../remaining.ts'
import { isAgenda, spec } from '../shared.ts'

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
