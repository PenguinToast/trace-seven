import { opponentPaceOpening, opponentSteps } from './opponentSteps.ts'
import { english, joinMessages, msg, recordedMessage, serverName } from '../engine/messages.ts'
import type { MatchTotals } from '../engine/matchStats.ts'
import { compactAction, restoreAction } from '../engine/recordedMessages.ts'
import { createHash, randomBytes } from 'node:crypto'
import { cards, decks, type Deck } from '../catalog.ts'
import type { Memory } from '../ai.ts'
import { skirmishTitle } from '../matchSearch.ts'
import type { Action, Side, Face, Frame, MissionSetup, View } from '../types.ts'
import { canPrepare } from '../engine/timing.ts'
import type { CardAnimations } from '../cardAnimations.ts'
import { isPrinting, type Printings } from '../poolPrintings.ts'
import { visiblePrintings } from '../matchPrintings.ts'
import { seatAnimations, tableAnimations, defaultCardBack, isCardBack, difficulty, isSkirmish, legacyAdaptiveLevel, rival, sides, retiredChapter, guestExpired, openExpired, replayExpired, reopenWindow, rewindBlock } from '../protocol.ts'
import type { BoardPlan, Brief, CardBack, RoomInfo, SeatInfo, HistoryPoint, ReplayLink, Rewind, Snapshot } from '../protocol.ts'
import { getChapter, type Flags } from '../story/index.ts'
import { lessons } from '../story/lessons.ts'
import { profile as corpProfile } from '../heist/corp.ts'
import { divisionFor } from '../heist/plans.ts'
import { check, deckPrintings } from './validation.ts'
import { chatLines, spectatorChatEnabled, type ChatMessage } from './chat.ts'

// Publish only the requesting seat's fields in lobby, history and board views.
export const id = () => randomBytes(18).toString('base64url')
type ViewingConsent = 'board' | 'full' | 'publicBoard' | 'publicFull' | 'lobbyFull' | 'inviteBoard' | 'inviteFull'
type RoomConsent = ViewingConsent | `openDecklists:${ViewingConsent | 'off'}`
export type Seat = {
  owner: string; name: string; account?: boolean; ready: boolean; deck?: Deck
  namesTable?: true
  cardBack?: CardBack
  cardAnimations?: CardAnimations
  // Private ready choices. Merged into the match when both seats are dealt.
  printings?: Printings
  viewingConsent?: RoomConsent | `livePointers:${RoomConsent | 'off'}`
}
export type Room = {
  id: string
  lastActiveAt?: number
  // Start the expiry clock for undated rooms without inventing player activity.
  graceStartedAt?: number
  title: string
  private: boolean
  // Older replicas treat private:false as permission to open viewing on
  // rematch. Keep that flag private when public seats restrict viewing.
  publicSeats?: boolean
  // Replaces spectators:true for link-only rooms. Older replicas must
  // never accept a join address as a grant to watch these rooms.
  watchInvite?: string
  openDecklists?: boolean
  livePointers?: boolean
  spectators?: boolean
  publicSpectators?: boolean
  fullInfo?: boolean
  publicFullInfo?: boolean
  format: string
  seats: Partial<Record<Side, Seat>>
  match?: string
  // Stable while the conversation continues. Rotate when a player leaves or switches.
  chatId?: string
  allowSpectatorChat?: boolean
  // Use a distinct storage field so earlier seat-only chat stays private.
  messages?: ChatMessage[]
}
export type Scorecards = { branch: number } & Record<Side, MatchTotals>
// Only the independent TypeScript reference still renders English on the server.
export type ReferencePoint = HistoryPoint & { label: string; event?: string }
type RecordedPoint = ReferencePoint
export type Match = Omit<Brief, 'side' | 'opponent' | 'rematch' | 'rematched' | 'share' | 'shared' | 'totals' | 'totalsPending' | 'reopenExpiresAt'> & {
  seats: Record<Side, Seat>
  // The original owners' choices survive transfers, reconnects and rewinds.
  printings?: Printings
  // Private award notifications survive rewinds. Ownership outlives the match.
  rewards?: Partial<Record<Side, string[]>>
  // A goal qualifies only on the same branch as the win.
  rewardCandidates?: { side: Side; id: string; rev: number }[]
  hedgeTurns?: { turn: number; rev: number }[]
  responseTurns?: { turn: number; rev: number }[]
  diveSteals?: ({ rev: number } & ({ key: string; playAt?: never } | { playAt: number; key?: never }))[]
  // Game activity is independent of the current branch and its recording.
  lastActiveAt?: number
  scorecards?: Scorecards
  head: number
  // Invalidate cached delta bases after an in-place recording migration.
  recordingEpoch?: number
  playbackOnly?: true
  openDecklists?: boolean
  livePointers?: boolean
  spectators?: boolean
  listed?: boolean
  publicSeats?: boolean
  publicSpectators?: boolean
  publicFullInfo?: boolean
  watchKey?: string
  fullKey?: string
  replayLinks?: { branch: number } & Partial<Record<Side, ReplayLink>>
  lessonPos?: number
  opponentSteps?: true
  opponentMove?: { from: number; at: number; pending?: true }
  puzzlePlan?: import('../puzzles/types.ts').PuzzlePlans
  // Last revision before the solver made a decision on this branch.
  puzzleOpeningThrough?: number
  // Kept with the result, outside the reversible game position.
  puzzleRewinds?: number
  puzzleRestarts?: number
  // Rewind skips these revisions when counting completed instructions.
  lessonRepeats?: number[]
  heistSeed?: string
  setup?: MissionSetup
  unguided?: boolean
  shares: Side[]
  votes: Side[]
  seed: string
  version: string
  cardPoolVersion?: number
  memory: Memory
  allowSpectatorChat?: boolean
  messages?: ChatMessage[]
  pendingTiming?: import('../engine/api.ts').PendingTiming
  nextAction?: { side: Side; action: Action; quote: string; plan: BoardPlan }
  rewind?: Required<Rewind> & { point: RecordedPoint }
  // Earliest eligible parent on the active branch. Never project the
  // opponent's private history or the reason their window ended.
  freeRewind?: { by: Side; to: number }
  lastRewind?: Snapshot['lastRewind']
  reopened?: true
}
export type Head = {
  rev: number; parent: number; side?: Side; recordedAt?: number; frame: Frame
  // Live offers only. Keep the engine's private decision number out of
  // seat views and playback, independent of the recording revision.
  decisionNumber?: number
}

// Pending actions and rewind votes live outside the recording. Keep only
// one representation of each caption on disk, including across reconnects.
export function storedMatch(m: Match) {
  const { nextAction, rewind } = m
  if (!nextAction && !rewind) return m
  return {
    ...m,
    nextAction: nextAction && { ...nextAction, action: compactAction(nextAction.action) },
    rewind: rewind && {
      ...rewind,
      context: undefined,
      point: { ...rewind.point, label: undefined },
    },
  }
}

// Preserve completed results. When an old game resumes, Medium keeps the
// same decklist visibility the bot had before Adaptive was retired.
export function resumeSoloDifficulty(m: Match) {
  if (m.level !== legacyAdaptiveLevel || m.winner || openExpired(m) || !isSolo(m)) return
  const side = m.seats.corp.owner === 'AI' ? 'corp' : 'runner'
  m.level = 1
  // A rematch can share seat objects with the original result.
  m.seats = { ...m.seats, [side]: { ...m.seats[side], name: difficulty[m.level] } }
  if (isSkirmish(m)) m.title = skirmishTitle(m.level)
  const legacy = m as Match & { adaptive?: unknown; initialSkill?: unknown; adaptiveFinished?: number }
  delete legacy.adaptive
  delete legacy.initialSkill
  delete legacy.adaptiveFinished
}

export function parseStoredMatch(data: string): Match {
  const match: Match = JSON.parse(data)
  resumeSoloDifficulty(match)
  // An unanswered proposal must never block sharing or a rematch while
  // the background cleanup is still waiting to run.
  if (match.rewind && match.winner && rewindRestriction(match)) delete match.rewind
  const { nextAction, rewind } = match
  if (nextAction) nextAction.action = restoreAction(nextAction.action)
  if (rewind) {
    rewind.point.labelMessage = recordedMessage(rewind.point.labelMessage)
    rewind.point.label = english(rewind.point.labelMessage)
    const distance = recordedMessage(rewind.contextMessages.distance)
    const board = recordedMessage(rewind.contextMessages.board)
    rewind.contextMessages = { distance, board }
    rewind.context = english(joinMessages([distance, board]))
  }
  return match
}

// The caller checks ancestry. Revisions along a branch increase, but
// proposals and previously abandoned moves can leave gaps between them.
export function canRewindFree(m: Match, side: Side, to: number) {
  return !m.winner && !m.heistAbandoned && m.freeRewind?.by === side && to >= m.freeRewind.to
}

// The final move freezes activity. Chat and votes on the result leave it
// alone. An undated legacy finish cannot establish a valid reopen window.
export function reopenDeadline(m: Match) {
  if (m.winner) return m.playbackOnly || m.lastActiveAt === undefined ? 0 : m.lastActiveAt + reopenWindow
}

// These restrictions survive a restart. A room's current occupants, quotas
// and consent are checked separately when an actual rewind is requested.
export function rewindRestriction(m: Match) {
  if (guestExpired(m) || openExpired(m)) return 'Table unavailable'
  if (m.replayExpired) return 'The recording expired. The result is still in Match history.'
  if (m.heistAbandoned) return 'Completed Heist raids are final.'
  if (m.winner) return rewindBlock(brief(m, 'corp'))
}

// Caller checks the match restriction and that the revision is an ancestor.
// In a Heist only the human Runner can take back a safe move.
export function canRewindTo(m: Match, rev: number, by: Side = 'runner') {
  return rev >= 0 && rev < m.head && (!m.heist || (by === 'runner' && canRewindFree(m, by, rev)))
}

// Only positions on the head's parent line can be played. A finished head
// has no decision, but the players may still be able to reopen its parents.
// A live Heist has a narrower window, ending at the last information reveal.
export function playableHistory(m: Match) {
  if (rewindRestriction(m)) return
  const live = !m.winner
  return {
    live,
    includes: (rev: number) => rev === m.head ? live : canRewindTo(m, rev),
  }
}

export function seatOwners(rooms: Room[]) {
  return rooms.flatMap(room => Object.values(room.seats).map(s => s.owner))
}
export function seat(m: Match | Room, o: string) {
  return sides.find((s) => m.seats[s]?.owner === o)
}

// Publish only a known design for each seat. Bots and older matches
// without a selection use the original back across all perspectives.
function seatBack(s: Seat) {
  return isCardBack(s.cardBack) ? s.cardBack : defaultCardBack
}
export function deckFormats(m: Match) {
  const corp = m.seats.corp.deck?.format
  const runner = m.seats.runner.deck?.format
  return corp && runner ? { corp, runner } : m.deckFormats
}
export function matchCosmetics(m: Match) {
  const { corp, runner } = m.seats
  return {
    cardBacks: { corp: seatBack(corp), runner: seatBack(runner) },
    cardAnimations: tableAnimations({ corp: corp.cardAnimations, runner: runner.cardAnimations }),
  }
}
export function scopedPoint(point: RecordedPoint, s: Side): ReferencePoint {
  const { rev, side, turn, phase } = point
  const hidden = side === 'corp' ? 'Corp decision' : 'Runner decision'
  const label = side === s ? point.label : hidden
  // Even the acting player may not see an event from the other player's log.
  return { rev, side, turn, phase, label, labelMessage: side === s ? point.labelMessage : msg(hidden) }
}
export function isSolo(m: Match) {
  return !m.room && !!seat(m, 'AI')
}
export type PracticeMatch = Pick<Match, 'level' | 'chapter' | 'lesson' | 'puzzle' | 'heist' | 'seats' | 'room'>
export function skirmishBot(m: PracticeMatch, side: Side) {
  return !m.room && m.seats[side].owner === 'AI' && !m.chapter && !m.lesson && !m.puzzle && !m.heist
}
export function sharedReplay(m: Match) {
  if (m.heist && m.heist.job !== 'hq') return false
  return isSolo(m) || sides.every((s) => m.shares.includes(s))
}
export function seatView(frame: Frame, s: Side): View {
  return privateBoard(frame[s], s)
}
export function checkSeatView(v: Pick<View, 'side' | 'corp' | 'runner'>, s: Side) {
  check(v?.side === s && !v.corp.deckOrder && !v.runner.deckOrder, 'Seat view unavailable')
}
export function privateBoard(v: View, s: Side): View {
  checkSeatView(v, s)
  if (s === 'corp') return v
  // HQ has no public order. Put known cards first so accessing one never
  // reveals when it entered HQ. Access handles describe slots in this view,
  // not physical copies that could be tracked across breaches or reorders.
  const known = v.corp.hand.filter((f) => f.id)
  // An on-access ability can suspend in a choice before the access menu.
  // A historical card can be absent from today's catalog. Keep its
  // private handle masked even when we can't identify the printing.
  const access = v.focus?.id && cards[v.focus.id]?.side !== 'runner' ? v.focus.uid : undefined
  if (!known.length && !access) return v
  const aliases = new Map<string, string>()
  let corp = v.corp
  if (known.length) {
    known.sort((a, b) => a.id!.localeCompare(b.id!) || Number(b.uid === access) - Number(a.uid === access))
    const hand: Face[] = known.map((f, i) => {
      const uid = 'seen-' + i
      aliases.set(f.uid, uid)
      return { ...f, uid }
    })
    while (hand.length < corp.hand.length) hand.push({ uid: 'hidden-' + hand.length })
    corp = { ...corp, hand }
  }
  if (access && !aliases.has(access)) {
    // Preserve public locations, including temporary forced encounters.
    const matches = (f: Face): boolean => f.uid === access || !!f.hosted?.some(matches)
    const onBoard = v.run?.temporaryIce?.uid === access ||
      matches(corp.identity) || corp.discard.some(matches) || corp.other.some(matches) || corp.scored.some(matches) ||
      v.runner.scored.some(matches) || v.rig.some(matches) ||
      v.servers.some((s) => s.root.some(matches) || s.ice.some(matches))
    if (!onBoard) aliases.set(access, 'access')
  }
  if (!aliases.size) return v
  const mask = (a: View['actions'][number]) => ({
    ...a,
    card: a.card && (aliases.get(a.card) ?? a.card),
    target: a.target && (aliases.get(a.target) ?? a.target),
  })
  // A blocked access is keyed by the same copy as the decision focus.
  // Never send the underlying HQ or R&D uid in the explanations map.
  const maskReasons = (reasons: NonNullable<View['unavailable']>) =>
    Object.fromEntries(Object.entries(reasons).map(([uid, actions]) => [aliases.get(uid) ?? uid, actions]))
  return {
    ...v, corp,
    focus: v.focus && { ...v.focus, uid: aliases.get(v.focus.uid) ?? v.focus.uid },
    ...(v.unavailable && { unavailable: maskReasons(v.unavailable) }),
    ...(v.nextUnavailable && { nextUnavailable: maskReasons(v.nextUnavailable) }),
    actions: v.actions.map(mask),
    ...(v.nextActions && { nextActions: v.nextActions.map(mask) }),
    responses: v.responses?.map(mask),
    ...(v.prepare && { prepare: { ...v.prepare, actions: v.prepare.actions.map(mask) } }),
  }
}
// A plan belongs to a live seat. Even a shared recording or a full-info
// viewer must not learn which responses were considered or queued.
function withoutResponsePlan(view: View): View {
  if (!view.prepare && view.prepared === undefined) return view
  const { prepare, prepared, ...rest } = view
  return rest
}

export function withoutPreparation(view: View): View {
  const plain = withoutResponsePlan(view)
  if (!plain.nextActions && !plain.nextUnavailable && !plain.nextAction && !plain.turnPasses && !plain.actions.some(a => a.keepTurnPass)) return plain
  const { nextActions, nextUnavailable, nextAction, turnPasses, ...rest } = plain
  return { ...rest, actions: rest.actions.map(({ keepTurnPass, ...action }) => action) }
}

// Uncommitted and interrupted answers belong only to the deciding seat.
export function withoutPlans(view: View): View {
  const plain = withoutPreparation(view)
  if (!plain.movementChoice && !plain.earlyChoice) return plain
  const { movementChoice, earlyChoice, ...rest } = plain
  return rest
}

// Use the same controls for a same-revision refresh and for validation.
// Neither a private change nor the cancellation marker mutates the frame.
export function liveTiming(m: Match, board: View): View {
  const settings = m.pendingTiming?.side === board.side ? m.pendingTiming.settings : undefined
  const forget = m.pendingTiming?.forget?.[board.side]
  const view = settings || forget ? { ...board, ...settings } : board
  if (forget) view.turnPasses = board.turnPasses?.filter(owner => !forget.includes(owner))
  if (m.rewind || m.winner || m.puzzle || guidedLesson(m)) {
    const { responses, ...rest } = view
    return withoutPreparation(rest)
  }
  const queued = m.nextAction?.side === board.side ? m.nextAction.action : undefined
  if (!m.room) {
    const { responses, ...rest } = view
    return withoutResponsePlan(queued ? { ...rest, nextAction: queued } : rest)
  }
  if (queued) return { ...withoutResponsePlan(view), nextAction: queued }
  if (!canPrepare(view)) return withoutResponsePlan(view)
  // During another player's payment or targeting prompt the owner can
  // cancel a request already in flight, but cannot start a new one.
  if (view.prepare?.when === 'resolve' && (!view.prepared || view.prepared !== board.prepared))
    return withoutResponsePlan(view)
  if (view.prepared !== undefined && !view.prepare?.actions.some(a => a.key === view.prepared)) {
    const { prepared, ...rest } = view
    return rest
  }
  return view
}
// Journal practice can send choices from the whole campaign. Only earlier
// decisions belong to this match, and only declared choices may be stored.
export function priorChoices(chapter: number, submitted?: Record<string, unknown>): Flags {
  const flags: Flags = {}
  for (let n = 1; n < chapter; n++) {
    const choice = getChapter(n, flags).choice
    if (!choice) continue
    const option = choice.options.find((o) => o.value === submitted?.[choice.key])
    if (option) flags[choice.key] = option.value
  }
  return flags
}
export function matchChoices(m: Match): Flags | undefined {
  if (!m.chapter || m.storyFlags) return m.storyFlags
  // Earlier saves recorded the seats and decks. Recover the branches that
  // affect the guide, even when the original browser campaign is gone.
  const conduit = !!m.seats.runner.deck?.cards.conduit
  const mirror = m.seats.corp.deck?.identity === decks.mirror.identity
  const flags: Flags = {}
  if ([3, 6, 7, 8, 10].includes(m.chapter)) flags.route = conduit ? 'conduit' : 'docklands'
  if (m.chapter === 5) flags.custody = conduit ? 'decoy' : 'vault'
  if ([7, 9, 10].includes(m.chapter)) flags.custody = mirror ? 'decoy' : 'vault'
  if (m.chapter === 8) flags.record = mirror ? 'signed' : 'inside'
  if (m.chapter === 10) flags.address = m.seats.corp.owner === 'AI' ? 'renew' : 'seal'
  return flags
}
export function savedScorecards(m: Match) {
  return m.winner && m.scorecards?.branch === m.branch ? m.scorecards : undefined
}

export function identityPrinting(id?: string, pins?: Printings): Printings {
  const code = id && pins?.[id]
  return id && isPrinting(id, code) ? { [id]: code } : {}
}

function publicIdentities(corp?: string, runner?: string, corpPins?: Printings, runnerPins?: Printings) {
  if (!corpPins && !runnerPins) return
  const choices = { ...identityPrinting(corp, corpPins), ...identityPrinting(runner, runnerPins) }
  return Object.keys(choices).length ? choices : undefined
}

export function brief(m: Match, s: Side): Brief {
  const { id, room, title, at, revision, branch, winner, chapter, runId, level } = m
  const other = rival(s)
  const expired = replayExpired(m)
  const identities = m.seats.corp.deck && m.seats.runner.deck ? {
    corp: m.seats.corp.deck.identity, runner: m.seats.runner.deck.identity,
  } : m.identities
  const pins = m.printings ?? m.identityPrintings
  const identityPrintings = publicIdentities(identities?.corp, identities?.runner, pins, pins)
  return {
    id,
    room,
    title,
    at,
    revision,
    branch,
    winner,
    winCondition: m.winCondition,
    reason: m.reason,
    deckFormats: deckFormats(m),
    identities, identityPrintings,
    score: m.score,
    guestExpiresAt: m.guestExpiresAt,
    openExpiresAt: m.openExpiresAt,
    reopenExpiresAt: reopenDeadline(m),
    replayExpiresAt: winner ? m.guestExpiresAt ?? m.replayExpiresAt : undefined,
    replayExpired: expired || undefined,
    heist: m.heist,
    heistAbandoned: m.heistAbandoned,
    heistReveal: winner && m.heist?.sites && m.heist.job === 'hq' && m.heistSeed
      ? corpProfile(m.heistSeed, divisionFor(m.heist)) : undefined,
    puzzle: m.puzzle,
    solved: m.solved,
    puzzleSolvedAt: m.puzzleSolvedAt,
    chapter,
    campaign: m.campaign,
    runId,
    storyFlags: matchChoices(m),
    mission: m.mission,
    fullGame: m.fullGame,
    lesson: m.lesson,
    olderLessonDeal: m.replayExpired ? m.olderLessonDeal : m.lesson && m.seed !== lessons[m.lesson]?.seed ? true : undefined,
    level,
    side: s,
    opponent: room ? {
      name: m.seats[other].name,
      account: m.seats[other].account,
      share: !expired && m.shares.includes(other),
      rematch: !expired && m.votes.includes(other),
    } : undefined,
    shared: !expired && sharedReplay(m),
    grantedView: !expired && winner && m.shares.length === 1 ? m.grantedView : undefined,
    replayRevealed: !expired && winner ? m.replayRevealed : undefined,
    share: !expired && m.shares.includes(s),
    rematch: !expired && m.votes.includes(s),
    rematched: sides.every((s) => m.votes.includes(s)),
    swapSides: m.swapSides,
  }
}
// The colon keeps the opaque directory ID outside the invitation alphabet.
export const privateRoomId = (id: string) => 'private:' + createHash('sha256').update(id).digest('base64url')
export const joinKey = (id: string, owner: string) => createHash('sha256').update(`joined\0${id}\0${owner}`).digest('hex')
export const newWatchInvite = () => 'view_' + id()
export const isWatchInvite = (key: string) => /^view_[A-Za-z0-9_-]{24}$/.test(key)

export function roomViewing(room: Room) {
  // A revocation written by an older replica takes precedence over the token.
  if (room.watchInvite && room.spectators !== false) return 'invite'
  if (!room.spectators) return 'off'
  return !room.private || room.publicSpectators ? 'public' : 'invite'
}

export function allowsRoomViewing(room: Room, key: string) {
  const viewing = roomViewing(room)
  if (viewing === 'invite') return key === (room.watchInvite ?? room.id)
  return viewing === 'public' && (key === room.id || (room.private && key === privateRoomId(room.id)))
}

// A seat can commit before every replica has retired that account's
// waiting-room subscription. The player is already at the table.
export function isViewer(r: Room, name: string) {
  return name !== r.seats.corp?.name && name !== r.seats.runner?.name
}

export type RoomProfile = Pick<SeatInfo, 'portrait' | 'profileKey'>
export type RoomPresence = { online: Set<string>; mobile: Set<string> }

export function roomActivityMinute(r: Room | Match) {
  const at = r.lastActiveAt ?? ('at' in r ? r.at : undefined)
  if (at !== undefined) return Math.floor(at / 60_000) * 60_000
}

// Direct inspections and updates must echo the exact address the viewer
// supplied. A watch invitation never discloses the private seat invitation.
export function roomInfo(r: Room, { online, mobile }: RoomPresence, owner?: string, viewers?: string[], profiles?: Map<string, RoomProfile>, key = r.id): RoomInfo {
  const status = r.match ? 'playing' : r.seats.corp && r.seats.runner ? 'preparing' : 'open'
  const corp = r.seats.corp?.deck?.identity, runner = r.seats.runner?.deck?.identity
  const identities = corp || runner ? { corp, runner } : undefined
  const identityPrintings = publicIdentities(corp, runner,
    r.seats.corp?.ready ? r.seats.corp.printings : undefined,
    r.seats.runner?.ready ? r.seats.runner.printings : undefined)
  const viewing = roomViewing(r)
  const audience = viewing !== 'off' ? viewers?.filter(name => isViewer(r, name)) : undefined
  const spectatorCount = audience?.length || undefined
  const inviteOnly = r.private && !r.publicSeats
  const masked = inviteOnly && owner === undefined
  const info: RoomInfo = {
    id: masked ? privateRoomId(r.id) : key,
    lastActiveAt: roomActivityMinute(r),
    title: r.title, format: r.format, private: inviteOnly, status, identities, identityPrintings, spectatorCount, seats: {},
    openDecklists: r.openDecklists, livePointers: r.livePointers,
    viewing, fullInfo: viewing !== 'off' && !!r.fullInfo,
    publicFullInfo: !!(viewing === 'public' && r.fullInfo && r.publicFullInfo),
    allowSpectatorChat: viewing !== 'off' && r.allowSpectatorChat !== false,
  }
  if (masked) {
    if (viewing === 'public') {
      info.spectators = info.publicSpectators = true
      info.match = r.match
    }
    return info
  }
  const side = owner === undefined ? undefined : seat(r, owner)
  const us = side && !r.match ? r.seats[side] : undefined
  const spectators = side ? viewing !== 'off' : allowsRoomViewing(r, key)
  const chatId = side && r.chatId
  const seats = Object.fromEntries(
    sides
      .filter((s) => r.seats[s])
      .map((s) => {
        const v = r.seats[s]!
        const profile = v.account ? profiles?.get(v.owner) : undefined
        const connected = online.has(v.owner)
        return [s, { name: v.name, account: v.account, ready: v.ready, online: connected,
          mobile: (!r.match && !connected && mobile.has(v.owner)) || undefined,
          profileKey: profile?.profileKey, portrait: owner !== undefined && !r.match ? profile?.portrait : undefined,
          cardBack: v.ready ? seatBack(v) : undefined,
          cardAnimations: v.ready ? seatAnimations(v.cardAnimations) : undefined }]
      }),
  )
  return {
    ...info,
    joinKey: side && joinKey(r.id, owner!),
    spectators,
    watchOnly: key !== r.id || undefined,
    watchInvite: side && viewing === 'invite' ? r.watchInvite : undefined,
    publicSpectators: r.publicSpectators,
    spectatorNames: side && spectatorCount ? audience : undefined,
    side,
    seats,
    chatId,
    chat: chatId && !r.match ? chatLines(r, owner!) : undefined,
    match: side || spectators ? r.match : undefined,
    // In play, the seat already receives its decklist on the match snapshot.
    deck: us?.deck,
    readyPrintings: side && us?.ready && us.deck ? deckPrintings(side, us.deck, us.printings) : undefined,
  }
}
export function guidedLesson(m: Match) {
  if (m.room || !m.lesson || m.unguided || retiredChapter(m)) return
  const lesson = lessons[m.lesson]
  // Keep the lesson's layout through the final score animation. This
  // does not keep the other seat's hand open or supply another move.
  if (m.seed === lesson.seed && ((m.lessonPos ?? 0) < lesson.steps.length || (m.winner && lesson.openHands)))
    return lesson
}

export function lessonStep(m: Match, v: View) {
  const lesson = guidedLesson(m)
  if (!lesson || v.winner || v.decision !== v.side) return
  const steps = lesson.steps,
    pos = m.lessonPos ?? 0
  const cue = steps[pos]
  if (cue?.actor !== (m.seats[v.side].owner === 'AI' ? 'opponent' : 'learner')) return
  const action = cue.pick(v)
  if (!action) return
  const numbered = (step: typeof cue) => step.actor === 'learner' && (cue.prelude || !step.prelude)
  const explanation = cue.explain?.(v)
  const { alternatives } = cue
  return {
    key: action.key,
    title: explanation?.title ?? cue.title ?? '',
    text: explanation?.text ?? cue.text ?? '',
    practice: cue.practice,
    alternatives: alternatives && v.actions.filter(a => alternatives(a, v)).map(a => a.key),
    feedback: cue.feedback,
    topic: cue.topic,
    reading: cue.reading,
    keep: cue.keep,
    number: steps.slice(0, pos + 1).filter(numbered).length,
    total: steps.filter(numbered).length,
  }
}
// A full-information key is issued for every full-view deal. Removing it
// revokes both the link and any public grant, even on a stale subscription.
export function publicFullViewing(m: Match) {
  return !!(m.spectators && (m.listed || m.publicSpectators) && m.publicFullInfo && m.fullKey)
}

export function matchViewing(m: Match): Pick<Snapshot, 'private' | 'viewing' | 'fullInfo' | 'publicFullInfo' | 'allowSpectatorChat' | 'livePointers'> {
  if (!m.room) return {}
  return {
    private: !m.listed && !m.publicSeats,
    viewing: m.spectators ? (m.listed || m.publicSpectators ? 'public' : 'invite') : undefined,
    fullInfo: !!(m.spectators && m.fullKey),
    publicFullInfo: publicFullViewing(m),
    allowSpectatorChat: spectatorChatEnabled(m),
    livePointers: m.livePointers,
  }
}

// A proposal survives reconnects even when history cannot be loaded. Only
// the public run destination and credit pools belong in its board summary.
export function rewindContext(back: number, site: string | undefined, corp: number, runner: number) {
  const distance = msg(back === 1 ? '{0} decision back' : '{0} decisions back', back)
  const board = joinMessages([
    ...(site ? [joinMessages([msg('Run on'), serverName(site)], ' ')] : []),
    msg('Corp {0}₡', corp), msg('Runner {0}₡', runner),
  ])
  return { context: english(joinMessages([distance, board])), contextMessages: { distance, board } }
}

export function snapshot(m: Match, s: Side, prev: Head, botError?: string, viewers?: string[]): Snapshot {
  const lesson = guidedLesson(m)
  const other = rival(s)
  // Keep the registered list separate from the engine, hints and replay frames.
  // Canonical ordering also hides the order in which a custom deck was built.
  const counts = (m.room ? m.openDecklists : skirmishBot(m, other)) && m.seats[other].deck?.cards
  const decklist = m.seats[s].deck?.cards
  const opponentDecklist = counts ? Object.fromEntries(Object.keys(counts).sort().map(id => [id, counts[id]])) : undefined
  const openHands = lesson?.openHands && m.runId === 'lessons' && !m.winner && m.seats[other].owner === 'AI'
  let view = liveTiming(m, seatView(prev.frame, s))
  // Only the learner sees the bot's hand. Leave the saved frame, bot view,
  // other hidden zones, and the ordinary replay untouched.
  if (openHands) {
    const hand = seatView(prev.frame, other)[other].hand
    view = { ...view, [other]: { ...view[other], hand } }
  }
  const pace = opponentSteps(m, s)
  const pos = m.lessonPos ?? 0
  const watch = openHands && view.decision === other ? lesson.steps[pos]?.watch : undefined
  const result = brief(m, s)
  const blocked = rewindBlock(result)
  const r = blocked ? undefined : m.rewind
  const pending = m.winner ? undefined : m.rewardCandidates?.filter(goal => goal.side === s)
  if (m.winner) {
    result.totals = savedScorecards(m)?.[s]
    if (!result.totals) result.totalsPending = true
  }
  return {
    brief: result,
    rewards: m.rewards?.[s],
    pendingAchievements: pending?.length ? pending.map(goal => goal.id) : undefined,
    ...matchCosmetics(m),
    ...matchViewing(m),
    spectatorNames: m.spectators ? viewers : undefined,
    canCloseViewing: m.spectators ? !m.listed || !!m.publicSeats : undefined,
    watchKey: m.spectators ? m.watchKey : undefined,
    fullKey: m.spectators ? m.fullKey : undefined,
    step: prev.rev,
    recordedAt: prev.recordedAt,
    lastDecisionBy: prev.side ?? undefined,
    view,
    instruction: lessonStep(m, view),
    opponentSteps: pace,
    opponentPaceOpening: opponentPaceOpening(m, view),
    opponentMoveFrom: pace === 'paused' ? m.opponentMove?.from : undefined,
    independent: m.lesson && !lesson,
    openHands,
    lessonBoard: lesson?.openHands ? lesson.steps.slice(0, (m.lessonPos ?? 0) + 1).flatMap(step => step.reveal ?? []) : undefined,
    // One teaching note can span several plays. Show it with the first
    // paused receipt only; automatic playback keeps the note in place.
    lessonWatch: pace === 'paused' && watch === lesson?.steps[pos - 1]?.watch ? undefined : watch,
    decklist, opponentDecklist,
    printings: visiblePrintings(m.printings, view, decklist, opponentDecklist),
    undo: !blocked && (m.puzzle ? m.head > (m.puzzleOpeningThrough ?? 0) : !r && canRewindFree(m, s, prev.parent)),
    chat: m.room ? chatLines(m, m.seats[s].owner) : undefined,
    lastRewind: m.lastRewind,
    rewind: r && {
      by: r.by, to: r.to, count: r.count, proposal: r.proposal, point: scopedPoint(r.point, s),
      context: r.context, contextMessages: r.contextMessages,
    },
    botError,
  }
}
