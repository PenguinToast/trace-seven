import { decks, fixedList, formats, validate } from '../catalog.ts'
import { rival } from '../protocol.ts'
import type { Side } from '../types.ts'
import type { Limits } from './limits.ts'
import type { MatchStore } from './matchStore.ts'
import { id, seat, type Match, type Room, type Seat } from './model.ts'
import { check, cleanDeck, plain, selectSide, type Fields } from './validation.ts'

function newSeat(player: Seat, side: Side, format: string): Seat {
  const deck = fixedList(format) ? cleanDeck(decks[format + '-' + side], side, format) : undefined
  return { ...player, ready: false, deck }
}

export async function openRoom(store: MatchStore, quota: Limits, player: Seat, p: Fields) {
  check(typeof p.format === 'string' && Object.hasOwn(formats, p.format))
  check(p.title === undefined || plain(p.title, 64))
  check(p.private === undefined || typeof p.private === 'boolean')
  await quota.table([player.owner])
  const side = selectSide(p.side)
  const room: Room = {
    id: id(),
    seats: { [side]: newSeat(player, side, p.format) },
    title: p.title?.trim() || player.name + '’s table',
    format: p.format,
    private: p.private ?? true,
  }
  await store.saveRoom(room)
  return { value: room.id, rooms: true }
}

async function setReady(store: MatchStore, quota: Limits, room: Room, side: Side, ready: unknown) {
  const us = room.seats[side]!
  if (!us.deck && fixedList(room.format)) us.deck = newSeat(us, side, room.format).deck
  check(us.deck, 'Choose a legal deck first')
  check(typeof ready === 'boolean')
  // A waiting table (or a rematch) can outlive a ban-list update.
  if (ready) cleanDeck(us.deck, side, room.format)
  us.ready = ready
  const opponent = room.seats[rival(side)]
  if (!us.ready || !opponent?.ready) return
  // Do not expose the opposing deck or banned card in the reply.
  check(
    opponent.deck?.format === room.format && !validate(opponent.deck).length,
    'Your opponent needs to choose a legal deck again.',
  )
  await quota.start(us.owner, opponent.owner)
  const match = await store.create(room.seats as Record<Side, Seat>, room.title, { room: room.id })
  room.match = match.id
  return match
}

type RoomChange = 'join' | 'leave' | 'deck' | 'ready' | 'switch'

export async function changeRoom(
  store: MatchStore, quota: Limits, room: Room, player: Seat, op: RoomChange, p: Fields,
) {
  check(!room.match, 'This table is already in play')
  const side = seat(room, player.owner)
  let match: Match | undefined
  if (op === 'join') {
    const free = selectSide(p.side)
    check(!side && !room.seats[free], 'Seat is occupied')
    await quota.table([player.owner], true)
    room.seats[free] = newSeat(player, free, room.format)
  } else {
    check(side)
    const us = room.seats[side]!
    switch (op) {
      case 'deck':
        us.deck = cleanDeck(p.deck, side, room.format)
        us.ready = false
        break
      case 'ready':
        match = await setReady(store, quota, room, side, p.ready)
        break
      case 'leave':
      case 'switch': {
        const other = rival(side)
        if (op === 'switch') {
          check(!room.seats[other])
          room.seats[other] = newSeat({ ...player, name: player.account ? player.name : us.name }, other, room.format)
        }
        delete room.seats[side]
        if (room.seats[other]) room.seats[other].ready = false
        break
      }
    }
  }
  if (Object.keys(room.seats).length) await store.saveRoom(room)
  else await store.deleteRoom(room.id)
  return { rooms: true, match, value: room.id }
}

export async function voteRematch(store: MatchStore, quota: Limits, m: Match) {
  const room = await store.get('rooms', m.room!)
  check(room.match === m.id, 'Return to the lobby for the current match')
  const accepted = m.votes.length === 2
  if (accepted) {
    await quota.table([m.seats.corp.owner, m.seats.runner.owner])
    delete room.match
    if (m.swapSides) {
      // Move the players, never the opposing player's private deck.
      room.seats = {
        corp: newSeat(room.seats.runner!, 'corp', room.format),
        runner: newSeat(room.seats.corp!, 'runner', room.format),
      }
    } else for (const seat of Object.values(room.seats)) seat.ready = false
    await store.saveRoom(room)
  }
  await store.save(m)
  return { match: m, rooms: accepted }
}
