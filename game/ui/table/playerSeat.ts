import { catalogKey, formatMessage, type Translate } from '../i18n/messages.ts'
import type { Side } from '../../types.ts'
import { difficulty } from '../../protocol.ts'
import { cast } from '../../story/index.ts'
import { playerName } from '../playerName.ts'
import type { TableProps } from './useTableControls.ts'

export type SeatMatch = Pick<TableProps, 'snap' | 'chapter' | 'opponentOnline' | 'waiting' | 'review'>

// The header and the inspector describe the same seat, including when the
// viewer changes perspective or a local replay has no player names.
export function playerSeat(match: SeatMatch, side: Side, t: Translate = formatMessage) {
  const { snap, chapter, opponentOnline, waiting } = match
  const b = snap.brief
  const self = !snap.spectator && side === b.side
  const aiName = t(catalogKey(chapter?.opponent || difficulty[b.level ?? 0]))
  const role = t(side === 'corp' ? 'Corp' : 'Runner')
  const name = snap.spectator ? snap.spectator[side] || role : self
    ? chapter ? t('You') + ' · ' + t(cast[side === 'runner' ? 'Iara' : 'Celia'].name) : t('You')
    : b.opponent ? playerName(b.opponent) : b.room || snap.openHands ? t('Opponent') : aiName
  const presence = !self && !b.winner && !waiting && opponentOnline !== undefined
    ? opponentOnline ? 'Online' : 'Offline'
    : undefined
  return { name, role, presence, self }
}
