import type { Side } from '../types.ts'
import type { Policy, Stop } from './timing.ts'

// A paid window has two decisions. First find out whether to stop, asking
// card-specific questions only when needed. Then decide how to present it.
type Timing = { side: Side; window: Stop; runnerPassed: boolean; requested: boolean }

export function paidStop({ side, window, runnerPassed, requested }: Timing, active: Side,
    mode: Policy, action: boolean, held: boolean, kept: boolean) {
  if (kept || requested && side === active && action && mode === 'smart') return 'pass'
  if (held) return 'held'
  if (mode === 'smart') {
    if (window === 'response' && side === active && side === 'corp') return 'root'
    if (runnerPassed && side === 'runner') return 'pass'
    if (window === 'start-window' && side === 'runner' && active === 'corp') return 'install'
  }
  return 'evaluate'
}

export function paidPrompt({ side, window }: Timing, mode: Policy, displaced: boolean, kept: boolean,
    combine: boolean, queued: boolean, preview: boolean, reason?: string) {
  if (!displaced && mode === 'smart' && reason !== 'held') {
    if (combine && window === 'movement' && side === 'runner' && (!reason || queued)) return 'movement'
    if (preview && !kept) return 'preview'
  }
  return reason ? 'prompt' : 'pass'
}
