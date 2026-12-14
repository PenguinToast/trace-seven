import type { RoomInfo } from '../../protocol.ts'

// A visible waiting room renews every five minutes. Allow a couple of
// missed visits, and the same thinking time between moves in a game.
const activeWindow = 15 * 60_000

export function onlineSeats(room: RoomInfo) {
  const { corp, runner } = room.seats
  return corp || runner ? Number(!!corp?.online) + Number(!!runner?.online) : undefined
}

// Only filter the directory. A masked private listing has no presence
// signal, and spectators cannot make an idle table active.
export function activeListing(room: RoomInfo, now: number) {
  return room.lastActiveAt !== undefined && now - room.lastActiveAt < activeWindow &&
    (room.private || !!onlineSeats(room))
}
