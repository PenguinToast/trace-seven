import type { BasicClicks, PlaybackMove } from './engine/playbackMove.ts'
import { sanitizeCardAnimations, type CardAnimations } from './cardAnimations.ts'
import type { ArchivesPlan, MovePlan, View, Side, Winner, MissionId } from './types.ts'
import type { Deck } from './catalog.ts'
import type { Printings } from './poolPrintings.ts'
import type { RuleChoice } from './ruleChoice.ts'
import type { Flags } from './story/index.ts'
import type { LessonKey, LessonTopic, LessonFeature } from './story/lessons.ts'
import type { Reading } from './story/cardReadings.ts'
// An older peer must reject an unsupported move plan instead of playing
// the ordinary move. Keep the prefixes identical at both ends of the wire.
export const movePrefix = {
  order: 'order/', pick: 'pick/', discard: 'discard/', break: 'break/', run: 'run/', host: 'host/', approach: 'approach/',
  reviewPrograms: 'review-programs/', keepTurn: 'keep-turn/', gripBreak: 'grip-break/', fund: 'fund/',
  archives: 'archives/', reverseGroups: 'reverse-groups/',
} as const
// The server expands these shortcuts into ordinary, individually recorded moves.
export type BoardPlan<Row = number> = MovePlan<Row> & {
  runServer?: string; iceHost?: string; rigHost?: string
  gripBreak?: { ice?: string; subs: Row[]; cards: string[] }
  archives?: { quote: string; picks: ArchivesPlan }
}
export function boardMoveKey(key: string, plan: BoardPlan) {
  const prefix = plan.reverseGroups ? movePrefix.reverseGroups : plan.archives ? movePrefix.archives
    : plan.orderKeys ? movePrefix.order : plan.pickKeys ? movePrefix.pick : plan.discards ? movePrefix.discard : plan.breakPlan ? movePrefix.break
    : plan.fundingPlan ? movePrefix.fund : plan.gripBreak ? movePrefix.gripBreak : plan.passOnApproach ? movePrefix.approach : plan.keepTurnPass ? movePrefix.keepTurn
    : plan.reviewPrograms ? movePrefix.reviewPrograms : plan.runServer ? movePrefix.run : plan.iceHost || plan.rigHost ? movePrefix.host : ''
  return prefix + key
}
export const minPasswordLength = 8
export const maxPasswordLength = 128
export const sides: Side[] = ['corp', 'runner']
export const rival = (s: Side): Side => (s === 'runner' ? 'corp' : 'runner')
export const levels = ['easy', 'medium', 'hard'] as const
// Older results and recordings still use the fourth opponent name.
export const legacyAdaptiveLevel = 3
export const neuralLevel = 4
export const difficulty = ['Apprentice', 'Operator', 'Architect', 'Adaptive', 'Neural'] as const
export const skillLabels = ['Easy', 'Medium', 'Hard'] as const
export type ReleaseNotes = { title: string; changes: string[] }
export type Release = { number: number; commit: string; notes: ReleaseNotes; firstLive?: number }
export type ReleaseInfo = {
  live: Release
  earlier: Release[]
  started: number
  browser?: string
  notes?: Record<string, string>
  opening?: { script: string; catalog: string; style: string }
}
export const maxReplayBytes = 32 * 1024 * 1024
// Public cosmetics are chosen once per seat, never per hidden card.
export const cardBacks = ['Classic', 'Trace', 'Orbit', 'Koi', 'Skyhook', 'Vault', 'Headquarters', 'Laboratory'] as const
export type CardBack = typeof cardBacks[number]
export const defaultCardBack = cardBacks[0]
export const isCardBack = (value: unknown): value is CardBack => cardBacks.some(back => back === value)
export type TableBacks = Record<Side, CardBack>
// Public edition IDs only. A viewer's illustration pins never travel with a table.
export type DeckFormats = Record<Side, string>
export type TableAnimations = Partial<Record<Side, CardAnimations>>

// Old and future recordings may omit designs or name ones we don't know.
// Project the same fixed catalog for every seat, independent of the deck.
export function seatAnimations(input: unknown): CardAnimations | undefined {
  if (input === undefined) return
  const choices = sanitizeCardAnimations(input)
  return Object.keys(choices).length ? choices : undefined
}
export function tableAnimations(input?: TableAnimations): TableAnimations | undefined {
  const corp = seatAnimations(input?.corp), runner = seatAnimations(input?.runner)
  if (corp || runner) return { ...(corp && { corp }), ...(runner && { runner }) }
}

// Expanded playback model and compatibility replies for older clients.
export const replayFormatVersion = 1
// Legacy compressed snapshots and the private recovery envelope.
export const compactReplayVersion = 2
// Playback is a sequence of visible outcomes, independent of the live
// command protocol. A position is always paired with its incoming move.
export const playbackVersion = 3
export function validRecordedAt(value: number | undefined) {
  return value === undefined || (Number.isSafeInteger(value) && value >= 0 && Number.isFinite(new Date(value).getTime()))
}
export type PlaybackTape = {
  deckFormats?: DeckFormats
  printings?: Printings
  /** Finished seat stats response only. Never persisted or exported. */
  opponentClicks?: BasicClicks
  formatVersion: typeof playbackVersion
  version: string
  perspective: Side | 'omni'
  branch: number
  cardBacks?: TableBacks
  cardAnimations?: TableAnimations
  reportedMove?: number
  steps: { board: unknown; move: PlaybackMove; recordedAt?: number }[]
}
export type Tape = {
  deckFormats?: DeckFormats
  /** Match-start art, only for designs seen from this perspective. */
  printings?: Printings
  // Populated in memory for v3 playback. Never sent to older clients.
  moves?: PlaybackMove[]
  /** Epoch milliseconds by playback index. Older positions may be undated. */
  recordedAt?: (number | null)[]
  opponentClicks?: BasicClicks
  /** Cursor on the saved branch when opened from an admin report. */
  reportedMove?: number
  formatVersion: typeof replayFormatVersion
  decisions: string[]
  decisionMessages?: import('./engine/messages.ts').Message[]
  // The engine fingerprint that produced the recording.
  version: string
  views: View[]
  perspective: Side | 'omni'
  branch: number
  cardBacks?: TableBacks
  cardAnimations?: TableAnimations
}
export type CompactTape = Omit<Tape, 'moves' | 'recordedAt' | 'opponentClicks' | 'decisions' | 'formatVersion' | 'decisionMessages' | 'views'> & {
  formatVersion: typeof compactReplayVersion
  decisionMessages: import('./engine/messages.ts').Message[]
  views: unknown[]
}
type ReplayPayload = Tape | CompactTape | PlaybackTape | { encoding: 'gzip'; data: string }
// A resolved pre-v3 URL is request metadata, never part of a download.
export type ReplayResponse = ReplayPayload | { replay: ReplayPayload; bookmark: number }
export type ReplayLink = { key: string; perspective: Tape['perspective']; guests: boolean }
export const replaySignIn = 'Sign in to watch this replay.'
export type SeatInfo = {
  name: string; account?: boolean; ready: boolean; online: boolean; cardBack?: CardBack
  cardAnimations?: CardAnimations
  /** This disconnected waiting player opted in to alerts on a current session. */
  mobile?: boolean
  /** Public profile links only. */
  profileKey?: string
  /** Shown inside a waiting room regardless of profile sharing. */
  portrait?: string
}
export function playerName(seat: Pick<SeatInfo, 'name' | 'account'>) {
  if (seat.account) return '@' + seat.name
  return seat.name === 'Guest' ? 'Guest' : 'Guest · ' + seat.name
}
export const roomTitleLimit = 64
export const roomVisitInterval = 5 * 60_000
// Allow two missed visits, and the same thinking time between moves.
export const recentActivityWindow = 15 * 60_000
export const tableName = (name: string) => name + '’s table'
export type RoomDefaults = {
  side: Side
  format: string
  ruleChoice?: RuleChoice
  openDecklists: boolean
  /** Missing on legacy preferences. New room setup defaults to on. */
  livePointers?: boolean
  isPublic: boolean
  /** Independent of seats. Older accounts stored the last invite-only choice here. */
  audience: 'off' | 'link' | 'public'
  hidden: 'off' | 'link' | 'public'
  allowSpectatorChat: boolean
}
export type RoomInfo = {
  /** A private directory entry has an opaque ID that cannot be used as an invitation. */
  id: string
  /** Lets this seat match a join alert to its room. Grants no access. */
  joinKey?: string
  title: string
  private: boolean
  status?: 'open' | 'preparing' | 'playing'
  /** Last seated activity, to the minute. Undated games use the deal time. */
  lastActiveAt?: number
  /** Both seats share starting card counts at the deal. */
  openDecklists?: boolean
  livePointers?: boolean
  /** Listing policy, independent of whether this address can be used to watch. */
  viewing?: 'off' | 'invite' | 'public'
  /** Whether this seat or address can use the spectator feed. */
  spectators?: boolean
  /** Separate waiting-room invitation. Only seats receive it. */
  watchInvite?: string
  /** Inspection through a viewing invitation never grants a seat. */
  watchOnly?: boolean
  /** Invite-only seats with public-card viewing from the directory. */
  publicSpectators?: boolean
  /** Spectators may always chat while waiting. This controls chat once play starts. */
  allowSpectatorChat?: boolean
  watchKey?: string
  fullInfo?: boolean
  /** The lobby can open all perspectives without a separate full-information key. */
  publicFullInfo?: boolean
  format: string
  seats: Partial<Record<Side, SeatInfo>>
  /** Selected identity codes are visible even when the seats are invite-only. */
  identities?: Partial<Record<Side, string>>
  identityPrintings?: Printings
  /** Only the readied seat, while that seat's own list is available. */
  readyPrintings?: Printings
  spectatorCount?: number
  /** Current viewers, visible to the two seats only. */
  spectatorNames?: string[]
  side?: Side
  /** Seats use this ID to guard sends against opponent changes. */
  chatId?: string
  chat?: ChatLine[]
  deck?: Deck
  match?: string
}
export type Brief = {
  deckFormats?: DeckFormats
  identityPrintings?: Printings
  id: string
  room?: string
  /** The recording retains its room identity and replay permissions, but no live votes. */
  archivedRoom?: boolean
  title: string
  at: number
  side: Side
  identities?: Record<Side, string>
  score?: { turn: number; corp: number; runner: number }
  totalsPending?: boolean
  totals?: import('./engine/matchStats.ts').MatchTotals
  /** Finished results only. Zero closes undated and already compacted games. */
  reopenExpiresAt?: number
  replayExpiresAt?: number
  guestExpiresAt?: number
  openExpiresAt?: number
  /** Match history can confirm expiry even if the viewer's clock is behind. */
  openExpired?: true
  replayExpired?: boolean
  opponent?: { name: string; account?: boolean; share: boolean; rematch: boolean; profileKey?: string }
  revision: number
  branch: number
  winner?: Winner
  winCondition?: import('./outcomes.ts').WinCondition
  reason?: string
  heist?: import('./heist/model.ts').Heist
  heistAbandoned?: true
  heistReveal?: import('./heist/plans.ts').Profile
  puzzle?: string
  solved?: boolean
  puzzleSolvedAt?: number
  chapter?: number
  campaign?: string
  runId?: string
  storyFlags?: Flags
  mission?: MissionId
  fullGame?: boolean
  lesson?: LessonKey
  olderLessonDeal?: boolean
  level?: number
  shared: boolean
  // A lone legacy offer is conditional and grants no access by itself.
  grantedView?: Side
  replayRevealed?: true
  share: boolean
  rematch: boolean
  rematched?: boolean
  swapSides?: boolean
}
export function isSkirmish(b: Pick<Brief, 'room' | 'heist' | 'puzzle' | 'chapter' | 'lesson' | 'runId'>) {
  return !b.room && !b.heist && !b.puzzle && !b.chapter && !b.lesson && !b.runId
}
export function opponentPaceMode(b: Pick<Brief, 'room' | 'runId'>) {
  if (!b.room) return b.runId === 'lessons' ? 'lessons' : 'solo'
}
export function accountTimingMatch(b: Pick<Brief, 'lesson' | 'runId' | 'puzzle'>) {
  // Scripted positions and lesson free play keep their own timing.
  return !b.lesson && b.runId !== 'lessons' && !b.puzzle
}
export function replayExpired(b: Pick<Brief, 'winner' | 'replayExpiresAt' | 'replayExpired'>, now = Date.now()) {
  return !!b.winner && (b.replayExpired === true || (b.replayExpiresAt !== undefined && b.replayExpiresAt <= now))
}

export function guestExpired(b: Pick<Brief, 'guestExpiresAt'>, now = Date.now()) {
  return b.guestExpiresAt !== undefined && b.guestExpiresAt <= now
}

export function openExpired(b: Pick<Brief, 'winner' | 'openExpiresAt' | 'openExpired'>, now = Date.now()) {
  return !b.winner && b.openExpiresAt !== undefined && (b.openExpired || b.openExpiresAt <= now)
}

// The latest Heist defines the current attempt even after expiry. Opening
// a result puts it first in the client cache, so compare deal times.
export function currentGames(games: Brief[], now = Date.now()) {
  let latest: Brief | undefined
  for (const g of games) {
    if (g.heist && !guestExpired(g, now) && (!latest || g.at > latest.at)) latest = g
  }
  return games.flatMap(g => {
    if (guestExpired(g, now)) return []
    if (!openExpired(g, now) || (g.puzzle && g.solved)) return [g]
    return g === latest ? [{ ...g, heistAbandoned: true as const }] : []
  })
}

export const matchErrors = {
  reopenExpired: 'Rewind is closed. You can reopen a match for 30 minutes after it ends.',
  full: 'You have 16 open matches. Finish or concede one to free a slot.',
  opponentFull: 'Your opponent has 16 open matches. Ask them to finish or concede one, then try again.',
  expired: 'This unfinished match expired. Start a new match to play again.',
} as const

export function canOfferResult(b: Brief) {
  return !!b.room && !!b.winner && !b.archivedRoom && !replayExpired(b)
}

export function canViewReplay(b: Brief, perspective: Tape['perspective']) {
  return !!b.winner && !replayExpired(b) && (perspective === 'omni' ? b.shared :
    sides.includes(perspective) && (perspective === b.side || perspective === b.grantedView || b.shared))
}

export const reopenWindow = 30 * 60 * 1000

export function reopenExpired(b: Pick<Brief, 'winner' | 'reopenExpiresAt'>, now = Date.now()) {
  return !!b.winner && b.reopenExpiresAt !== undefined && b.reopenExpiresAt <= now
}

export function rewindBlock(b: Brief, now = Date.now()) {
  if (replayExpired(b, now)) return 'The recording expired. The result is still in Match history.'
  if (b.heist && (b.winner || b.heistAbandoned)) return 'Completed Heist raids are final.'
  // Disclosure permanently closes multiplayer rewind, even after revocation.
  if (b.winner && b.room) {
    if (b.rematched) return 'Rewind is closed because both players agreed to a rematch.'
    if (b.shared) return 'Rewind is closed because both players shared the full replay.'
    if (b.grantedView || b.replayRevealed) return 'Rewind is closed because a private replay view was shared.'
  }
  if (reopenExpired(b, now)) return matchErrors.reopenExpired
}
// Shared chapter numbers and mission setups can belong to different stories.
// Older matches have no campaign field, including journal practice and lessons.
export const campaignId = 'second-shift'
export const retiredChapter = (m: Pick<Brief, 'chapter' | 'campaign'>) =>
  !!m.chapter && m.campaign !== campaignId
export type HistoryPoint = {
  rev: number
  turn: number
  side: Side
  phase: string
  labelMessage: import('./engine/messages.ts').Message
  // This seat can take back this decision and every later one immediately.
  free?: boolean
  // A consequence from the requesting seat's log, never stored with a shared proposal.
  eventMessage?: import('./engine/logMessages.ts').StructuredLog
}
export type LobbyChatLine = { n: number; at: number; name: string; text: string; mine?: boolean }
export type ChatLine = LobbyChatLine & { side?: Side }
/** Transient room activity. Never appended to message history or unread counts. */
export type ChatEvent = { room?: string; match?: string; name: string; joined: boolean; at: number; side?: Side }
export type SpectatorRoom = {
  id: string
  lines: ChatLine[]
  match?: string
  watchKey?: string
  publicFullInfo?: boolean
  closed?: boolean
}
export type Rewind = {
  by: Side; to: number; proposal: string; point: HistoryPoint
  count?: number
  context?: string
  contextMessages?: { distance: import('./engine/messages.ts').Message; board: import('./engine/messages.ts').Message }
}
export type RewindNotice = { by: Side; count: number; branch: number; turn: number }
export type Perspective = 'public' | Side | 'omni'
export type WatchTarget = { match: string; perspective: Perspective; watchKey?: string; fullKey?: string }
// Each log page starts with the previous board when it begins mid-game.
// The context board is only for comparison. It contributes no entries.
export type LogPage = {
  printings?: Printings
  previous?: { step: number; board: import('./engine/playbackDelta.ts').Board }
  steps: { step: number; board: import('./engine/playbackDelta.ts').Board; recordedAt?: number }[]
}

// Coordinates are integer percentages within an installed card or server.
// The server assigns side from the authenticated seat, never from the input.
export type PointerTarget = { kind: 'card' | 'server'; id: string; x: number; y: number }
export type BoardPointer = { match: string; revision: number; target: PointerTarget | null; side: Side }

export type Snapshot = {
  /** Owners' choices for designs visible in this perspective. Absent on older tables. */
  printings?: Printings
  /** This match's permanent unlocks, only for the player occupying this seat. */
  rewards?: string[]
  pendingAchievements?: string[]
  livePointers?: boolean
  /** Admin observers use a separate read-only feed and log. */
  admin?: true
  cardBacks?: TableBacks
  cardAnimations?: TableAnimations
  /** Current account artwork on live multiplayer boards. Never part of a recording. */
  portraits?: Partial<Record<Side, string>>
  spectator?: Record<Side, string>
  spectatorNames?: string[]
  perspective?: Perspective
  private?: boolean
  viewing?: 'public' | 'invite'
  fullInfo?: boolean
  publicFullInfo?: boolean
  canCloseViewing?: boolean
  watchKey?: string
  fullKey?: string
  // The decision that produced this board. A rewind vote can advance
  // the match revision without changing the board.
  step?: number
  /** Server time of the displayed step in epoch milliseconds, when known. */
  recordedAt?: number
  // Same seat as the latest history row, without its input or timing policy.
  lastDecisionBy?: Side
  instruction?: {
    key: string; title: string; text: string; topic?: LessonTopic; reading?: Reading; keep?: string[]; number: number; total: number
    practice?: boolean; alternatives?: string[]; feedback?: Record<string, string>
  }
  independent?: boolean
  openHands?: boolean
  lessonBoard?: LessonFeature[]
  lessonWatch?: string
  /** Only for the human seat in a solo game. */
  opponentSteps?: 'auto' | 'step' | 'paused'
  /** Opening human decision in a non-lesson solo game, including puzzles. */
  opponentPaceOpening?: true
  /** Recording step just before the opponent's visible move. */
  opponentMoveFrom?: number
  decklist?: Record<string, number>
  /** Starting counts for the opposing seat, never draw order or hidden locations. */
  opponentDecklist?: Record<string, number>
  brief: Brief
  view: View
  undo: boolean
  botError?: string
  chat?: ChatLine[]
  allowSpectatorChat?: boolean
  rewind?: Rewind
  lastRewind?: RewindNotice
}
export type Lobby = { rewards?: string[]; rooms: RoomInfo[]; games: Brief[]; publicOrigins?: readonly string[]; chat?: LobbyChatLine[] }

export const matchPageSize = 30
export const matchQueryLimit = 120
export type MatchHistoryPage = {
  games: Brief[]
  counts: [all: number, inProgress: number, finished: number, expired: number]
  page: number
  asOf: number
}

export const bugTextLimit = 3000
export const reportPages = [
  'home', 'camp', 'practice', 'heist', 'puzzles', 'lobby', 'deck', 'archive', 'profile', 'table', 'replay', 'spectator', 'file', 'admin',
] as const
export type BugReport = {
  description: string
  page: typeof reportPages[number]
  build?: string
  width: number
  height: number
  position?: {
    match: string; branch: number; step: number; perspective: Side | 'omni'; move?: number
    // Earlier playback counted every saved revision, including timing preferences.
    formatVersion?: typeof playbackVersion
  }
}
