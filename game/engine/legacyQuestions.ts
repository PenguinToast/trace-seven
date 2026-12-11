import type { Piece } from './api.ts'
import type { Match } from './match.ts'

// Older saves can stop in the middle of a priority decision. Their recorded
// menus predate inference and must stay reproducible until the game ends.
const originalQuestions = new Set([
  'anoetic_void', 'baker', 'cayambe_grid', 'manegarm_skunkworks',
  'adrian_seis', 'clearinghouse', 'isaac_liberdade', 'supercorridor',
  'tsakhia_bankhar_gantulga', 'underdome_irregulars', 'vovo_ozetti',
])

export function supportsEarlyQuestion(g: Match, source: Piece): boolean {
  return !!g.publicQuestions || originalQuestions.has(source.id)
}
