import type { opponentPaceMode } from '../protocol.ts'
import { stored } from './storage.ts'

type Mode = NonNullable<ReturnType<typeof opponentPaceMode>>

export function opponentPaceKey(player: string | null, mode: Mode | 'skirmish') {
  return `${player ?? 'guest'}.opponentSteps.${mode}`
}

// Explicit Auto (false) is a choice, too. A missing preference is the
// only case in which the opening tip should offer to change the default.
export function savedOpponentSteps(player: string | null, mode: Mode) {
  const choice = stored<unknown>(opponentPaceKey(player, mode), null)
  if (typeof choice === 'boolean') return choice
  if (mode === 'solo') {
    const legacy = stored<unknown>(opponentPaceKey(player, 'skirmish'), null)
    if (typeof legacy === 'boolean') return legacy
  }
}

export function defaultOpponentSteps(player: string | null, mode: Mode, soloSteps: boolean | undefined) {
  return mode === 'lessons' ? savedOpponentSteps(player, mode) ?? true : soloSteps ?? false
}
