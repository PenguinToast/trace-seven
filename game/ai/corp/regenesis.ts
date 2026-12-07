import { cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { has, isAgenda, plan, spec } from '../shared.ts'
import { serverDefense } from './defense.ts'

// Regenesis can only recover a facedown agenda, and only if nothing
// entered Archives on the scoring turn. Set up the recovery a turn early.
export function archivePrize(x: Context) {
  return x.v.corp.discard.reduce((points, f) =>
    f.facedown ? Math.max(points, spec(f).points ?? 0) : points, 0)
}

export function preserveArchives(x: Context) {
  return x.hard && has(x.roots, 'regenesis') && archivePrize(x) > 0
}

export function canFeedRegenesis(x: Context) {
  const { v } = x
  if (!x.hard || !has(x.roots, 'regenesis') || v.run?.server === 'archives' ||
      !v.corp.hand.some(isAgenda) || archivePrize(x)) return false
  if (v.active === 'runner' && !v.runner.clicks) return true
  // If the Runner tests Archives, a live Spin Doctor can rescue the agenda.
  if (x.roots.some(f => cardHints[f.id!]?.recycleArchives && f.rezzed && !f.suppressed)) return true
  const archives = x.server('archives')
  return !!archives && serverDefense(x, archives, v.corp.credits).stop
}

export function regenesisChoice(x: Context, a: Action, f?: Face) {
  if (!x.hard) return
  const { v } = x
  if (v.focus?.id === 'regenesis' && f && isAgenda(f))
    return plan(10 + (spec(f).points ?? 0), 'Recover the highest-value agenda from Archives.')
  if (!f || !isAgenda(f) || !v.corp.hand.includes(f)) return
  const endDiscard = a.kind === 'discard' || (x.strategy.planFromDeck && a.discardCount)
  if ((endDiscard || (v.active === 'runner' && a.pickPurpose === 'trash')) && canFeedRegenesis(x)) {
    // A two-card payment selects the first card before either goes to Archives.
    // Only feed one agenda, even if more than one appears in the first menu.
    if (v.corp.hand.some(t => isAgenda(t) && !v.actions.some(o => o.card === t.uid))) return
    return plan(26 + (spec(f).points ?? 0), 'Put an agenda in Archives to recover with Regenesis next turn.')
  }
}
