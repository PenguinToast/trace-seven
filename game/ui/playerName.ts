import type { Side } from '../types.ts'
import { skillLabels } from '../protocol.ts'
export { playerName } from '../protocol.ts'

export const sideName = (side: Side) => side === 'corp' ? 'Corp' : 'Runner'

export function adaptiveSkill(tier: number) {
  const base = tier < 0 ? 'Intro' : skillLabels[Math.floor(tier)]
  return Number.isInteger(tier) ? base : base + '+'
}
