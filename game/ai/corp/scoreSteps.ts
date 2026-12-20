import { cardHints } from '../../registry.ts'
import type { Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { quote } from '../resources.ts'
import type { Budget, Move } from '../search.ts'
import { counters, left, spec } from '../shared.ts'
import { basicAdvanceAllowed, expendableIce, incomeOnAdvance, overadvancePoints, scoringBlocked } from './scoring.ts'

export type Progress = {
  tags: number
  installed: boolean
  need: number
  locked: boolean
  spent: number
  next: boolean
  forfeited?: string[]
  trashedIce?: number
  powerSpent?: number
  added?: number
  traced?: boolean
}

function placements<State extends Budget & Progress>(x: Context, target: Face, installing: boolean): Move<State>[] {
  const { corp: c, actions } = x.v
  const moves: Move<State>[] = []
  for (const f of c.hand) {
    const hint = cardHints[f.id!], place = hint?.placeCounters
    if (!place || place.olderTarget && (installing || target.installedThisTurn)) continue
    const { clicks, cost, action } = quote(x, f)
    if (!action && (hint.conditionalPlay || c.credits >= cost && c.clicks >= clicks)) continue
    const available = place.trashRezzed ? expendableIce(x, place.trashRezzed) : Infinity
    moves.push({ source: f.uid, label: f.id!, action, step(s) {
      const variable = place.amount === 'payUpToTags'
      if (!s.installed || s.need <= 0 || s.next && (variable || hint.conditionalPlay)) return
      let amount = typeof place.amount === 'number' ? place.amount :
        Math.min(s.tags, s.need, s.credits - cost)
      if (place.trashRezzed) amount = Math.min(amount, s.need, available - (s.trashedIce ?? 0))
      const batch = cardHints[target.id!]?.overadvancePoints
      if (variable && batch && amount >= s.need) {
        const placed = counters(target) + (s.added ?? 0)
        const possible = overadvancePoints(target, placed + Math.min(s.tags, s.credits - cost))
        const useful = Math.min(possible, c.goal - c.points - (spec(target).points ?? 0))
        if (useful > 0) amount = Math.max(amount, (spec(target).advancement ?? 0) + batch * useful - placed)
      }
      if (amount <= 0) return
      return { ...s, ...(place.trashRezzed && { trashedIce: (s.trashedIce ?? 0) + amount }),
        added: (s.added ?? 0) + amount, need: s.need - amount, clicks: s.clicks - clicks,
        credits: s.credits - cost - (variable ? amount : 0), grip: s.grip - 1 }
    } })
  }
  for (const f of c.scored) {
    const effect = cardHints[f.id!]?.agendaAction
    if (!effect || f.suppressed || !counters(f, 'agenda')) continue
    if (effect.olderTarget && (installing || target.installedThisTurn)) continue
    const action = actions.find(a => a.card === f.uid && a.kind === 'ability')
    // An advance target can be absent before installation. Click abilities
    // must be offered, since some have an additional once-per-turn limit.
    if (!action && !(effect.advance && installing)) continue
    const clicks = action?.clickCost ?? (effect.clicks ? 1 : 0)
    const uses = effect.once ? 1 : Math.min(3, counters(f, 'agenda'))
    for (let i = 0; i < uses; i++) moves.push({
      source: f.uid + '/' + i, label: f.id!, action, step(s) {
        if (s.forfeited?.includes(f.uid) || s.clicks < clicks || effect.advance && (!s.installed || s.need <= 0)) return
        return { ...s, added: (s.added ?? 0) + (effect.advance ?? 0), need: s.need - (effect.advance ?? 0), clicks: s.clicks - clicks + (effect.clicks ?? 0),
          locked: s.locked || !!effect.locksAdvance, spent: s.spent + 1 }
      },
    })
  }
  return moves
}

export function scoreSteps<State extends Budget & Progress>(x: Context, target: Face) {
  const { actions, corp: c } = x.v
  const installing = c.hand.includes(target)
  if (scoringBlocked(x, target, installing)) return
  const offers = installing ? actions.filter(a => a.kind === 'play' && a.card === target.uid && !a.secondary) : []
  // A live room modifier already changes the installed agenda's price.
  // Apply it exactly once when projecting an install from HQ.
  let install = offers.find(a => a.server === 'new'), discount = 0, rank = 0
  const modifier = (f: Face) => f.suppressed ? 0 : cardHints[f.id!]?.localScoreDiscount ?? 0
  for (const a of offers) {
    const room = x.server(a.server)
    if (!room || room.root.some(f => spec(f).type !== 'upgrade')) continue
    const live = room.root.reduce((n, f) => n + (f.rezzed ? modifier(f) : 0), 0)
    const pending = room.root.some(f => !f.rezzed && modifier(f))
    const value = live + Number(pending) / 2
    if (value > rank) { install = a; discount = live; rank = value }
  }
  if (installing && !install) return
  const locked = c.scored.some(f => cardHints[f.id!]?.agendaAction?.locksAdvance && x.m.usedTools?.includes(f.uid))
  const need = left(target) - discount
  const progress: Progress = { tags: x.v.runner.tags ?? 0, installed: !installing, need, locked, spent: 0, next: false }
  const moves = placements<State>(x, target, installing)
  const room = install ? x.server(install.server) : x.v.servers.find(s => s.root.includes(target))
  for (const f of room?.root ?? []) {
    const amount = modifier(f)
    if (!amount || f.rezzed) continue
    const action = actions.find(a => a.kind === 'rez' && a.card === f.uid)
    const cost = action?.creditCost ?? spec(f).cost ?? 0
    if (!action && cost <= c.credits) continue
    moves.push({ source: f.uid, label: f.id!, action, step(s) {
      if (!s.installed || s.need <= 0 || s.credits < cost) return
      return { ...s, need: s.need - amount, credits: s.credits - cost }
    } })
  }
  const advance = actions.find(a => a.kind === 'advance' && a.card === target.uid)
  const fee = advance?.creditCost ?? 1, refund = counters(target) ? 0 : incomeOnAdvance(x)
  // A restricted fourth action may hide Advance only for this menu.
  // Without an offer the move can extend a line but cannot start it.
  const deferred = x.m.distinctMode === 'action' && x.m.mirrorActions?.includes('advance')
  if ((advance || installing || !c.credits || deferred) && basicAdvanceAllowed(x, target))
    moves.push({ label: 'advance', action: advance, step(s) {
      if (!s.installed || s.need <= 0 || s.locked || s.credits < fee) return
      return { ...s, added: (s.added ?? 0) + 1, clicks: s.clicks - 1, need: s.need - 1,
        credits: s.credits - fee + (cardHints[target.id!]?.advanceCash ?? 0) + (s.added ? 0 : refund) }
    } })
  if (install) moves.push({ source: target.uid, label: 'install ' + target.id, action: install,
    step: s => ({ ...s, clicks: s.clicks - 1, credits: s.credits - (install.installCost ?? 0),
      grip: s.grip - 1, installed: true }) })

  return { progress, moves, discount }
}
