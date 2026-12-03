import type { RoomInfo } from '../protocol.ts'
import type { Side } from '../types.ts'
import { tab } from './storage.ts'

export const chatReadKey = (match: string, side: Side) => 'read.' + match + '.' + side
export const roomReadKey = (r: RoomInfo) => 'roomRead.' + r.chatId + '.' + r.side

export function roomUnread(r: RoomInfo) {
  if (!r.chatId || !r.side || !r.chat?.length) return 0
  const read = Number(tab.get(roomReadKey(r)))
  return r.chat.filter(line => line.n > read && line.side !== r.side).length
}

// Only a deal for this pair continues the waiting-room conversation.
// The server rotates chatId whenever a player leaves or the seats rematch.
export function passRoomRead(before: RoomInfo[], after: RoomInfo[]) {
  for (const room of before) {
    if (room.match || !room.chatId || !room.side) continue
    const next = after.find(r => r.id === room.id)
    const samePair = next?.chatId === room.chatId && next.side === room.side
    if (samePair && !next.match) continue
    const read = tab.get(roomReadKey(room))
    if (samePair && next.match && read) tab.set(chatReadKey(next.match, room.side), read)
    tab.set(roomReadKey(room), null)
  }
}
