import { catalogKey, cardName, english, labeled, msg, type Message } from './engine/messages.ts'
import { stops } from './engine/timing.ts'
import { cards } from './catalog.ts'
import type { Action, Face, View } from './types.ts'

export function findCardCopy(card: Face, uid: string): Face | undefined {
  if (card.uid === uid) return card
  if (card.hosted) for (const child of card.hosted) {
    const found = findCardCopy(child, uid)
    if (found) return found
  }
}

// Ice encountered on access has a public handle for this encounter only.
// Other forced encounters can name ice on a host or at a different server.
export function runIce(v: Pick<View, 'run' | 'servers'>, uid = v.run?.ice) {
  if (!uid) return
  if (v.run?.temporaryIce?.uid === uid) return v.run.temporaryIce
  for (const server of v.servers) {
    const ice = server.ice.find(f => f.uid === uid)
    if (ice) return ice
  }
  for (const server of v.servers) for (const row of [server.root, server.ice]) {
    for (const host of row) if (host.hosted) {
      const ice = findCardCopy(host, uid)
      if (ice?.id && cards[ice.id]?.type === 'ice') return ice
    }
  }
}

// Use the same copy number on the rig, in trigger orders and in pickers.
// Physical slots change when identical cards move together. Count even
// exhausted copies, regardless of the subset a particular menu offers.
export function rigCopies(rig: readonly Pick<Face, 'uid' | 'id' | 'facedown'>[]) {
  const byTitle = new Map<string, string[]>()
  for (const f of rig) {
    if (!f.id || f.facedown) continue
    const ids = byTitle.get(f.id)
    if (ids) ids.push(f.uid)
    else byTitle.set(f.id, [f.uid])
  }
  const copies = new Map<string, number>()
  for (const ids of byTitle.values())
    if (ids.length > 1) ids.forEach((uid, i) => copies.set(uid, i + 1))
  return copies
}

export const passHelp = 'Use any available abilities or pass without spending a click. The other player can still respond. Play moves on once both players pass in a row.'

type PriorityStep = {
  phase: Message
  label: string
  labelMessage: Message
  detail?: Message
  fires?: boolean
}

// The remote can disappear before priority returns to either seat (CR 4.6.8e).
export function runEndingOnPass(v: View) {
  const r = v.run
  if (v.window && r && r.traversal !== null && !v.servers.some(s => s.id === r.server))
    return 'Run ends after both pass'
}

// Name the step that follows two passes. Use the deciding seat even when
// watching from the other side. No labels here affect saved choice keys.
export function priorityStep(v: View): PriorityStep | undefined {
  // Smart timing can combine a response window with the ordinary action menu.
  if (v.phase === 'action') return
  // Spectators have no window preference or identifier. These public phases
  // are unambiguous, unlike the two stops around the jack-out decision.
  const window = v.window ?? (v.phase === 'start-window' || v.phase === 'end-window' || v.phase === 'response'
    ? v.phase : undefined)
  if (!window) return
  const ending = runEndingOnPass(v)
  if (ending) return {
    phase: msg(ending), ...labeled(msg('Pass priority')),
    detail: msg('The remote is gone. The run ends when both players pass.'),
  }
  const phase = msg(stops[window])
  const own = v.decision === v.active
  const corp = v.active === 'corp'
  const runner = v.decision === 'runner'
  const forced = v.run?.traversal === null
  switch (window) {
    case 'start-window':
      return {
        phase: msg(corp ? 'Before the Corp turn' : 'Before the Runner turn'),
        ...labeled(msg(own ? 'Start turn' : corp ? 'Let Corp start' : 'Let Runner start')),
        detail: msg(corp
          ? 'Turn-start effects resolve first. Then the Corp draws a card for free.'
          : 'Turn-start effects resolve before the Runner’s first action.'),
      }
    case 'response':
      if (own && v.responding) {
        const requestedByCorp = v.responding === 'corp'
        return {
          phase: msg(requestedByCorp ? 'Corp wants to respond' : 'Runner wants to respond'),
          ...labeled(msg(requestedByCorp ? 'Let Corp respond' : 'Let Runner respond')),
          detail: msg(requestedByCorp
            ? 'You can act first. Passing lets the Corp respond immediately.'
            : 'You can act first. Passing lets the Runner respond immediately.'),
        }
      }
      return v[v.active].clicks
        ? { phase: msg('Before the next action'), ...labeled(msg(own ? 'Choose next action' : corp ? 'Let Corp act' : 'Let Runner act')) }
        : { phase: msg('After the last click'), ...labeled(msg('Continue to turn end')) }
    case 'end-window':
      return {
        phase: msg(corp ? 'End of the Corp turn' : 'End of the Runner turn'),
        ...labeled(msg(own ? 'Finish turn' : corp ? 'Let Corp finish' : 'Let Runner finish')),
        detail: msg('The discard step is over. End-of-turn effects come next.'),
      }
    case 'initiation':
      return { phase, ...labeled(msg(v.run?.position ? 'Approach first ice' : 'Proceed to jack-out decision')) }
    case 'approach-ice':
    case 'encounter-ice': {
      // Bypassing ice or redirecting a run can leave the original window
      // open, even though the ice is no longer being approached or faced.
      const ice = v.run?.phase === window ? runIce(v) : undefined
      if (!ice) return { phase: msg(forced ? 'Encounter ends' : 'Movement'), ...labeled(msg(forced ? 'Finish encounter' : 'Continue run')) }
      if (window === 'approach-ice')
        return { phase, ...labeled(msg(ice.rezzed ? 'Encounter ice' : runner ? 'Let Corp decide on rez' : 'Leave unrezzed')) }
      const unbroken = ice.subs?.filter(s => !s.broken && !s.fired)
      const live = unbroken?.length
      if (live === 0) return { phase, ...labeled(msg(forced ? 'Finish encounter' : 'Continue past ice')) }
      if (!live) return { phase, ...labeled(msg('Continue encounter')) }
      if (!runner) return { phase, ...labeled(msg('Continue to subroutines')) }
      const effect = unbroken?.[0].subEffect
      if (effect?.replacement && unbroken?.every(s => s.subEffect?.replacement === effect.replacement))
        return { phase, ...labeled(msg('Resolve {0}', live > 1 ? msg('{0} × {1}', live, msg(catalogKey(effect.replacement))) : msg(catalogKey(effect.replacement)))), fires: true }
      if (!forced && live === 1 && effect?.end === 'run' && Object.keys(effect).length === 1)
        return { phase, ...labeled(msg('Let {0} end the run', ice.id ? cardName(cards[ice.id]) : msg('the ice'))), fires: true }
      return { phase, ...labeled(msg(live === 1 ? 'Let {0} subroutine fire' : 'Let {0} subroutines fire', live)), fires: true }
    }
    case 'movement':
      return {
        phase,
        ...labeled(msg(runner ? 'Proceed to jack-out decision' : 'Let Runner decide')),
        detail: msg('The Runner can still jack out at the next step.'),
      }
    case 'inward':
      return { phase, ...labeled(msg('Continue to next ice')) }
    case 'approach-server':
      return v.run?.phase === 'movement'
        ? { phase: msg('Movement'), ...labeled(msg('Continue run')) }
        : { phase: msg('Before server effects'), ...labeled(msg(runner ? 'Approach server' : 'Let Runner approach')),
            detail: msg('Resolve approach effects next. If the run continues, successful-run effects come before access.') }
  }
}

// Both the timing pass and moving inward without a window can advance
// play. A card's "Continue run" answer may accept damage. Only the
// underlying free command belongs with ordinary passes, even when a
// combined shortcut such as Approach & pass uses the same command key.
export function progression(v: View, a: Action, priority?: PriorityStep): 'ordinary' | 'fire' | undefined {
  if (a.kind !== 'continue') return
  const step = priority ?? priorityStep(v)
  if (step?.fires) return 'fire'
  if (a.playWarning || a.playWarningMessage || a.terms || a.creditCost !== undefined || a.clickCost) return
  if (step || (v.phase === 'movement' && v.run)) return 'ordinary'
}

// The actual jack-out decision also uses “continue”, but has no window.
export function decisionMessage(v: View, a: Action): Message {
  const step = a.kind === 'continue' && priorityStep(v)
  if (step) return step.labelMessage
  return a.labelMessage ?? msg('@legacy', a.label)
}

export function decisionLabel(v: View, a: Action) {
  return english(decisionMessage(v, a))
}
