import type { Match } from '../engine.ts'
import { cardHints } from '../registry.ts'
import type { Action, View } from '../types.ts'

// Evaluation only. A discard, an actual offer and a completed install are
// different events. Payment, hosting or memory choices can intervene.
export function runnerReview() {
  const stats = {
    creditClicks: 0, discardPhases: 0, offers: 0, accepted: 0, installed: 0, passedWithCopyInHand: 0,
    batches: 0, midRunActivations: 0, searches: 0, searchSteals: 0, sweeps: 0,
  }
  let pending: { uid: string; turn: number } | undefined
  function action(v: View, a: Action, g: Match) {
    if (v.side === 'runner') {
      if (a.kind === 'credit' && v.phase === 'action') stats.creditClicks++
      if (a.pickPurpose === 'discard' && a.discardCount === 1) stats.discardPhases++
      if (a.pickPurpose === 'install' && v.focus?.uid === v.runner.identity.uid &&
          cardHints[v.runner.identity.id!]?.discardInstall && v.actions.some(t => t.card)) {
        stats.offers++
        if (a.card) {
          stats.accepted++
          pending = { uid: a.card, turn: v.turn }
        } else if (v.actions.some(t => t.id && v.runner.hand.some(f => f.id === t.id) &&
                   !v.rig.some(f => f.id === t.id))) stats.passedWithCopyInHand++
      }
      const hint = cardHints[a.id!]
      if (a.kind === 'ability' && hint?.batchPrograms) {
        if (a.abilityMode === 'host') stats.batches++
        if (a.abilityMode === 'install' && v.run) stats.midRunActivations++
      }
      if (a.kind === 'play' && hint?.matchCostLimit) stats.searches++
      if (a.access === 'steal' && cardHints[v.runSource?.id ?? '']?.matchCostLimit) stats.searchSteals++
      if (a.kind === 'play' && hint?.allCentrals === 'access') stats.sweeps++
    }
    if (pending) {
      const { uid } = pending
      if (g.rig.some(f => f.uid === uid)) {
        stats.installed++
        pending = undefined
      } else if (g.turn !== pending.turn) pending = undefined
    }
  }
  return { action, stats }
}
