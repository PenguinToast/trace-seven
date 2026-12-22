import { cards } from '../../catalog.ts'
import type { Context } from '../context.ts'
import { estimates } from '../native.ts'
import { remainingDeck } from '../remaining.ts'
import { isAgenda, stealValue } from '../shared.ts'
import { centralDanger, centralExposure } from './centralAccess.ts'
import { splitAccess } from './splitRuns.ts'

type Width = { rd: number; hq: number }
export type Reply = {
  cash: number
  hand: string[]
  top: number
  attacks: Width[]
  win: number
}

// Stable positions let a compulsory draw move to HQ without becoming
// a second prize. Unknown positions share the remaining agenda density.
const position = (i: number) => 'pending-draw-' + i
export function drawSlot(x: Context, i: number) {
  return { uid: position(i), id: x.rd?.[i] || undefined }
}

export function pileValues(x: Context) {
  const pool = remainingDeck(x.v)
  if (!pool) return
  const value = (id: string) => cards[id].type === 'agenda' ? stealValue(id) : 0
  let size = x.v.corp.deck
  for (const id of x.rd ?? []) if (id) {
    if (!pool[id]) return
    pool[id]--
    size--
  }
  let points = 0
  for (const id in pool) points += pool[id] * value(id)
  const values = new Map<string, number>()
  for (const f of x.v.corp.hand) values.set(f.uid, isAgenda(f) ? stealValue(f.id!) : 0)
  for (let i = 0; i < x.v.corp.deck; i++)
    values.set(position(i), x.rd?.[i] ? value(x.rd[i]) : points / Math.max(1, size))
  return values
}

// One possible grip improvement on one server, or a split with the
// public rig. Never give the Runner two whole turns of clicks at once.
export function reply(x: Context, top: number): Reply {
  const c = x.v.corp
  return { cash: c.credits, hand: c.hand.map(f => f.uid), top, win: centralDanger(x),
    attacks: [
      { hq: centralExposure(x, 'hq').distinct, rd: 0 },
      { hq: 0, rd: centralExposure(x, 'rd').distinct },
      ...splitAccess(x),
    ] }
}

// Keep the most threatening sequence over the short window. HQ can
// resample retained cards. R&D overlaps earlier breaches until a draw
// shifts its top. A fractional width approximates a possible deeper
// breach. Exposed points measure stakes, not guaranteed payable steals.
export function windowExposure(replies: Reply[], values: Map<string, number>) {
  const native = estimates?.exposure(replies, values, position)
  if (native) return native
  let best = { points: -1, hq: 0, rd: 0, route: [] as Width[] }
  function visit(seen: Map<string, number>, points: number, hq: number, rd: number, path: Width[]) {
    const turn = path.length, r = replies[turn]
    if (!r) {
      if (points > best.points || (points === best.points && hq + rd > best.hq + best.rd))
        best = { points, hq, rd, route: path }
      return
    }
    for (const width of r.attacks) {
      const after = new Map(seen)
      let score = points, hand = hq, deck = rd
      function add(key: string, chance: number, random: boolean) {
        const previous = seen.get(key) ?? 0
        const fresh = random ? (1 - previous) * chance : Math.max(0, chance - previous)
        after.set(key, previous + fresh)
        score += fresh * (values.get(key) ?? 0) * 0.8 ** turn
        return fresh
      }
      if (width.hq) for (const key of r.hand) hand += add(key, width.hq / r.hand.length, true)
      for (let j = 0; j < width.rd && values.has(position(r.top + j)); j++)
        deck += add(position(r.top + j), Math.min(1, width.rd - j), false)
      visit(after, score, hand, deck, path.concat(width))
    }
  }
  visit(new Map(), 0, 0, 0, [])
  return best
}
