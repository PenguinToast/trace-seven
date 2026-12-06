import type { Side } from '../../types.ts'
import { skillName } from '../../protocol.ts'
import { cast } from '../../story/index.ts'
import { adaptiveSkill, playerName } from '../playerName.ts'
import type { TableProps } from './useTableControls.ts'

export type SeatMatch = Pick<TableProps, 'snap' | 'chapter' | 'opponentOnline' | 'waiting' | 'review'>

// The header and the inspector describe the same seat, including when the
// viewer changes perspective or a local replay has no player names.
export function playerSeat(match: SeatMatch, side: Side) {
  const { snap, chapter, review, opponentOnline, waiting } = match
  const b = snap.brief
  const self = !snap.spectator && side === b.side
  const tier = !self && !review ? snap.botTier : undefined
  const aiName = tier === undefined ? chapter?.opponent || skillName(b.level || 0) + ' AI'
    : chapter ? adaptiveSkill(tier) + ' · ' + chapter.opponent : 'Auto · ' + adaptiveSkill(tier)
  const role = side === 'corp' ? 'Corp' : 'Runner'
  const name = snap.spectator ? snap.spectator[side] || role : self
    ? chapter ? 'You · ' + cast[side === 'runner' ? 'Iara' : 'Celia'].name : 'You'
    : b.opponent ? playerName(b.opponent) : b.room || snap.openHands ? 'Opponent' : aiName
  const presence = !self && !b.winner && !waiting && opponentOnline !== undefined
    ? opponentOnline ? 'Online' : 'Offline'
    : undefined
  return { name, role, presence, self }
}
