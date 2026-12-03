import type { Brief } from '../protocol.ts'
import type { CardStyle } from '../cardStyles.ts'
import { systemArtPaths, systemPrintings } from './physical.ts'
import { control, systemIds, type System } from './systems.ts'

export const overdriveArt = (id: string, motion = false) =>
  '/heist-art/' + id + (motion ? '_overdrive_live.svg' : '_overdrive.svg')
export const overdriveId = (system: System) => 'overdrive_' + system

// A system changes sides and card type during a heist. Collect and equip
// its four printings together so the art follows that transformation.
export const overdrive: CardStyle[] = systemIds.map(system => ({
  id: overdriveId(system),
  name: 'Overdrive',
  slot: 'heist_' + system,
  prints: systemPrintings.filter(p => p.system === system)
    .map(({ card }) => ({ card: card.id, art: overdriveArt(card.id), motion: overdriveArt(card.id, true) })),
}))

// Generated SVGs are served under a stricter policy than regular media.
export const heistArtPaths = new Set([...systemArtPaths,
  ...systemPrintings.flatMap(({ card }) => [overdriveArt(card.id), overdriveArt(card.id, true)]),
])

type Result = Pick<Brief, 'heist' | 'winner' | 'heistAbandoned'>

export function overdriveRewards({ heist, winner, heistAbandoned }: Result) {
  if (!heist?.sites || heist.job !== 'hq' || winner !== 'runner' || heistAbandoned) return []
  return control(heist).runner.map(overdriveId)
}

// Old collections tracked clears by signature, not the hardware on the
// table. Only credit victories we can reconstruct from settled matches.
export function pastOverdrive(games: Result[], attempts: number) {
  return games.flatMap(m => m.heist && m.heist.attempt <= attempts ? overdriveRewards(m) : [])
}
