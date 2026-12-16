import { recentActivityWindow, type RoomInfo } from '../../protocol.ts'

export function onlineSeats(room: RoomInfo) {
  const { corp, runner } = room.seats
  return corp || runner ? Number(!!corp?.online) + Number(!!runner?.online) : undefined
}

// Only filter the directory. A masked private listing has no presence
// signal, and spectators cannot make an idle table active.
export function activeListing(room: RoomInfo, now: number) {
  return room.lastActiveAt !== undefined && now - room.lastActiveAt < recentActivityWindow &&
    (room.private || !!onlineSeats(room))
}
