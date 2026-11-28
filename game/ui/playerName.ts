import type { Side } from '../types.ts'
export { playerName } from '../protocol.ts'

export const sideName = (side: Side) => side === 'corp' ? 'Corp' : 'Runner'
