import { grantPointers, pointerBoard } from './livePointers.ts'
import type { Client } from 'pg'
import { ended } from '../heist/model.ts'
import { playbackTape } from '../engine/playback.ts'
import { playbackVersion, matchQueryLimit, replayExpired, rival } from '../protocol.ts'
import { parseMove } from './boardMove.ts'
import { chapterCount } from '../story/index.ts'
import { playSpeed, type PlaySpeed } from '../playSpeed.ts'
import type { Side } from '../types.ts'
import type { Limits } from './limits.ts'
import {
  archiveOperations, archivePolicy, checkSpectator, commandMatch, isArchiveOperation, replayReply,
  type ArchiveOperation, type ArchiveReply,
} from './archiveCommands.ts'
import type { MatchStore } from './matchStore.ts'
import { allowsRoomViewing, isWatchInvite, rewindRestriction, guidedLesson, roomActivityMinute, roomInfo, seat, seatOwners, snapshot, type Head, type Match, type RoomPresence, type RoomProfile, type Seat } from './model.ts'
import { joinPushSettings, queueJoinPush } from './joinPush.ts'
import { changeRoom, openRoom, postRoomChat, readRoomDefaults, voteRematch } from './rooms.ts'
import type { GameUpdates } from './clusterEvents.ts'
import { appendChat, chatLines, spectatorChatEnabled } from './chat.ts'
import { replayLink, setReplayLink } from './replayLinks.ts'
import { permitsViewing, subscribe, viewingSnapshot, type Subscription } from './spectator.ts'
import { stepBotTurn, type OpponentStep } from './botTurn.ts'
import { canStepOpponent } from './opponentSteps.ts'
import { soloRematch, startSolo } from './solo.ts'
import { setPlayerPrivacy } from './playerPrivacy.ts'
import { deletePuzzleComment, isPublicPuzzle, postPuzzleComment, puzzleComments, puzzleStats } from './puzzleSocial.ts'
import { listPuzzles } from './puzzleCatalog.ts'
import { isCommunityPuzzle } from '../puzzles/author.ts'
import { puzzleAuthorPlay } from './puzzleAuthorPlay.ts'
import { communityListing, deleteDraft, getDraft, listCommunity, listDrafts, matchEdition, publishDraft, readEdition, saveDraft } from './puzzleDrafts.ts'
import { migrateSolution, puzzleSolution } from './puzzleSolution.ts'
import { closeReport } from './adminDirectory.ts'
import { adminSnapshot } from './adminPlayback.ts'
import { check, missingReceipt, roomUnavailable, identifier, isRecord, plain, type Fields } from './validation.ts'

// Resolve the transaction type and per-owner budgets before touching storage.
// The dispatch below must handle every operation in this allowlist.
const read = { access: 'read', cost: 1, lobby: false } as const
const write = { access: 'write', cost: 1, lobby: false } as const
const lobby = { ...write, lobby: true }
const adminOperations = {
  adminCloseReport: write,
  adminSpectate: { ...read, cost: 5 },
}
const operations = {
  ...adminOperations, ...archiveOperations,
  setPlayerPrivacy: { ...lobby, cost: 5 },
  playSpeed: read, puzzles: { ...read, cost: 5 },
  puzzleAuthorPlay: read, puzzleDrafts: { ...read, cost: 5 }, puzzleDraft: read,
  savePuzzleDraft: { ...write, cost: 3 }, publishPuzzle: { ...write, cost: 20 }, deletePuzzleDraft: write,
  puzzleStats: { ...read, cost: 3 }, puzzleComments: read, postPuzzleComment: { ...write, cost: 5 }, deletePuzzleComment: write,
  communityPuzzles: { ...read, cost: 5 }, communityPuzzle: { ...read, cost: 3 },
  reportBug: { ...write, cost: 10 },
  matchHistory: { ...read, cost: 3 }, openMatches: { ...read, cost: 3 }, chapterAttempt: { ...read, cost: 3 },
  solo: { ...write, cost: 20 }, abandonHeist: write, opponentSteps: write, opponentNext: write,
  room: lobby, inspect: read, join: lobby, leave: lobby, deck: lobby, ready: lobby, switch: lobby,
  roomActive: lobby, roomDefaults: read,
  joinPushStatus: read, setJoinPush: { ...write, cost: 20 },
  followLobby: { ...read, cost: 5 }, lobbyChat: { ...write, cost: 5 }, roomChat: lobby,
  followSpectators: { ...read, cost: 5 }, spectatorChat: { ...write, cost: 5 },
  watch: read, replayLink: read, setReplayLink: write, puzzleSolution: { ...read, cost: 20 },
  spectate: { ...read, cost: 5 }, unfollow: read, closeViewing: write,
  chat: write, move: write, rewind: { ...write, cost: 20 }, answer: write, share: write,
  rematch: { ...lobby, cost: 20 }, swapRematch: { ...lobby, cost: 20 }, dismissOffer: write,
}
export type Operation = keyof typeof operations
type LiveOperation = Exclude<Operation, ArchiveOperation>
export const commandNames = Object.keys(operations)

// Routing is only a hint. Dispatch checks the session and policy after dequeue.
export function routeFrame(frame: unknown) {
  const name = isRecord(frame) ? frame.op : undefined
  const op = typeof name === 'string' && Object.hasOwn(operations, name) ? name as Operation :
    name === 'hello' ? 'hello' : 'invalid'
  const work = isArchiveOperation(op) ? 'archive' : 'command'
  return { op, work } as const
}
export type FrameRoute = ReturnType<typeof routeFrame>

// New commands are account-only. Guest board commands must also target a
// solo game, even if an older guest credential once held a multiplayer seat.
const guestOperations = new Set<LiveOperation>([
  'opponentSteps', 'opponentNext', 'playSpeed', 'matchHistory', 'openMatches', 'chapterAttempt', 'solo', 'abandonHeist', 'watch', 'move', 'rewind', 'rematch',
  'replayLink', 'setReplayLink', 'puzzles', 'puzzleSolution', 'communityPuzzles', 'communityPuzzle', 'puzzleStats', 'puzzleComments',
])

export function commandPolicy(value: unknown, guest: boolean, frame?: Fields) {
  check(typeof value === 'string' && Object.hasOwn(operations, value), 'Unknown request')
  const op = value as Operation
  if (isArchiveOperation(op)) return archivePolicy(op, guest)
  check(!guest || guestOperations.has(op), 'Sign in to use this feature.')
  // Recording replays the submitted prefix from the opening each time.
  // Keep fast edits cheap while charging longer lines for that extra work.
  let cost = operations[op].cost
  if (op === 'puzzleAuthorPlay' && frame?.mode === 'record') {
    const puzzle = isRecord(frame.puzzle) ? frame.puzzle : undefined
    const line = Array.isArray(puzzle?.alternatives) && typeof frame.line === 'number' && frame.line > 0
      ? puzzle.alternatives[frame.line - 1] : puzzle
    const moves = frame.moves ?? line?.moves
    cost += 1 + (Array.isArray(moves) ? Math.min(20, Math.floor(moves.length / 20)) : 0)
  }
  return { op, ...operations[op], cost, admin: Object.hasOwn(adminOperations, op) }
}

// Concede and Abandon remain valid as play advances on the same branch.
// A rewind or reopening creates a different branch and invalidates both.
function checkBoard(m: Match, p: Fields, allowAdvance = false) {
  const { revision } = p
  check(
    p.branch === m.branch && (revision === m.revision || (allowAdvance && typeof revision === 'number' &&
      Number.isSafeInteger(revision) && revision >= 0 && revision < m.revision)),
    'The board changed. Select the action again.',
    'stale_board',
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
  checkBoard(m, p, op === 'move' && p.key === 'concede')
  const finished = !!m.winner
  const previousActivity = roomActivityMinute(m)
  if (m.winner) {
    check(op !== 'move' || (m.puzzle && p.key === 'undo'), 'The match is over', 'match_over')
    if (op !== 'answer' || p.agree === true) {
      const block = rewindRestriction(m)
      check(!block, block)
      if (m.room) check((await store.get('rooms', m.room)).match === m.id, 'This room has moved on')
      // Leave space for a playable move after the proposal and acceptance.
      // The result stands until acceptance, when both players need an open slot.
      const proposing = op === 'rewind' && !!m.room
      quota.revision(m.revision + (proposing ? 2 : 1))
      if (!proposing) await quota.reopen(...[side, rival(side)].map(s => m.seats[s].owner).filter(o => o !== 'AI'))
    }
  } else if (op === 'rewind' || (op === 'move' && p.key !== 'concede')) quota.revision(m.revision)
  switch (op) {
    case 'move': {
      const { key, plan } = parseMove(side, p)
      if (plan.reverseGroups) check(!guidedLesson(m) && !m.puzzle, 'That action is unavailable')
      if (plan.passOnApproach || plan.keepTurnPass || plan.gripBreak || plan.archives) check(!guidedLesson(m), 'Follow the lesson one step at a time.')
      if (key === 'free-play' && m.lesson && !m.room) {
        check(!m.unguided, 'This lesson is already in free play.')
        m.unguided = true
        await store.save(m)
      } else await store.move(m, side, key, plan)
      break
    }
    case 'rewind':
      check(typeof p.to === 'number')
      await store.requestRewind(m, side, p.to, p.restart === true)
      break
    case 'answer':
      check(typeof p.proposal === 'string', 'That request is no longer pending')
      check(typeof p.agree === 'boolean')
      await store.answerRewind(m, side, p.proposal, p.agree)
  }
  if (op === 'move' && m.revision === p.revision && p.key !== 'free-play')
    return { match: m, value: m.revision, privateTo: m.seats[side].owner }
  const statusChanged = !!m.room && finished !== !!m.winner
  const rooms = statusChanged || (!!m.room && previousActivity !== roomActivityMinute(m))
  return { match: m, value: m.revision, rooms, activityOnly: rooms && !statusChanged, reopened: finished && !m.winner }
}

type Reply = GameUpdates & ArchiveReply & { pushQueued?: boolean }

export type PlayerConnection = {
  connectionId?: string
  owner: string; user: string | null; speed: PlaySpeed; speedSetAt: number
  following?: Subscription
  // Separate from ordinary spectators. Never announce, count or grant chat.
  adminWatch?: { match: string; revision: number }
  spectatorRoom?: { id: string; room: string }
  inspectedRoom?: string
  inLobby?: boolean
}
type CommandContext = {
  db: Client
  store: MatchStore
  quota: Limits
  reportBug: (owner: string, fields: Fields) => Promise<string>
  postLobbyChat: (owner: string, value: unknown) => Promise<number>
  schedule: (m: Match, head: Head) => void
  opponentStep?: OpponentStep
  pushPublicKey: string
  roomPresence: (owners: string[]) => Promise<RoomPresence>
  spectatorNames: (id: string) => string[] | undefined
}

// A subscription belongs to one socket. It never grants seat permissions.
export async function handleCommand(
  context: CommandContext, op: LiveOperation, p: Fields, connection: PlayerConnection, session?: string,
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
    case 'setPlayerPrivacy':
      check(user, 'Sign in to use this feature.')
      return { value: await setPlayerPrivacy(context.db, owner, p), rooms: true }
    case 'puzzles':
      return { value: await listPuzzles(context.db) }
    case 'puzzleAuthorPlay':
      return { value: puzzleAuthorPlay(p) }
    case 'puzzleDrafts':
      return { value: await listDrafts(context.db, owner) }
    case 'puzzleDraft':
      return { value: await getDraft(context.db, owner, p.draft) }
    case 'savePuzzleDraft':
      return { value: await saveDraft(context.db, owner, p) }
    case 'deletePuzzleDraft':
      await deleteDraft(context.db, owner, p)
      return {}
    case 'publishPuzzle':
      return { value: await publishDraft(context.db, owner, p) }
    case 'puzzleStats':
      return { value: await puzzleStats(context.db, p.puzzles) }
    case 'puzzleComments':
      return { value: await puzzleComments(context.db, user ? owner : null, p) }
    case 'postPuzzleComment':
      await postPuzzleComment(context.db, owner, p)
      return {}
    case 'deletePuzzleComment':
      await deletePuzzleComment(context.db, owner, p)
      return {}
    case 'communityPuzzles':
      return { value: await listCommunity(context.db, p.before) }
    case 'communityPuzzle': {
      check(identifier(p.puzzle) && isCommunityPuzzle(p.puzzle))
      const match = await store.puzzleAttempt(owner, p.puzzle)
      const edition = match
        ? await matchEdition(context.db, match)
        : await readEdition(context.db, owner, p.puzzle, p.puzzleKey, false)
      return { value: communityListing(p.puzzle, edition, await isPublicPuzzle(context.db, p.puzzle)) }
    }
    case 'adminCloseReport':
      return { value: await closeReport(context.db, p) }
    case 'reportBug':
      return { value: await context.reportBug(owner, p) }
    case 'openMatches':
      // Refresh across tabs, including active puzzle attempts in the library.
      return { value: await store.archive.openGames(owner, !user) }
    case 'matchHistory': {
      const { query, page, status, asOf } = p
      check(plain(query, matchQueryLimit) && (status === 0 || status === 1 || status === 2 || status === 3))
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
      check(latest && latest.id === p.match, 'This is no longer your current heist.', 'heist_changed')
      const m = await store.get('matches', latest.id)
      check(m.heist && !m.room && m.seats.runner.owner === owner && m.seats.corp.owner === 'AI',
        'This is not your solo heist.')
      checkBoard(m, p, true)
      check(!m.heistAbandoned && !ended(m), 'This heist has already ended.', 'heist_ended')
      // The last raid may already be complete. Its recorded outcome
      // stays intact. Only a live board needs a terminal move.
      if (!m.winner) await store.move(m, 'runner', 'concede')
      m.heistAbandoned = true
      await store.save(m)
      return { match: m }
    }
    case 'joinPushStatus':
    case 'setJoinPush': {
      const status = await joinPushSettings(context.db, op, owner, session, p)
      // No lobby broadcast for a private settings change. Presence checks
      // also cover devices lost to expiry, logout or a shared-device transfer.
      return { value: { publicKey: context.pushPublicKey, ...status } }
    }
    case 'roomDefaults':
      return { value: await readRoomDefaults(context.db, owner) }
    case 'room':
      return openRoom(context.db, store, quota, player, p)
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
      check(!room.match && !seat(room, owner) && allowsRoomViewing(room, sub.id), roomUnavailable)
      return postRoomChat(store, room, player, undefined, p.text)
    }
    case 'inspect':
    case 'roomActive':
    case 'roomChat':
    case 'join':
    case 'leave':
    case 'deck':
    case 'ready':
    case 'switch': {
      check(identifier(p.room))
      if (op === 'inspect' && p.watch === false) {
        if (connection.inspectedRoom === p.room) delete connection.inspectedRoom
        return {}
      }
      const profiles = op === 'inspect' ? new Map<string, RoomProfile>() : undefined
      const watchOnly = op === 'inspect' && isWatchInvite(p.room)
      const room = watchOnly ? await store.spectatorRoom(p.room, profiles) : await store.get('rooms', p.room, profiles)
      check(room, roomUnavailable)
      const side = seat(room, owner)
      if (watchOnly) check(!side && allowsRoomViewing(room, p.room), roomUnavailable)
      check(!room.match || side || (op === 'inspect' && allowsRoomViewing(room, p.room)), roomUnavailable)
      if (op === 'inspect') {
        const presence = await context.roomPresence(seatOwners([room]))
        const value = roomInfo(room, presence, owner, context.spectatorNames(room.match ?? room.id), profiles, p.room)
        // Exchange only an authorized viewer's address for a deal-specific
        // public-card key. The full-information key stays with the seats.
        if (room.match) {
          const match = await store.get('matches', room.match)
          check(match.room === room.id, roomUnavailable)
          value.lastActiveAt = roomActivityMinute(match)
          if (!side) {
            check(match.spectators && !replayExpired(match), roomUnavailable)
            if (value.viewing === 'invite') value.watchKey = match.watchKey
          }
        }
        if (p.watch === true) connection.inspectedRoom = !room.match && !side ? p.room : undefined
        return { value }
      }
      const waiting = op === 'join' && (room.seats.corp ?? room.seats.runner)
      const result = await changeRoom(store, quota, room, player, op, p)
      if (waiting) return { ...result, pushQueued: await queueJoinPush(context.db, room.id, waiting.owner, owner) }
      return result
    }
  }

  const { m, side } = await commandMatch(store, op, p, connection)
  if (op === 'adminSpectate') {
    check(!m.winner, 'This game has ended. Open its replay instead.')
    const value = adminSnapshot(m, await store.head(m))
    connection.adminWatch = { match: m.id, revision: m.revision }
    return { value }
  }
  if (op === 'chat' || op === 'spectatorChat') {
    if (op === 'chat') check(side, 'Table unavailable')
    else check(!side && connection.following && permitsViewing(m, connection.following) && spectatorChatEnabled(m),
      'Spectator chat is unavailable.')
    check(m.room && m.votes.length < 2, 'Table chat closes when you both agree to a rematch.')
    const value = appendChat(m, player, side, p.text)
    const previousActivity = roomActivityMinute(m)
    if (side && !m.winner) m.lastActiveAt = Date.now()
    await store.save(m)
    const rooms = previousActivity !== roomActivityMinute(m)
    return { match: m, value, rooms, activityOnly: rooms }
  }
  if (op === 'spectate') {
    checkSpectator(m, side)
    const sub = subscribe(m, p)
    const head = await store.head(m)
    const value = viewingSnapshot(m, head, sub)
    value.portraits = await store.portraits.get(m)
    if (value.allowSpectatorChat) value.chat = chatLines(m, owner)
    connection.following = sub
    grantPointers(connection, pointerBoard(m, head))
    return { value }
  }
  check(side, 'Table unavailable', 'table_unavailable')
  switch (op) {
    case 'closeViewing': {
      check(m.room && m.spectators, 'Spectating is already closed')
      const room = await store.get('rooms', m.room)
      check(room.match === m.id, 'This room has moved on')
      check(p.scope === 'all' || (p.scope === 'full' && m.fullKey))
      if (p.scope === 'all') {
        check(room.private || room.publicSeats, 'Public games always allow public-card viewing.')
        // Older replicas reopen public rooms on rematch. Preserve seat
        // access separately and keep the legacy viewing grant closed.
        room.private = true
        room.spectators = m.spectators = false
        delete room.watchInvite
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
    case 'opponentSteps':
      check(!m.winner && canStepOpponent(m, side) && typeof p.enabled === 'boolean')
      if (p.enabled) m.opponentSteps = true
      else delete m.opponentSteps
      await store.save(m)
      return { match: m }
    case 'opponentNext':
      await stepBotTurn(store, m, side, p.revision, context.opponentStep)
      return { match: m }
    case 'watch': {
      store.botErrors.delete(m.id)
      const head = await store.head(m)
      context.schedule(m, head)
      const value = snapshot(m, side, head, store.botErrors.get(m.id), context.spectatorNames(m.id))
      value.portraits = await store.portraits.get(m)
      grantPointers(connection, pointerBoard(m, head), side)
      return { value }
    }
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
      const community = isCommunityPuzzle(m.puzzle)
      const puzzle = community ? (await matchEdition(context.db, m.id)).definition : await store.getPuzzle(m.puzzle)
      check(puzzle, 'This puzzle has no demonstration.')
      const line = m.memory.puzzle?.line ?? m.puzzlePlan?.tieBreak
      const { moves, ...tape } = community ? puzzleSolution(migrateSolution(puzzle), line, m.puzzle)
        : puzzleSolution(puzzle, line)
      return replayReply(p.formatVersion === playbackVersion ? playbackTape({ ...tape, moves }) : tape, p)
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
      if (p.connectionId !== undefined && p.connectionId !== connection.connectionId) {
        // Recover a solo deal only from the exact result. Never submit a
        // multiplayer vote once the other seat could have changed its mind.
        check(!m.room, missingReceipt, 'missing_receipt')
        checkBoard(m, p)
      }
      checkResult(m, p)
      check(!m.puzzle, 'Restart this puzzle on its current board.')
      const swap = op === 'swapRematch'
      if (!m.room) {
        check(!swap)
        return soloRematch(store, quota, m, side, player, p)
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
