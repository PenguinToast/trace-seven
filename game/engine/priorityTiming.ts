import type { Side } from '../types.ts'
import type { Policy, Stop } from './timing.ts'
import { nativePriority } from './native.ts'

// A paid window has two decisions. First find out whether to stop, asking
// card-specific questions only when needed. Then decide how to present it.
// Both calls are scalar. Options, plans and unrevealed cards stay local.
const flags = {
  runner: 1, active: 2, smart: 4, start: 8, response: 16, movement: 32,
  held: 64, kept: 128, requested: 256, action: 512, runnerPassed: 1024,
  always: 2048, able: 4096, options: 8192, displaced: 16384, combine: 32768,
  queued: 65536, preview: 131072, stop: 262144,
} as const
const decisions = ['pass', 'held', 'root', 'install', 'evaluate', 'always', 'able', 'movement', 'preview', 'prompt'] as const
type Timing = { side: Side; window: Stop; runnerPassed: boolean; requested: boolean }

export function paidStop({ side, window, runnerPassed, requested }: Timing, active: Side,
    mode: Policy, action: boolean, held: boolean, kept: boolean, options: number) {
  if (nativePriority) {
    const bits = (side === 'runner' ? flags.runner : 0) | (side === active ? flags.active : 0) |
      (window === 'start-window' ? flags.start : window === 'response' ? flags.response : 0) |
      (mode === 'smart' ? flags.smart : mode === 'always' ? flags.always : mode === 'able' ? flags.able : 0) |
      (held ? flags.held : 0) | (kept ? flags.kept : 0) | (options ? flags.options : 0) |
      (requested ? flags.requested : 0) | (action ? flags.action : 0) | (runnerPassed ? flags.runnerPassed : 0)
    return decisions[nativePriority(0, bits)]
  }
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
  if (nativePriority) {
    const bits = (side === 'runner' ? flags.runner : 0) | (window === 'movement' ? flags.movement : 0) |
      (mode === 'smart' ? flags.smart : 0) | (displaced ? flags.displaced : 0) |
      (kept ? flags.kept : 0) | (combine ? flags.combine : 0) | (queued ? flags.queued : 0) |
      (preview ? flags.preview : 0) | (reason ? flags.stop : 0) | (reason === 'held' ? flags.held : 0)
    return decisions[nativePriority(1, bits)]
  }
  if (!displaced && mode === 'smart' && reason !== 'held') {
    if (combine && window === 'movement' && side === 'runner' && (!reason || queued)) return 'movement'
    if (preview && !kept) return 'preview'
  }
  return reason ? 'prompt' : 'pass'
}
