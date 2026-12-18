import { recentActivityWindow, type RoomInfo } from '../../protocol.ts'

const openSeatWindow = 12 * 60 * 60_000

export function isLive(room: RoomInfo) {
  return room.status === 'playing' || !!room.match
}

export function hasSeat(room: RoomInfo) {
  return !isLive(room) && !room.private && (!room.seats.corp || !room.seats.runner)
}

export function onlineSeats(room: RoomInfo) {
  const { corp, runner } = room.seats
  return corp || runner ? Number(!!corp?.online) + Number(!!runner?.online) : undefined
}

export function mobileHost(room: RoomInfo) {
  return hasSeat(room) && !!(room.seats.corp ?? room.seats.runner)?.mobile
}

// Only filter the directory. A masked private listing has no presence
// signal, and spectators cannot make an idle table active.
export function activeListing(room: RoomInfo, now: number) {
  const window = hasSeat(room) ? openSeatWindow : recentActivityWindow
  return room.lastActiveAt !== undefined && now - room.lastActiveAt < window &&
    (room.private || !!onlineSeats(room) || mobileHost(room))
}
