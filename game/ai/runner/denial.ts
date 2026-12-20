import { cardHints } from '../../registry.ts'
import { cards } from '../../catalog.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { iceFee, planBreak } from '../encounters.ts'
import { counters, has, remote, spec } from '../shared.ts'
import { counterDenial } from './scoreWindow.ts'
import { runFunding } from './targets.ts'

// Emptying an iced remote denies a repeat of Fully Operational and
// an advancement from Flood, even if the asset would never be rezzed.
// Steals already have their own premium. A second root keeps the server
// occupied if we access just one card (including via Pinhole).
export function remoteDenial(x: Context, s: Server, f: Face) {
  const o = x.opponent
  if (!o?.list || !remote(s) || spec(f)?.type === 'agenda' || !s.root.some(t => t.uid === f.uid)) return 0
  const delay = counterDenial(x, f)
  if (!s.ice.length || s.root.length !== 1) return delay
  const income = o.possible('fully_operational') > 0
  const scoring = o.possible('flood_the_market') > 0
  if (!income && !scoring) return delay
  // An unchecked card can also be a staged agenda. Prefer checking it
  // to paying another toll for an expensive known asset.
  return delay + (income && scoring ? 3 : 1.5) * (!f.id || f.id === 'humanoid_resources' ? 1 : 0.5)
}

// Drafter can recoup the entire loss before the breach. Check the
// visible discard, the Corp's rez budget and the Runner's actual rig.
export function risksDrafter(x: Context, s: Server, via: string) {
  const { corp, runner } = x.v
  if (!has(corp.discard, 'fully_operational') && !has(corp.discard, 'humanoid_resources')) return false
  const cash = runner.credits + runFunding(x.v, s, via) -
    (x.v.phase === 'action' && cards[via]?.type === 'event' ? cards[via].cost ?? 0 : 0)
  return s.ice.some(f => {
    if (f.id ? f.id !== 'drafter' : !x.opponent?.possible('drafter')) return false
    const ice = { ...f, id: 'drafter' }
    return (f.rezzed || iceFee(x, ice, s) <= corp.credits - (via === 'tread_lightly' ? 3 : 0)) &&
      planBreak(x, ice, s, via).cost > cash
  })
}

const discounts = Object.keys(cardHints).filter(id => cardHints[id]?.localScoreDiscount)

// A low agenda estimate leaves room for a scoring upgrade. Value the
// check only if we can remove that engine after paying for passage.
export function scoreDenial(x: Context, site: Server, available: number) {
  const o = x.opponent
  if (!o?.list) return 0
  const priced = (id: string) => (cards[id].trash ?? Infinity) <= available
  if (site.root.some(f => f.id && cardHints[f.id]?.localScoreDiscount && priced(f.id))) return 12
  if (!discounts.some(id => o.possible(id) && priced(id)) ||
      site.root.some(f => !f.id && counters(f))) return 0
  // A discounted agenda can skip the Runner's next turn entirely.
  // Count just the points for which an install and two advances now
  // suffice. Already fast agendas and larger ones don't gain a window.
  let roots = 0, points = 0
  const reachable = new Map<number, number>()
  for (const id in o.list) {
    const q = cards[id], copies = o.possible(id)
    if (q.type === 'asset' || q.type === 'upgrade') roots += copies
    if (q.type !== 'agenda') continue
    const value = copies * (q.points ?? 0)
    points += value
    const short = (q.advancement ?? Infinity) - 2
    if (short > 0) reachable.set(short, (reachable.get(short) ?? 0) + value)
  }
  if (!points || !roots) return 0
  let denied = 0
  for (const id of discounts) {
    if (!priced(id)) continue
    for (const [short, value] of reachable)
      if (short <= cardHints[id]!.localScoreDiscount!) denied += o.possible(id) * value
  }
  return 12 * denied / (roots * points)
}
