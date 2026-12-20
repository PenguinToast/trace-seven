import { cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { remainingDeck } from '../remaining.ts'
import { payout, quote } from '../resources.ts'
import { isAgenda, left, plan, skip, spec, type Plan } from '../shared.ts'
import { iceThreat, scoringDefense } from './defense.ts'
import { defaultServer, scoringPoints } from './scoring.ts'
import { acceleration, economy, playOperation } from './tactics.ts'

const search = 'Retrieve the card most useful for your next score.'
const score = 'Finish scoring before the Runner gets a turn.'

function unseen(x: Context) {
  const pool = remainingDeck(x.v)
  return pool && Object.keys(pool).filter(id => pool[id]).map(id => ({ uid: '', id }))
}

function iceValue(x: Context, f: Face) {
  const price = spec(f).cost ?? 0
  const stop = iceThreat(x, f, defaultServer)
  return stop - Math.max(0, price - x.v.corp.credits) - price / 8
}

function iceSources(x: Context, price: number) {
  const best = (source: Face[]) => Math.max(-1, ...source.filter(f =>
    spec(f)?.type === 'ice' && (spec(f).cost ?? 0) <= price).map(f => iceValue(x, f)))
  const deck = unseen(x)
  return { discard: best(x.v.corp.discard), deck: deck ? best(deck) : x.v.corp.deck ? 4 : -1 }
}

function operationValue(x: Context, f: Face) {
  if (cardHints[f.id!]?.playFromDeck || (spec(f).cost ?? 0) > x.v.corp.credits) return -1
  // The search already paid the basic click. Keep the found operation's
  // additional costs and the other plays remaining in HQ.
  const c = x.v.corp
  const virtual = { ...x, v: { ...x.v, corp: { ...c, clicks: c.clicks + 1, hand: [...c.hand, f] } } }
  const value = playOperation(virtual, f, x.roots.find(isAgenda)).score
  return value > 0 ? value + Math.max(0, payout(x, f) - (spec(f).cost ?? 0)) / 10 : value
}

function recovery(x: Context, f: Face) {
  if (spec(f)?.type === 'operation') return operationValue(x, f)
  return x.v.corp.hand.some(t => t.id === f.id) ? 0 : 3
}

export function operationEffects(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, c = v.corp
  const source = cardHints[v.focus?.id ?? '']
  if (v.phase === 'choice' && !a.trigger) {
    if (source?.searchIceCopyOnRez) {
      // The copy dilutes agendas in HQ during this run. Preserve the
      // mandatory draw and avoid collecting redundant expensive layers.
      if (a.answer !== undefined) return plan(a.answer === (c.deck > 1) ? 9 : 0, search)
      if (a.kind === 'select' && f && spec(f)?.type === 'ice') {
        if (c.deck <= 1 || c.hand.length >= c.handSize && c.hand.some(t => t.id === f.id)) return skip
        return plan(9, search)
      }
    }
    if (source?.playSubtypeOnScore && a.kind === 'select' && f && spec(f)?.subtypes.includes(source.playSubtypeOnScore)) {
      const value = operationValue(x, f)
      return value > 0 ? plan(value + (c.discard.includes(f) ? 0.25 : 0), search) : skip
    }
    if (source?.playFromDeck) {
      if (a.answer !== undefined) return plan(a.answer && c.deck ? 10 : 0, search)
      if (f && a.kind === 'select' && spec(f)?.type === 'operation') return plan(operationValue(x, f), search)
    }
    if (source?.recoverSubtype && f && a.kind === 'select') return plan(recovery(x, f), search)
    if (source?.fetchIce !== undefined) {
      if (a.mode === 'deck' || a.mode === 'discard') return plan(iceSources(x, source.fetchIce)[a.mode], search)
      if (f && spec(f)?.type === 'ice') return plan(iceValue(x, f), search)
    }
    if (source?.placeCounters?.trashRezzed && a.pickPurpose === 'trash' && f && spec(f)?.type === 'ice') {
      const agenda = x.roots.find(isAgenda)
      if (!agenda || (v.pickProgress?.picked.length ?? 0) >= left(agenda)) return skip
      const site = v.servers.find(s => s.ice.includes(f))
      // Keep the most effective pieces and the last layer on each central.
      return plan(20 - iceThreat(x, f, site ?? defaultServer) -
        (site?.ice.length === 1 && (site.id === 'rd' || site.id === 'hq') ? 4 : 0), acceleration)
    }
  }

  if (!f?.id || a.secondary || v.active !== 'corp' || v.run || v.phase !== 'action') return
  const h = cardHints[f.id]
  if (a.kind === 'advance' && h?.scoreAtTurnStart && c.points + scoringPoints(x, f) < c.goal) {
    const site = v.servers.find(s => s.root.includes(f))
    if (site && scoringDefense(x, site, c.credits).stop) return skip
  }
  if (a.kind === 'ability' && h?.scoreAsAgenda && spec(f).type === 'ice') {
    if (c.points + h.scoreAsAgenda >= c.goal) return plan(80, score)
    const site = v.servers.find(s => s.ice.includes(f))
    return site && iceThreat(x, f, site) < 2 ? plan(12, score) : skip
  }
  if (a.kind === 'ability' && h?.recoverSubtype) {
    if (!c.clicks || c.hand.length > c.handSize) return skip
    const ready = c.discard.some(t => spec(t)?.subtypes.some(s => h.recoverSubtype!.includes(s)) &&
      !c.hand.some(p => p.id === t.id) && recovery(x, t) >= 3)
    return ready ? plan(c.credits < 12 ? 10 : 5, economy) : skip
  }
  if (a.kind !== 'play' || spec(f).type !== 'operation') return
  if (h?.fetchIce !== undefined) {
    if (c.hand.some(t => spec(t).type === 'ice')) return skip
    const pool = iceSources(x, h.fetchIce)
    return Math.max(pool.deck, pool.discard) > 0 ? plan(8, search) : skip
  }
  if (h?.playFromDeck) {
    const pool = unseen(x)
    if (!pool) return c.deck ? plan(7, search) : skip
    const { cost, clicks } = quote(x, f)
    const after = { ...x, v: { ...v, corp: { ...c, clicks: c.clicks - clicks, credits: c.credits - cost,
      hand: c.hand.filter(t => t !== f) } } }
    let best = 0
    for (const t of pool) {
      if (spec(t).type !== 'operation' || !spec(t).subtypes.includes(h.playFromDeck)) continue
      // The actual pick will include only playable cards. Don't promise
      // a lethal response whose timing we cannot verify from this view.
      const hit = cardHints[t.id]?.tagDamage
      const certain = hit && (v.runner.tags ?? 0) >= (hit.minimum ?? 1)
      best = Math.max(best, Math.min(certain ? 78 : 11, operationValue(after, t)))
    }
    return best ? plan(best, search) : skip
  }
}
