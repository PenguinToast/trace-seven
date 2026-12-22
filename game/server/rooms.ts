import { isDeepStrictEqual } from 'node:util'
import type { Client } from 'pg'
import { msg } from '../engine/messages.ts'
import { decks, fixedList, knownFormat } from '../catalog.ts'
import { chosenFormat, validChoice } from '../ruleChoice.ts'
import { rival, roomTitleLimit, roomVisitInterval, tableName, type ChatEvent, type RoomDefaults } from '../protocol.ts'
import type { Side } from '../types.ts'
import type { Limits } from './limits.ts'
import type { MatchStore } from './matchStore.ts'
import { id, identityPrinting, newWatchInvite, roomActivityMinute, roomViewing, seat, seatOwners, type Match, type Room, type Seat } from './model.ts'
import { appendChat } from './chat.ts'
import { check, cleanDeck, deckPrintings, plain, registrationIssues, selectCardBack, selectPrintings, selectSide, type Fields } from './validation.ts'

function newSeat(player: Seat, side: Side, format: string): Seat {
  const deck = fixedList(format) ? cleanDeck(decks[format + '-' + side], side, format) : undefined
  return { ...player, ready: false, deck }
}

export async function readRoomDefaults(db: Client, owner: string) {
  const { rows } = await db.query<{ room_defaults: RoomDefaults | null }>(
    'SELECT room_defaults FROM accounts WHERE owner=$1', [owner])
  return rows[0]?.room_defaults ?? null
}

export async function openRoom(db: Client, store: MatchStore, quota: Limits, player: Seat, p: Fields) {
  check(typeof p.format === 'string' && knownFormat(p.format))
  // Never silently change the edition reviewed on an older client.
  check(p.ruleChoice === undefined ||
    (validChoice(p.ruleChoice, 'room') && chosenFormat(p.ruleChoice) === p.format))
  check(p.title === undefined || plain(p.title, roomTitleLimit),
    msg('Use up to {0} characters for the room name, without control characters.', roomTitleLimit))
  check(p.private === undefined || typeof p.private === 'boolean')
  check(p.openDecklists === undefined || typeof p.openDecklists === 'boolean')
  check(p.livePointers === undefined || typeof p.livePointers === 'boolean')
  // Old servers reject the string form, so a restricted public room
  // cannot silently become watchable during a rolling deployment.
  const independent = typeof p.spectators === 'string'
  check(p.spectators === undefined || typeof p.spectators === 'boolean' ||
    p.spectators === 'public' || p.spectators === 'link' || p.spectators === 'off')
  check(p.publicSpectators === undefined || typeof p.publicSpectators === 'boolean')
  check(!independent || p.publicSpectators === undefined)
  check(p.allowSpectatorChat === undefined || typeof p.allowSpectatorChat === 'boolean')
  check(!p.publicSpectators || (p.private !== false && p.spectators === true))
  check(p.fullInfo === undefined || typeof p.fullInfo === 'boolean')
  check(p.publicFullInfo === undefined || typeof p.publicFullInfo === 'boolean')
  const isPublic = p.private === false
  const audience = typeof p.spectators === 'string' ? p.spectators
    : isPublic || p.publicSpectators ? 'public' : p.spectators ? 'link' : 'off'
  const spectators = audience !== 'off'
  check(!p.fullInfo || spectators)
  check(!p.publicFullInfo || (p.fullInfo && audience === 'public'),
    'Public full-information viewing requires public spectators and full information.')
  await quota.table([player.owner])
  const side = selectSide(p.side)
  const title = p.title?.trim()
  const host = newSeat(player, side, p.format)
  if (!title) host.namesTable = true
  const watchInvite = independent && audience === 'link' ? newWatchInvite() : undefined
  const room: Room = {
    id: id(),
    lastActiveAt: Date.now(),
    seats: { [side]: host },
    title: title || tableName(player.name),
    format: p.format,
    private: !isPublic || audience !== 'public',
    publicSeats: (independent && isPublic) || undefined,
    openDecklists: p.openDecklists || undefined,
    // Only clients that displayed the option may enable it.
    livePointers: p.livePointers,
    spectators: watchInvite ? undefined : spectators,
    watchInvite,
    chatId: spectators ? id() : undefined,
    publicSpectators: (!isPublic && audience === 'public') || undefined,
    allowSpectatorChat: p.allowSpectatorChat !== false,
    fullInfo: p.fullInfo === true,
    publicFullInfo: p.publicFullInfo === true,
  }
  await store.saveRoom(room)
  const defaults: RoomDefaults = {
    side, format: room.format, openDecklists: !!room.openDecklists, isPublic, audience,
    ruleChoice: p.ruleChoice,
    hidden: room.publicFullInfo ? 'public' : room.fullInfo ? 'link' : 'off',
    allowSpectatorChat: !!room.allowSpectatorChat, livePointers: room.livePointers,
  }
  // Older clients can't select an audience with public seats, and some
  // omit live pointers. Preserve those saved choices under the account lock.
  await db.query(`
    UPDATE accounts SET room_defaults =
      jsonb_strip_nulls(jsonb_build_object('livePointers', room_defaults->'livePointers')) ||
      CASE
      WHEN $3 AND room_defaults->>'audience' IN ('off','link','public')
        THEN jsonb_set($2::jsonb, '{audience}', room_defaults->'audience')
      ELSE $2::jsonb END
    WHERE owner=$1`, [player.owner, JSON.stringify(defaults), isPublic && !independent])
  return { value: room.id, rooms: true }
}

async function setReady(store: MatchStore, quota: Limits, room: Room, side: Side, p: Fields) {
  const { ready } = p
  const us = room.seats[side]!
  if (!us.deck && fixedList(room.format)) us.deck = newSeat(us, side, room.format).deck
  check(us.deck, 'Choose a legal deck first')
  check(typeof ready === 'boolean')
  check(ready || us.ready, 'You are already unready.')
  const audience = roomViewing(room)
  const spectators = audience !== 'off'
  const viewing = room.publicFullInfo ? 'lobbyFull'
    : room.watchInvite && spectators ? (room.fullInfo ? 'inviteFull' : 'inviteBoard')
    : room.publicSpectators ? (room.fullInfo ? 'publicFull' : 'publicBoard')
    : room.fullInfo ? 'full' : room.spectators ? 'board' : undefined
  // A ready action on an older replica rewrites this same field, so it
  // cannot preserve stale consent to share a previous deck.
  const cards = room.openDecklists ? `openDecklists:${viewing ?? 'off'}` as const : viewing
  const consent = room.livePointers ? `livePointers:${cards ?? 'off'}` as const : cards
  check(!ready || !room.livePointers || p.livePointers === true, 'Both players must agree to live pointers.')
  check(!ready || !room.openDecklists || p.openDecklists === true, 'Both players must agree to open decklists.')
  check(!ready || !spectators || p.spectators === true, 'This room allows spectators. Refresh and review before you ready up.')
  check(!ready || !room.publicSpectators || p.publicSpectators === true, 'Both players must agree to public spectators.')
  check(!ready || !room.publicFullInfo || (p.publicFullInfo === true && p.fullInfo === true),
    'Both players must agree to public full-information viewing.')
  check(!ready || !room.fullInfo || p.fullInfo === true, 'Both players must agree to the full-information link.')
  // A waiting table (or a rematch) can outlive a ban-list update.
  if (ready) cleanDeck(us.deck, side, room.format)
  const cardBack = ready ? selectCardBack(p.cardBack) : undefined
  const printings = ready ? deckPrintings(side, us.deck, selectPrintings(p.printings)) : undefined
  const cardAnimations = ready ? await store.selectCardAnimations(us.owner, p.cardAnimations) : undefined
  check(!ready || !us.ready || us.cardBack !== cardBack || us.viewingConsent !== consent ||
    !isDeepStrictEqual(us.cardAnimations, cardAnimations) ||
    !isDeepStrictEqual(us.printings, printings), 'You are already ready.')
  us.printings = printings
  us.cardAnimations = cardAnimations
  us.cardBack = cardBack
  us.ready = ready
  us.viewingConsent = ready ? consent : undefined
  const opponent = room.seats[rival(side)]
  if (!us.ready || !opponent?.ready) return
  // A seat can ready up on an older replica during a rolling deployment.
  check(!consent || opponent.viewingConsent === consent, 'Your opponent must review the viewing policy and ready up again.')
  if (opponent.cardAnimations)
    opponent.cardAnimations = await store.selectCardAnimations(opponent.owner, opponent.cardAnimations)
  // Do not expose the opposing deck or banned card in the reply.
  check(
    opponent.deck?.format === room.format && !registrationIssues(opponent.deck).length,
    'Your opponent needs to choose a legal deck again.',
  )
  await quota.start(us.owner, opponent.owner)
  const match = await store.create(room.seats as Record<Side, Seat>, room.title, {
    room: room.id, spectators, listed: !room.private, publicSeats: room.publicSeats,
    openDecklists: room.openDecklists, livePointers: room.livePointers,
    publicSpectators: room.publicSpectators,
    publicFullInfo: room.publicFullInfo,
    allowSpectatorChat: room.allowSpectatorChat,
    messages: room.messages,
    watchKey: audience === 'invite' ? id() : undefined,
    fullKey: room.fullInfo ? id() : undefined,
  })
  // The ID lets a reconnecting tab carry its read marker over to this
  // match only. From here on the message text lives at the table.
  delete room.messages
  for (const seat of [us, opponent])
    seat.printings = identityPrinting(seat.deck?.identity, match.printings)
  room.match = match.id
  return match
}

// Only roomEvent goes to chat. The account that took a seat stays
// internal to the replicas, independent of its display name.
export type RoomUpdates = {
  rooms?: boolean; roomChat?: string[]; spectatorRoom?: string
  // Keep rooms=true so older replicas also refresh a changed activity minute.
  activityOnly?: boolean
  // Preserve the deal notice if another replica has already finished the game.
  starting?: string
  roomEvent?: ChatEvent; seatedOwner?: string
  expiredRooms?: string[]
}

// Use the same row lock as join, ready and rematch. Leave busy rooms for
// the next sweep and bound the list of closed invitations in each NOTIFY.
export async function sweepWaitingRooms(db: Client, now = Date.now()) {
  const { rows } = await db.query<{ id: string }>(`
    WITH due AS (
      SELECT id, coalesce(data::json->>'lastActiveAt', data::json->>'graceStartedAt') IS NULL AS undated
      FROM rooms WHERE data::json->>'match' IS NULL
        AND coalesce(data::json->>'lastActiveAt', data::json->>'graceStartedAt', '0')::bigint <= $1
      LIMIT 32 FOR UPDATE SKIP LOCKED
    ), grace AS (
      UPDATE rooms SET data = (data::jsonb || jsonb_build_object('graceStartedAt', $2::bigint))::text
      FROM due WHERE rooms.id = due.id AND due.undated
    )
    DELETE FROM rooms USING due WHERE rooms.id = due.id AND NOT due.undated RETURNING rooms.id`,
    [now - 24 * 60 * 60_000, now])
  return rows.map(r => r.id)
}

type RoomChange = 'join' | 'leave' | 'deck' | 'ready' | 'switch' | 'roomChat' | 'roomActive'

function markActive(room: Room) {
  delete room.graceStartedAt
  room.lastActiveAt = Date.now()
}

export async function postRoomChat(store: MatchStore, room: Room, player: Seat, side: Side | undefined, text: unknown) {
  const value = appendChat(room, player, side, text)
  const previous = roomActivityMinute(room)
  if (side) markActive(room)
  await store.saveRoom(room)
  // Only refresh the whole directory when its displayed minute changes.
  const roomChat = previous === roomActivityMinute(room) ? seatOwners([room]) : undefined
  return { rooms: true, roomChat, spectatorRoom: roomViewing(room) !== 'off' ? room.id : undefined, value }
}

export async function changeRoom(
  store: MatchStore, quota: Limits, room: Room, player: Seat, op: RoomChange, p: Fields,
) {
  check(!room.match, 'This table is already in play')
  const side = seat(room, player.owner)
  let match: Match | undefined
  let roomEvent: ChatEvent | undefined
  if (op === 'join') {
    const free = selectSide(p.side)
    check(!side && !room.seats[free], 'Seat is occupied')
    await quota.table([player.owner], true)
    room.seats[free] = newSeat(player, free, room.format)
    roomEvent = { room: room.id, name: player.name, side: free, joined: true, at: Date.now() }
    // A shared conversation can already be open between the host and spectators.
    room.chatId ??= id()
  } else {
    check(side)
    const us = room.seats[side]!
    switch (op) {
      case 'roomActive':
        // An app-wide visit may have raced another player taking the seat.
        if (p.openOnly && ((room.private && !room.publicSeats) || room.seats[rival(side)])) return {}
        // Coalesce visits from multiple tabs and recent seat actions.
        if (Date.now() - (room.lastActiveAt ?? 0) < roomVisitInterval / 2) return {}
        break
      case 'roomChat': {
        const { chatId } = room
        check(chatId && chatId === p.chatId, 'The seats changed. Check who joined before sending.')
        return postRoomChat(store, room, player, side, p.text)
      }
      case 'deck':
        us.deck = cleanDeck(p.deck, side, room.format)
        delete us.printings
        us.ready = false
        break
      case 'ready':
        match = await setReady(store, quota, room, side, p)
        break
      case 'leave':
      case 'switch': {
        const other = rival(side)
        if (op === 'leave') roomEvent = { room: room.id, name: player.name, side, joined: false, at: Date.now() }
        if (op === 'switch') {
          check(!room.seats[other])
          room.seats[other] = newSeat({ ...player, namesTable: us.namesTable, name: player.account ? player.name : us.name }, other, room.format)
        } else if (us.namesTable && room.seats[other]) {
          room.seats[other].namesTable = true
          room.title = tableName(room.seats[other].name)
        }
        delete room.seats[side]
        delete room.messages
        room.chatId = roomViewing(room) !== 'off' ? id() : undefined
        // Taking and immediately leaving an open seat must never grant
        // continued access to another pair's link-only game.
        if (op === 'leave' && room.watchInvite) room.watchInvite = newWatchInvite()
        if (room.seats[other]) {
          room.seats[other].ready = false
          delete room.seats[other].printings
        }
        break
      }
    }
  }
  const occupied = Object.keys(room.seats).length > 0
  if (occupied) {
    if (room.match) {
      delete room.lastActiveAt
      delete room.graceStartedAt
    } else markActive(room)
    await store.saveRoom(room)
  } else await store.deleteRoom(room.id)
  const refreshViewers = roomViewing(room) !== 'off' && (match || op === 'leave' || op === 'switch' || op === 'join')
  return { rooms: true, match, starting: match?.room, value: room.id, roomEvent, spectatorRoom: refreshViewers ? room.id : undefined,
    seatedOwner: op === 'join' ? player.owner : undefined }
}

export async function voteRematch(store: MatchStore, quota: Limits, m: Match) {
  const room = await store.get('rooms', m.room!)
  check(room.match === m.id, 'Return to the lobby for the current match')
  const accepted = m.votes.length === 2
  if (accepted) {
    m.spectators = false
    delete m.watchKey
    delete m.fullKey
    delete m.publicFullInfo
    await quota.table([m.seats.corp.owner, m.seats.runner.owner])
    delete room.match
    markActive(room)
    if (!room.private && !room.publicSeats) room.spectators = true // Legacy public table.
    delete room.messages
    room.chatId = id()
    if (m.swapSides) {
      // Move the players, never the opposing player's private deck.
      room.seats = {
        corp: newSeat(room.seats.runner!, 'corp', room.format),
        runner: newSeat(room.seats.corp!, 'runner', room.format),
      }
    }
    for (const seat of Object.values(room.seats)) {
      seat.ready = false
      delete seat.viewingConsent
      delete seat.printings
    }
    await store.saveRoom(room)
  }
  await store.save(m)
  return { match: m, rooms: accepted }
}
