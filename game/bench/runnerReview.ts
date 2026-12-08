import type { Match } from '../engine.ts'
import { cardHints } from '../registry.ts'
import type { Action, View } from '../types.ts'

export const sweepCard = (id?: string) => cardHints[id!]?.allCentrals === 'access'
export const sweepPlay = (a: Action) => a.kind === 'play' && sweepCard(a.id)
export const sweepInGrip = (v: View) =>
  v.side === 'runner' && v.turn > 0 && v.runner.hand.some(f => sweepCard(f.id))
export const sweepClicks = (v: View) =>
  v.phase === 'action' && !v.run && v.runner.clicks + (v.centralRuns?.length ?? 0) >= 4

// Evaluation only. A discard, an actual offer and a completed install are
// different events. Payment, hosting or memory choices can intervene.
export function runnerReview() {
  const stats = {
    creditClicks: 0, discardPhases: 0, offers: 0, accepted: 0, installed: 0, passedWithCopyInHand: 0,
    batches: 0, midRunActivations: 0, searches: 0, searchSteals: 0, sweeps: 0,
    sawSweep: false, hadSweepClicks: false, couldPlaySweep: false,
  }
  let pending: { uid: string; turn: number } | undefined
  function action(v: View, a: Action, g: Match) {
    if (v.side === 'runner') {
      // Exclude the pre-mulligan grip. A card may arrive after spending
      // a click or disappear to damage before the next action phase.
      if (sweepInGrip(v)) {
        stats.sawSweep = true
        if (sweepClicks(v)) stats.hadSweepClicks = true
        if (v.actions.some(sweepPlay)) stats.couldPlaySweep = true
      }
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
      if (sweepPlay(a)) stats.sweeps++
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
