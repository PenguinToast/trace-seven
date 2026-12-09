import type { Client } from 'pg'
import { ended } from '../heist/model.ts'
import { playbackTape } from '../engine/playback.ts'
import { compactTape } from '../engine/recordedMessages.ts'
import { compactReplayVersion, playbackVersion, type PlaybackTape, type CompactTape, matchQueryLimit, movePrefix, replayExpired, rival, type BoardPlan, type Tape } from '../protocol.ts'
import { chapterCount } from '../story/index.ts'
import { playSpeed, type PlaySpeed } from '../playSpeed.ts'
import type { Side } from '../types.ts'
import type { Limits } from './limits.ts'
import type { LegacyBookmark } from './history.ts'
import type { MatchStore } from './matchStore.ts'
import { allowsSpectatorChat, rewindRestriction, guidedLesson, isSolo, roomInfo, seat, seatOwners, snapshot, type Head, type Match, type Seat } from './model.ts'
import { changeRoom, openRoom, postRoomChat, voteRematch, type RoomUpdates } from './rooms.ts'
import { appendChat, chatLines, spectatorChatEnabled } from './chat.ts'
import { linkedPerspective, replayLink, setReplayLink } from './replayLinks.ts'
import { permitsViewing, subscribe, viewingSnapshot, type Subscription } from './spectator.ts'
import { soloRematch, startSolo } from './solo.ts'
import { puzzleSolution } from './puzzleSolution.ts'
import { adminDirectory, closeReport } from './adminDirectory.ts'
import { adminReplay, adminSnapshot } from './adminPlayback.ts'
import { check, roomUnavailable, identifier, isRecord, plain, type Fields } from './validation.ts'

// Resolve the transaction type and per-owner budgets before touching storage.
// The dispatch below must handle every operation in this allowlist.
const read = { access: 'read', cost: 1, lobby: false } as const
// Only projections that need no live engine, scheduling or subscription changes.
const archive = { ...read, archive: true, cost: 20 } as const
const write = { access: 'write', cost: 1, lobby: false } as const
const lobby = { ...write, lobby: true }
const adminOperations = {
  adminDirectory: { ...read, cost: 5 }, adminCloseReport: write,
  adminSpectate: { ...read, cost: 5 }, adminLog: archive, adminReplay: archive,
}
const operations = {
  ...adminOperations,
  playSpeed: read,
  reportBug: { ...write, cost: 10 },
  matchHistory: { ...read, cost: 3 }, chapterAttempt: { ...read, cost: 3 },
  solo: { ...write, cost: 20 }, abandonHeist: write,
  room: lobby, inspect: read, join: lobby, leave: lobby, deck: lobby, ready: lobby, switch: lobby,
  followLobby: { ...read, cost: 5 }, lobbyChat: { ...write, cost: 5 }, roomChat: lobby,
  followSpectators: { ...read, cost: 5 }, spectatorChat: { ...write, cost: 5 },
  watch: read, log: { ...archive, cost: 1 }, history: archive, replay: archive,
  replayLink: read, setReplayLink: write, linkedReplay: archive, puzzleSolution: { ...read, cost: 20 },
  spectate: { ...read, cost: 5 }, unfollow: read, spectatorLog: archive, closeViewing: write,
  chat: write, move: write, rewind: { ...write, cost: 20 }, answer: write, share: write,
  rematch: { ...lobby, cost: 20 }, swapRematch: { ...lobby, cost: 20 }, dismissOffer: write,
}
type Operation = keyof typeof operations
export const commandNames = Object.keys(operations)

// Routing is only a hint. Dispatch checks the session and policy after dequeue.
export function routeFrame(frame: unknown) {
  const name = isRecord(frame) ? frame.op : undefined
  const op = typeof name === 'string' && Object.hasOwn(operations, name) ? name as Operation :
    name === 'hello' ? 'hello' : 'invalid'
  const work = op !== 'hello' && op !== 'invalid' && 'archive' in operations[op] ? 'archive' : 'command'
  return { op, work } as const
}
export type FrameRoute = ReturnType<typeof routeFrame>

// New commands are account-only. Guest board commands must also target a
// solo game, even if an older guest credential once held a multiplayer seat.
const guestOperations = new Set<Operation>([
  'playSpeed', 'matchHistory', 'chapterAttempt', 'solo', 'abandonHeist', 'watch', 'log', 'history', 'replay', 'move', 'rewind', 'rematch',
  'replayLink', 'setReplayLink', 'linkedReplay', 'puzzleSolution',
])

export function commandPolicy(value: unknown, guest: boolean) {
  check(typeof value === 'string' && Object.hasOwn(operations, value), 'Unknown request')
  const op = value as Operation
  check(!guest || guestOperations.has(op), 'Sign in to use this feature.')
  return { op, ...operations[op], admin: Object.hasOwn(adminOperations, op) }
}

// Prefixes prevent an older peer ignoring a selection and executing an
// ordinary move. Only the engine can check the plan against the live board.
function parseMove(side: Side, p: Fields) {
  check(plain(p.key, 128))
  check(p.trashIce === undefined, 'Refresh the game to use the updated install controls.')
  const { trashInstalled, breakPlan, discards } = p
  const plan: BoardPlan = {}
  if (trashInstalled !== undefined) {
    check(
      side === 'corp' && p.key !== 'undo' && p.key !== 'free-play' &&
        Array.isArray(trashInstalled) && trashInstalled.every(uid => typeof uid === 'string'),
      'Invalid selection of installed cards',
    )
    plan.trashInstalled = trashInstalled
  }
  const wireKey = p.key
  const prefix = Object.values(movePrefix).find(token => wireKey.startsWith(token)) ?? ''
  const key = wireKey.slice(prefix.length)
  const selective = prefix === movePrefix.break
  const discard = prefix === movePrefix.discard
  const canTarget = /^\d+\.\d+$/.test(key) || /^next\/\d+\.[\w-]{43}$/.test(key)
  if (prefix === movePrefix.keepTurn || p.keepTurnPass !== undefined) {
    check(prefix === movePrefix.keepTurn && p.keepTurnPass === true && /^\d+\.\d+$/.test(key) &&
      trashInstalled === undefined, 'Invalid turn pass')
    plan.keepTurnPass = true
  }
  if (prefix === movePrefix.approach || p.passOnApproach !== undefined) {
    check(prefix === movePrefix.approach && p.passOnApproach === true && /^\d+\.\d+$/.test(key) &&
      trashInstalled === undefined, 'Invalid approach and pass')
    plan.passOnApproach = true
  }
  if (prefix === movePrefix.run || p.runServer !== undefined) {
    check(prefix === movePrefix.run && side === 'runner' && canTarget && identifier(p.runServer),
      'Invalid run target')
    plan.runServer = p.runServer
  }
  if (prefix === movePrefix.host || p.iceHost !== undefined || p.rigHost !== undefined) {
    const field = p.iceHost !== undefined ? 'iceHost' : 'rigHost'
    const host = p[field]
    check(prefix === movePrefix.host && side === 'runner' && canTarget && identifier(host) &&
      (p.iceHost === undefined || p.rigHost === undefined), 'Invalid install host')
    plan[field] = host
  }
  for (const [field, token] of [['pickKeys', movePrefix.pick], ['orderKeys', movePrefix.order]] as const) {
    const keys = p[field]
    if (prefix !== token && keys === undefined) continue
    check(prefix === token && trashInstalled === undefined && Array.isArray(keys) &&
      keys.length && key === keys[0] && keys.every(k => typeof k === 'string' && /^\d+\.\d+$/.test(k)),
      'Invalid card selection')
    plan[field] = keys
  }
  if (discard || discards !== undefined) {
    check(
      discard && canTarget && trashInstalled === undefined &&
        Array.isArray(discards) && discards.every(identifier),
      'Invalid discard selection',
    )
    plan.discards = discards
  }
  if (selective || breakPlan !== undefined) {
    check(
      selective && side === 'runner' && key !== 'undo' && key !== 'free-play' &&
        isRecord(breakPlan) && identifier(breakPlan.ice) &&
        Array.isArray(breakPlan.subs) && breakPlan.subs.every(Number.isSafeInteger),
      'Invalid selection of subroutines',
    )
    plan.breakPlan = { ice: breakPlan.ice, subs: breakPlan.subs }
  }
  return { key, plan }
}

function checkBoard(m: Match, p: Fields) {
  check(
    p.revision === m.revision && p.branch === m.branch,
    'The board changed. Select the action again.',
  )
}

// A vote to publish hidden cards or leave the room applies to this result
// only. An older tab may still show the end of a different branch.
function checkResult(m: Match, p: Fields) {
  check(m.winner, 'Complete the match first')
  if (m.room) checkBoard(m, p)
  check(!m.rewind, 'Resolve the pending rewind first')
}

// Withdrawing an offer races with acceptance. Never turn an attempted
// acceptance into a new offer, or revoke consent once both agreed.
function vote(votes: Side[], side: Side, accept: unknown) {
  if (accept !== undefined) {
    check(accept === votes.includes(rival(side)), 'The offer changed. Check the result again.')
  }
  check(!votes.includes(side), 'You already agreed.')
  votes.push(side)
}

async function decide(
  { store, quota }: CommandContext, m: Match, side: Side, op: 'move' | 'rewind' | 'answer', p: Fields,
) {
  checkBoard(m, p)
  const finished = !!m.winner
  if (m.winner) {
    check(op !== 'move' || (m.puzzle && p.key === 'undo'), 'The match is over')
    if (op !== 'answer' || p.agree === true) {
      const block = rewindRestriction(m)
      check(!block, block)
      if (m.room) check((await store.get('rooms', m.room)).match === m.id, 'This room has moved on')
      // Leave space for a playable move after the proposal and acceptance.
      // The result stands until acceptance, when both players need an open slot.
      const proposing = op === 'rewind' && !!m.room
      quota.revision(m.revision + (proposing ? 2 : 1))
      if (!proposing) await quota.reopen(...Object.values(m.seats).map(s => s.owner).filter(o => o !== 'AI'))
    }
  } else if (op === 'rewind' || (op === 'move' && p.key !== 'concede')) quota.revision(m.revision)
  switch (op) {
    case 'move': {
      const { key, plan } = parseMove(side, p)
      if (plan.passOnApproach || plan.keepTurnPass) check(!guidedLesson(m), 'Follow the lesson one step at a time.')
      if (key === 'free-play' && m.lesson && !m.room) {
        check(!m.unguided, 'This lesson is already in free play.')
        m.unguided = true
        await store.save(m)
      } else await store.move(m, side, key, plan)
      break
    }
    case 'rewind':
      check(typeof p.to === 'number')
      await store.requestRewind(m, side, p.to)
      break
    case 'answer':
      check(typeof p.proposal === 'string', 'That request is no longer pending')
      check(typeof p.agree === 'boolean')
      await store.answerRewind(m, side, p.proposal, p.agree)
  }
  if (op === 'move' && m.revision === p.revision && p.key !== 'free-play')
    return { match: m, value: m.revision, privateTo: m.seats[side].owner }
  const listingChanged = !!m.room && finished !== !!m.winner
  return { match: m, value: m.revision, rooms: listingChanged, reopened: finished && !m.winner }
}

type Reply = RoomUpdates & {
  privateTo?: string; value?: unknown; reopened?: boolean; match?: Match; gzipReplay?: Tape | CompactTape | PlaybackTape
  lobbyChat?: boolean; bookmark?: number
}

function legacyBookmark(p: Fields): LegacyBookmark | undefined {
  if (p.formatVersion !== playbackVersion || p.legacyMove === undefined) return
  check(typeof p.legacyMove === 'number' && Number.isSafeInteger(p.legacyMove) && p.legacyMove >= 0)
  return { move: p.legacyMove }
}

// Negotiate after choosing the viewer's perspective. Older clients expect
// expanded captions in both plain and compressed replies.
function replayReply(tape: Tape | PlaybackTape, p: Fields, bookmark?: LegacyBookmark): Reply {
  const value = tape.formatVersion === playbackVersion ? tape :
    p.formatVersion === compactReplayVersion ? compactTape(tape) : tape
  const reply: Reply = p.compression === 'gzip' ? { gzipReplay: value } : { value }
  if (bookmark) reply.bookmark = bookmark.step
  return reply
}

export type PlayerConnection = {
  connectionId?: string
  owner: string; user: string | null; speed: PlaySpeed; speedSetAt: number
  following?: Subscription
  // Separate from ordinary spectators. Never announce, count or grant chat.
  adminWatch?: { match: string; revision: number }
  spectatorRoom?: { id: string; room: string }
  inLobby?: boolean
}
type CommandContext = {
  db: Client
  store: MatchStore
  quota: Limits
  reportBug: (owner: string, fields: Fields) => Promise<string>
  postLobbyChat: (owner: string, value: unknown) => Promise<number>
  schedule: (m: Match, head: Head) => void
  present: (owners: string[]) => Promise<Set<string>>
  spectatorNames: (id: string) => string[] | undefined
}

async function logReply(store: MatchStore, m: Match, side: Side | 'spectator' | 'omni', p: Fields) {
  check(p.branch === m.branch, 'The match was rewound. Reopen the log.')
  const { revision } = p
  check(typeof revision === 'number' && Number.isSafeInteger(revision) && revision >= 0 && revision <= m.revision)
  if (p.details === true) {
    const { after } = p
    check(after === undefined || (typeof after === 'number' && Number.isSafeInteger(after) && after >= -1 && after < revision))
    return { value: await store.logPage(m, side, revision, after) }
  }
  return { value: await store.matchLog(m, side, revision, p.structured === true) }
}

// A subscription belongs to one socket. It never grants seat permissions.
export async function handleCommand(
  context: CommandContext, op: Operation, p: Fields, connection: PlayerConnection,
): Promise<Reply> {
  // Like watch, this affects only the connected client. No match revision,
  // database receipt or notification is needed.
  if (op === 'playSpeed') {
    connection.speed = playSpeed(p.playSpeed)
    connection.speedSetAt = performance.now()
    return {}
  }
  const { owner, user } = connection
  const { store, quota } = context
  check(p.name === undefined || plain(p.name, 24))
  const player: Seat = { owner, account: !!user, name: user || p.name?.trim() || 'Guest', ready: false }

  switch (op) {
    case 'adminDirectory':
      return { value: await adminDirectory(context.db, p) }
    case 'adminCloseReport':
      return { value: await closeReport(context.db, p) }
    case 'adminReplay': {
      const bookmark = legacyBookmark(p)
      const tape = p.formatVersion === playbackVersion ? await adminReplay(context.db, p, true, bookmark) : await adminReplay(context.db, p)
      return replayReply(tape, p, bookmark)
    }
    case 'reportBug':
      return { value: await context.reportBug(owner, p) }
    case 'matchHistory': {
      const { query, page, status, asOf } = p
      check(plain(query, matchQueryLimit) && (status === 0 || status === 1 || status === 2))
      check(typeof page === 'number' && Number.isSafeInteger(page) && page >= 0)
      check(asOf === undefined || (typeof asOf === 'number' && Number.isSafeInteger(asOf) && asOf >= 0))
      return { value: await store.archive.page(owner, query, status, page, !user, asOf) }
    }
    case 'chapterAttempt': {
      const { runId, chapter } = p
      check(identifier(runId) && typeof chapter === 'number' && Number.isInteger(chapter) && chapter > 0 && chapter <= chapterCount)
      return { value: await store.archive.chapterAttempt(owner, runId, chapter) }
    }
    case 'unfollow':
      if (connection.following?.match === p.match) delete connection.following
      if (connection.adminWatch?.match === p.match) delete connection.adminWatch
      return {}
    case 'solo':
      return startSolo(store, quota, player, p)
    case 'abandonHeist': {
      check(identifier(p.match))
      // Use the same owner lock as advancing a job. An old tab must
      // never abandon the next stage or a replacement attempt.
      const latest = await store.latestHeist(owner)
      check(latest && latest.id === p.match, 'This is no longer your current heist.')
      const m = await store.get('matches', latest.id)
      check(m.heist && !m.room && m.seats.runner.owner === owner && m.seats.corp.owner === 'AI',
        'This is not your solo heist.')
      checkBoard(m, p)
      check(!m.heistAbandoned && !ended(m), 'This heist has already ended.')
      // The last raid may already be complete. Its recorded outcome
      // stays intact. Only a live board needs a terminal move.
      if (!m.winner) await store.move(m, 'runner', 'concede')
      m.heistAbandoned = true
      await store.save(m)
      return { match: m }
    }
    case 'room':
      return openRoom(store, quota, player, p)
    case 'followLobby':
      check(typeof p.watch === 'boolean')
      connection.inLobby = p.watch
      return { lobbyChat: p.watch }
    case 'lobbyChat':
      check(connection.inLobby, 'Open Multiplayer to chat in the lobby.')
      return { value: await context.postLobbyChat(owner, p.text), lobbyChat: true }
    case 'followSpectators': {
      check(typeof p.watch === 'boolean' && typeof p.room === 'string' && p.room.length <= 80)
      if (!p.watch) {
        if (connection.spectatorRoom?.id === p.room) delete connection.spectatorRoom
        return {}
      }
      // The first delivery resolves an opaque directory entry to the room
      // ID used by notifications. Echo only the client's original address.
      connection.spectatorRoom = { id: p.room, room: p.room }
      return { spectatorRoom: p.room }
    }
    case 'spectatorChat': {
      if (p.room === undefined) break
      const sub = connection.spectatorRoom
      check(p.match === undefined && sub && sub.id === p.room, 'Open spectator chat first.')
      const room = await store.get('rooms', sub.room)
      check(!room.match && !seat(room, owner) && allowsSpectatorChat(room, sub.id), roomUnavailable)
      return postRoomChat(store, room, player, undefined, p.text)
    }
    case 'inspect':
    case 'roomChat':
    case 'join':
    case 'leave':
    case 'deck':
    case 'ready':
    case 'switch': {
      check(identifier(p.room))
      const room = await store.get('rooms', p.room)
      check(!room.match || seat(room, owner) || (op === 'inspect' && room.spectators), roomUnavailable)
      if (op === 'inspect') {
        const online = await context.present(seatOwners([room]))
        const value = roomInfo(room, who => online.has(who), owner, context.spectatorNames(room.match ?? room.id))
        // A room invitation also permits public-card viewing. Never put a
        // private viewing key in the directory or disclose the full key.
        if (room.private && room.spectators && room.match && !value.side) {
          const match = await store.get('matches', room.match)
          check(match.room === room.id && match.spectators && !replayExpired(match), roomUnavailable)
          value.watchKey = match.watchKey
        }
        return { value }
      }
      return changeRoom(store, quota, room, player, op, p)
    }
  }

  check(identifier(p.match))
  const m = await store.get('matches', p.match)
  const side = seat(m, owner)
  check(user || op === 'linkedReplay' || (side && isSolo(m)), 'Table unavailable')
  // Deny all board, log, sharing and recovery paths at the deadline,
  // independently of the background purge or any cached frames.
  check(!replayExpired(m), side ? 'The recording expired. The result is still in Match history.' : 'Table unavailable')
  if (op === 'adminSpectate') {
    check(!m.winner, 'This game has ended. Open its replay instead.')
    const value = adminSnapshot(m, await store.head(m))
    connection.adminWatch = { match: m.id, revision: m.revision }
    return { value }
  }
  if (op === 'adminLog') {
    check(connection.adminWatch?.match === m.id, 'Open the live board first')
    return logReply(store, m, 'omni', p)
  }
  if (op === 'linkedReplay') {
    const grant = linkedPerspective(m, p.key, user)
    const bookmark = legacyBookmark(p)
    const tape = await (p.formatVersion === playbackVersion ? store.playback : store.replay)(m, grant.side, grant.perspective, bookmark)
    return replayReply(tape, p, bookmark)
  }
  if (op === 'chat' || op === 'spectatorChat') {
    if (op === 'chat') check(side, 'Table unavailable')
    else check(!side && connection.following && permitsViewing(m, connection.following) && spectatorChatEnabled(m),
      'Spectator chat is unavailable.')
    check(m.room && m.votes.length < 2, 'Table chat closes when you both agree to a rematch.')
    const value = appendChat(m, player, side, p.text)
    await store.save(m)
    return { match: m, value }
  }
  if (op === 'spectate' || op === 'spectatorLog') {
    check(m.room && m.spectators === true, 'Table unavailable')
    check(!side, 'You have a seat at this table. Select Resume to play.')
    if (op === 'spectatorLog') {
      const s = connection.following
      check(s && permitsViewing(m, s) && s.perspective === p.perspective, 'Open the live board first')
      return logReply(store, m, s.perspective === 'public' ? 'spectator' : s.perspective, p)
    }
    const sub = subscribe(m, p)
    const value = viewingSnapshot(m, await store.head(m), sub)
    if (value.allowSpectatorChat) value.chat = chatLines(m, owner)
    connection.following = sub
    return { value }
  }
  check(side, 'Table unavailable')
  switch (op) {
    case 'closeViewing': {
      check(m.room && m.spectators, 'Spectating is already closed')
      const room = await store.get('rooms', m.room)
      check(room.match === m.id, 'This room has moved on')
      check(p.scope === 'all' || (p.scope === 'full' && m.fullKey))
      if (p.scope === 'all') {
        check(room.private, 'Public games always allow public-card viewing.')
        room.spectators = m.spectators = false
        delete room.publicSpectators
        delete m.publicSpectators
        delete m.watchKey
      }
      room.fullInfo = false
      room.publicFullInfo = false
      delete m.publicFullInfo
      delete m.fullKey
      await store.saveRoom(room)
      await store.save(m)
      return { match: m, rooms: true }
    }
    case 'watch': {
      store.botErrors.delete(m.id)
      const head = await store.head(m)
      context.schedule(m, head)
      return { value: snapshot(m, side, head, store.botErrors.get(m.id), context.spectatorNames(m.id)) }
    }
    case 'log':
      return logReply(store, m, side, p)
    case 'history':
      return { value: await store.history(m, side) }
    case 'replayLink':
      return { value: replayLink(m, side, p.branch) }
    case 'setReplayLink': {
      const before = m.replayRevealed
      const value = setReplayLink(m, side, p)
      await store.save(m)
      // Both seats need the new rewind policy. Only the creator receives
      // the link itself, as the private command response.
      return { match: m, privateTo: before === m.replayRevealed ? owner : undefined, value }
    }
    case 'move':
    case 'rewind':
    case 'answer':
      return decide(context, m, side, op, p)
    case 'puzzleSolution': {
      check(m.puzzle, 'This table isn’t a puzzle.')
      const { moves, ...tape } = puzzleSolution(m.puzzle)
      return replayReply(p.formatVersion === playbackVersion ? playbackTape({ ...tape, moves }) : tape, p)
    }
    case 'replay': {
      check(p.perspective === 'omni' || p.perspective === 'corp' || p.perspective === 'runner')
      const bookmark = legacyBookmark(p)
      const tape = await (p.formatVersion === playbackVersion ? store.playback : store.replay)(m, side, p.perspective, bookmark)
      return replayReply(tape, p, bookmark)
    }
    case 'share':
      checkResult(m, p)
      check(m.room)
      vote(m.shares, side, p.accept)
      // Old clients may still send a conditional request. Never interpret
      // that request as permission to disclose a single player's view.
      if (m.shares.length === 2) delete m.grantedView
      else if (p.grant === true) m.grantedView = side
      await store.save(m)
      return { match: m }
    case 'rematch':
    case 'swapRematch': {
      checkResult(m, p)
      check(!m.puzzle, 'Restart this puzzle on its current board.')
      const swap = op === 'swapRematch'
      if (!m.room) {
        check(!swap)
        return soloRematch(store, quota, m, side, player, p.cardBack)
      }
      check(!m.votes.length || swap === !!m.swapSides, 'Both players must agree on sides for the rematch.')
      vote(m.votes, side, p.accept)
      m.swapSides = swap
      return voteRematch(store, quota, m)
    }
    case 'dismissOffer': {
      checkResult(m, p)
      check(m.room && (p.offer === 'share' || p.offer === (m.swapSides ? 'swapRematch' : 'rematch')))
      const votes = p.offer === 'share' ? m.shares : m.votes
      check(p.offer !== 'share' || !m.grantedView, 'This replay view was already shared.')
      check(votes.length === 1 && votes[0] === p.by, 'That offer is no longer pending.')
      votes.pop()
      if (p.offer !== 'share') delete m.swapSides
      await store.save(m)
      return { match: m }
    }
  }
}
