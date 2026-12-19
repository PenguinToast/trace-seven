import type { Action, Player, View } from '../types.ts'
import type { Context } from './context.ts'
import type { Memory } from './memory.ts'
import { fingerprint, type Pick } from './shared.ts'

// Only skip an explicitly optional decision. A plain No can mean paying
// a different cost, and Continue during movement can start an encounter.
function exit(v: View, a: Action) {
  if (a.kind === 'ability' || a.kind === 'runner-ability' || a.kind === 'dynamic-ability') {
    if (v.window) {
      const pass = v.actions.find(t => t.kind === 'continue' || t.kind === 'pass')
      if (pass) return pass
    }
    // At a combined paid/action menu there is no separate pass. Spend
    // one click and reconsider, or finish the turn if none remain.
    if (v.phase === 'action' && v.active === v.side && !v.run)
      return v.actions.find(t => t.kind === (v[v.side].clicks ? 'credit' : 'end-turn'))
  }
  if (v.phase !== 'choice' || a.earlyAnswer || v.reaction?.ordering) return
  if (a.kind === 'choice' && a.answer && a.pickPurpose === 'optional')
    return v.actions.find(t => t.kind === 'choice' && t.answer === false && t.pickPurpose === 'optional')
  // Optional pickers with a custom finish label (including unlimited
  // ice swaps) have the same legal decline, but aren't defaultDecline.
  if (a.kind === 'select' || (a.kind === 'choice' && a.cardPick))
    return v.actions.find(t => t.kind === 'choice' && (t.mode === 'decline' || t.mode === 'done'))
}

function balances(p: Player) {
  return [p.credits, p.clicks, p.tags, p.badPub, p.deck, p.points, p.handSize, p.memory,
    p.identity, p.hand, p.discard, p.scored, p.other]
}

// A cycle can pass through several other menus before returning. Compare
// actual seat-visible progress, including hosted counters and broken subs.
// Action keys, log offsets and animation receipts change on every visit.
export function avoidOptionalLoop(x: Context, selected: Pick, m: Memory): Pick {
  const { v } = x, a = selected.action
  if (!x.skirmish || m.puzzle || v.puzzleCount !== undefined) return selected
  if (m.portal && !v.run) delete m.portal
  // Outer ice can repay Cell Portal's entire rez cost on every trip.
  // Continue while the Corp's bank falls or the Runner spends resources.
  // Give the Runner the first exit, then leave the ice down if an effect
  // such as Whirlpool prevents jacking out.
  if (v.run && (a.pickPurpose === 'jackOut' && v.focus?.id === 'cell_portal' ||
      a.kind === 'rez' && x.face(a.card)?.id === 'cell_portal')) {
    const bank = v.corp.credits
    const visit = fingerprint([v.turn, v.run.server, v.corp.deck, balances(v.runner), v.rig])
    const prev = m.portal
    const repeats = prev?.visit === visit && bank >= prev.bank ? prev.repeats + 1 : 0
    m.portal = { visit, bank, repeats }
    if (v.side === 'runner' && repeats && !a.answer) {
      const action = v.actions.find(t => t.pickPurpose === 'jackOut' && t.answer)
      if (action) return { action, score: 0, reason: 'Jack out' }
    }
    if (v.side === 'corp' && repeats >= 2) {
      const action = v.actions.find(t => t.kind === 'continue' || t.kind === 'pass')
      if (action) return { action, score: 0, reason: 'Decline this optional effect.' }
    }
  }
  const leave = exit(v, a)
  if (!leave) return selected
  const visit = fingerprint([
    v.side, v.active, v.phase, v.window, v.prompt, v.focus, v.run, v.runSource, v.accessing,
    v.pickProgress, v.pickSteps, v.effectChoices, v.reaction, v.incomingDamage, v.choices,
    v.successfulRun, v.centralRuns,
    balances(v.corp), balances(v.runner), v.servers, v.rig,
    a.kind, a.card, a.id, a.target, a.server, a.pickPurpose, a.mode, a.abilityMode,
    a.abilityIndex, a.dynamic, a.creditCost, a.clickCost,
  ])
  const recent = m.optionalVisits ??= []
  if (recent.indexOf(visit) !== recent.lastIndexOf(visit))
    return { action: leave, score: 0, reason: 'Decline this optional effect.' }
  if (recent.length === 16) recent.shift()
  recent.push(visit)
  return selected
}
