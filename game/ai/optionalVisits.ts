import type { Action, Face, Player, View } from '../types.ts'
import { cardHints } from '../registry.ts'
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

function balances(p: Player, repeating = false) {
  return [repeating ? 0 : p.credits, p.clicks, repeating ? 0 : p.tags, p.badPub,
    p.deck, p.points, repeating ? 0 : p.handSize, p.memory,
    p.identity, p.hand, p.discard, p.scored, p.other]
}

// Rezzing the same ice or reinstalling the same upgrade can pay either
// player indefinitely, stack tags or raise a credit-based hand limit.
// Track each amount separately so earning a credit on one card can't
// hide spending the last counter on another.
function encounter(v: View, m: Memory, access?: { ice: string; servers: View['servers']; remaining?: number }) {
  const kind = access ? 'access' : 'reset'
  const amounts = [v.runner.credits, v.corp.credits, v.runner.tags ?? 0, v.runner.handSize, v.corp.handSize]
  function track({ counters, hosted, ...card }: Face): unknown {
    const { credit = 0, power = 0, ...other } = counters ?? {}
    amounts.push(credit, power)
    return [card, other, hosted?.map(track)]
  }
  const visit = fingerprint([
    v.turn, v.run?.server, balances(v.runner, true), balances(v.corp, true), v.rig.map(track),
    access && [v.accessing?.id, v.accessing?.from, access.ice, access.remaining, v.run, v.runSource],
    (access?.servers ?? v.servers).map(s => [s.id, s.marked, s.ice.map(track), s.root.map(track)]),
  ])
  while (amounts.length > 2 && amounts.at(-1) === 0) amounts.pop()
  const visits = m.iceVisits ??= {}
  const prev = visits[kind]
  const repeats = prev?.visit === visit && prev.amounts.every((n, i) => (amounts[i] ?? 0) >= n) ? prev.repeats + 1 : 0
  visits[kind] = { visit, amounts, repeats }
  return { repeats, earned: prev && amounts[0] > prev.amounts[0] }
}

// A cycle can pass through several other menus before returning. Compare
// actual seat-visible progress, including hosted counters and broken subs.
// Action keys, log offsets and animation receipts change on every visit.
export function avoidOptionalLoop(x: Context, selected: Pick, m: Memory): Pick {
  const { v } = x, a = selected.action
  if (!x.skirmish || m.puzzle || v.puzzleCount !== undefined) return selected
  if (m.iceVisits && !v.run && !v.accessing) delete m.iceVisits
  // A reset can pay for its own rez and even earn credits for the
  // Runner. Allow an extra trip to spend that income before leaving.
  // If jacking out is prohibited, the Corp can leave the ice down.
  const ice = a.pickPurpose === 'jackOut' ? v.focus : a.kind === 'rez' ? x.face(a.card) : undefined
  if (v.run && ice?.id && cardHints[ice.id]?.restartAndDerez) {
    const { repeats, earned } = encounter(v, m)
    const limit = earned ? 2 : 1
    if (v.side === 'runner' && repeats >= limit && !a.answer) {
      const action = v.actions.find(t => t.pickPurpose === 'jackOut' && t.answer)
      if (action) return { action, score: 0, reason: 'Jack out' }
    }
    if (v.side === 'corp' && repeats > limit) {
      const action = v.actions.find(t => t.kind === 'continue' || t.kind === 'pass')
      if (action) return { action, score: 0, reason: 'Decline this optional effect.' }
    }
  }
  const leave = exit(v, a)
  if (!leave) return selected
  // An access can force an encounter that reinstalls the source in
  // the same root. It has a fresh handle and counts as a new access.
  // Compare the remaining accesses and preserve every other card.
  let { focus, accessing, servers } = v
  if (v.side === 'corp' && a.kind === 'select' && accessing?.from && focus?.id === accessing.id) {
    const site = x.server(accessing.from), uid = focus.uid
    if (a.card && site?.root.some(f => f.uid === uid) && site.ice.some(f => f.uid === a.card)) {
      focus = { ...focus, uid: '' }
      accessing = { ...accessing, index: 0, total: accessing.total && accessing.total - accessing.index }
      servers = servers.map(s => s.id === site.id ?
        { ...s, root: s.root.map(f => f.uid === uid ? { ...f, uid: '' } : f) } : s)
      const { repeats } = encounter(v, m, { ice: a.card, servers, remaining: accessing.total })
      if (repeats >= 2) return { action: leave, score: 0, reason: 'Decline this optional effect.' }
    }
  }
  const visit = fingerprint([
    v.side, v.active, v.phase, v.window, v.prompt, focus, v.run, v.runSource, accessing,
    v.pickProgress, v.pickSteps, v.effectChoices, v.reaction, v.incomingDamage, v.choices,
    v.successfulRun, v.centralRuns,
    balances(v.corp), balances(v.runner), servers, v.rig,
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
