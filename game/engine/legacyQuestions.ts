import type { Piece } from './api.ts'
import type { Match } from './match.ts'
import { def } from './pieces.ts'
import type { NextEvent } from './timing.ts'

// Older saves can stop in the middle of a priority decision. Their recorded
// menus must stay reproducible for that decision and for recorded solutions.
const originalQuestions = new Set([
  'anoetic_void', 'baker', 'cayambe_grid', 'manegarm_skunkworks',
  'adrian_seis', 'clearinghouse', 'isaac_liberdade', 'supercorridor',
  'tsakhia_bankhar_gantulga', 'underdome_irregulars', 'vovo_ozetti',
])

export function supportsEarlyQuestion(g: Match, source: Piece, event: NextEvent): boolean {
  if (g.publicPicks) return true
  return !def(source).questions?.[event]?.publicTargets && (g.publicQuestions || originalQuestions.has(source.id))
}
