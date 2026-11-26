import type { PlaySpeed } from '../playSpeed.ts'
import type { View } from '../types.ts'

const delays = {
  relaxed: { action: 3000, encounter: 2000, step: 1100 },
  steady: { action: 1900, encounter: 1300, step: 700 },
  quick: { action: 590, encounter: 425, step: 230 },
}

// Time the board the human just saw. The AI's hand, menu and next play
// must never affect how long a priority window stays open.
export function opponentDelay(speed: PlaySpeed, revision: number, { phase, resources }: Pick<View, 'phase' | 'resources'>) {
  // There's no previous play to read before the Corp keeps or redraws.
  // Let the Runner reach the opening hand and lesson tour promptly.
  if (!revision && phase === 'mulligan') return delays.quick.action
  const delay = delays[speed]
  if (phase === 'action' || phase === 'mulligan') return delay.action
  if (phase === 'approach-ice' || phase === 'encounter-ice' || phase === 'access') return delay.encounter
  // Even a short step can follow a payment or tag change worth reading.
  return speed !== 'quick' && resources?.length ? delay.encounter : delay.step
}
