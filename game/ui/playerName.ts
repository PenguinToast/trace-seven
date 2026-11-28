import type { SeatInfo } from '../protocol.ts'
import type { Side } from '../types.ts'

export const sideName = (side: Side) => side === 'corp' ? 'Corp' : 'Runner'

export function playerName(seat: Pick<SeatInfo, 'name' | 'account'>) {
  if (seat.account) return '@' + seat.name
  return seat.name === 'Guest' ? 'Guest' : 'Guest · ' + seat.name
}
