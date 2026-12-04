import { stops } from './engine/timing.ts'
import { cards } from './catalog.ts'
import type { Action, Face, View } from './types.ts'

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
  phase: string
  label: string
  detail?: string
  fires?: boolean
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
  const phase = stops[window]
  const own = v.decision === v.active
  const active = v.active === 'corp' ? 'Corp' : 'Runner'
  const runner = v.decision === 'runner'
  const forced = v.run?.traversal === null
  switch (window) {
    case 'start-window':
      return {
        phase: 'Before the ' + active + ' turn',
        label: own ? 'Start turn' : 'Let ' + active + ' start',
        detail: v.active === 'corp'
          ? 'Turn-start effects resolve first. Then the Corp draws a card for free.'
          : 'Turn-start effects resolve before the Runner’s first action.',
      }
    case 'response':
      if (own && v.responding) {
        const requester = v.responding === 'corp' ? 'Corp' : 'Runner'
        return {
          phase: requester + ' wants to respond',
          label: 'Let ' + requester + ' respond',
          detail: 'You can act first. Passing lets the ' + requester + ' respond immediately.',
        }
      }
      return v[v.active].clicks
        ? { phase: 'Before the next action', label: own ? 'Choose next action' : 'Let ' + active + ' act' }
        : { phase: 'After the last click', label: 'Continue to turn end' }
    case 'end-window':
      return {
        phase: 'End of the ' + active + ' turn',
        label: own ? 'Finish turn' : 'Let ' + active + ' finish',
        detail: 'The discard step is over. End-of-turn effects come next.',
      }
    case 'initiation':
      return { phase, label: v.run?.position ? 'Approach first ice' : 'Proceed to jack-out decision' }
    case 'approach-ice':
    case 'encounter-ice': {
      // Bypassing ice or redirecting a run can leave the original window
      // open, even though the ice is no longer being approached or faced.
      const ice = v.run?.phase === window
        ? v.servers.flatMap(s => s.ice).find(f => f.uid === v.run?.ice)
        : undefined
      if (!ice) return { phase: forced ? 'Encounter ends' : 'Movement', label: forced ? 'Finish encounter' : 'Continue run' }
      if (window === 'approach-ice')
        return { phase, label: ice.rezzed ? 'Encounter ice' : runner ? 'Let Corp decide on rez' : 'Leave unrezzed' }
      const unbroken = ice.subs?.filter(s => !s.broken && !s.fired)
      const live = unbroken?.length
      if (live === 0) return { phase, label: forced ? 'Finish encounter' : 'Continue past ice' }
      if (!live) return { phase, label: 'Continue encounter' }
      if (!runner) return { phase, label: 'Continue to subroutines' }
      const effect = unbroken?.[0].subEffect
      if (effect?.replacement && unbroken?.every(s => s.subEffect?.replacement === effect.replacement))
        return { phase, label: 'Resolve ' + (live > 1 ? live + ' × ' : '') + effect.replacement, fires: true }
      if (!forced && live === 1 && effect?.end === 'run' && Object.keys(effect).length === 1)
        return { phase, label: 'Let ' + (cards[ice.id ?? '']?.title ?? 'the ice') + ' end the run', fires: true }
      return { phase, label: 'Let ' + live + (live === 1 ? ' subroutine fire' : ' subroutines fire'), fires: true }
    }
    case 'movement':
      return {
        phase: 'Before jack out',
        label: runner ? 'Proceed to jack-out decision' : 'Let Runner decide',
        detail: 'The Runner can still jack out at the next step.',
      }
    case 'inward':
      return { phase, label: 'Continue to next ice' }
    case 'approach-server':
      return v.run?.phase === 'movement'
        ? { phase: 'Movement', label: 'Continue run' }
        : { phase: 'Before server effects', label: runner ? 'Approach server' : 'Let Runner approach',
            detail: 'Resolve approach effects next. If the run continues, successful-run effects come before access.' }
  }
}

// The actual jack-out decision also uses “continue”, but has no window.
export function decisionLabel(v: View, a: Action) {
  if (a.kind === 'continue') return priorityStep(v)?.label ?? a.label
  return a.label
}
