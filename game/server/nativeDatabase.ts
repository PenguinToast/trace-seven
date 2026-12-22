import { decks } from '../catalog.ts'
import { divisions } from '../heist/plans.ts'
import { skirmishTitle } from '../matchSearch.ts'
import { legacyAdaptiveLevel, matchErrors, matchPageSize, reopenWindow } from '../protocol.ts'
import { communityPageSize, isCommunityPuzzle, type PuzzleDraft } from '../puzzles/author.ts'
import { puzzleCommentLimit, puzzleStatsLimit } from '../puzzles/social.ts'
import type { Puzzle } from '../puzzles/types.ts'
import { lessons } from '../story/lessons.ts'
import type { Operation } from './commands.ts'
import { joinPushDevice } from './joinPush.ts'
import { query } from './nativeTransport.ts'
import { privatePuzzleFields, puzzleSummary } from './puzzleCatalog.ts'
import { migrateSolution } from './puzzleSolution.ts'
import type { SocketIdentity } from './session.ts'
import { annotateCommand } from './tracing.ts'
import { check, identifier, Invalid, missingReceipt, plain, type Fields } from './validation.ts'

type ReadResult =
  | { status: 'wire'; raw: string }
  | { status: 'ok'; value: unknown }
  | { status: 'session' | 'error' | 'unsupported' }
  | { status: 'invalid'; reason: string }

type Position = { position: Puzzle; alternatives: number | null; edition?: string; author?: string; public: boolean }
type Result = ReadResult | { status: 'listing'; items: Position[] } | { status: 'draft'; value: PuzzleDraft }

const operations = [
  'openMatches', 'matchHistory',
  'roomDefaults', 'joinPushStatus', 'puzzleDrafts', 'puzzleDraft', 'puzzles',
  'communityPuzzles', 'communityPuzzle', 'puzzleStats', 'puzzleComments',
] as const satisfies readonly Operation[]
type Read = (typeof operations)[number]
export function supports(op: Operation): op is Read {
  return operations.some(value => value === op)
}

// The same game data drives the browser, saved-match upgrades and native
// archive projection. Keep dynamic content out of the database binary.
const archiveRules = {
  reopenWindow, legacyAdaptiveLevel, mediumTitle: skirmishTitle(1), mirror: decks.mirror.identity,
  lessons: Object.fromEntries(Object.entries(lessons).map(([key, lesson]) => [key, lesson.seed])),
  plans: Object.fromEntries(Object.entries(divisions).map(([key, division]) => [key, division.plans])),
}
const archive = (view: object) => ({ op: 'archive', now: Date.now(), rules: archiveRules, view })

// Send only bounded protocol fields. The worker's authenticated player is
// separate from client input, including any forged owner or session fields.
// An invalid read still checks revocation before returning a validation error.
function request(player: SocketIdentity, op: Read, p: Fields, publicKey: string) {
  if (p.name !== undefined && !plain(p.name, 24)) return
  switch (op) {
    case 'openMatches': return archive({ kind: 'open' })
    case 'matchHistory': {
      const { page, status, asOf } = p
      if (!(status === 0 || status === 1 || status === 2 || status === 3)) return
      if (typeof page !== 'number' || !Number.isSafeInteger(page) || page < 0) return
      if (asOf !== undefined && (typeof asOf !== 'number' || !Number.isSafeInteger(asOf) || asOf < 0)) return
      return archive({ kind: 'history', page, status, asOf, size: matchPageSize })
    }
    case 'joinPushStatus':
      // Only the fingerprint goes to the database. Never use an endpoint
      // from a request as proof of access to a saved device.
      return { op, device: joinPushDevice(player.owner, player.session, p).device, publicKey }
    case 'roomDefaults':
    case 'puzzleDrafts': return { op }
    case 'puzzleDraft':
      if (identifier(p.draft)) return { op, draft: p.draft }
      return
    case 'puzzles': return { op, omit: privatePuzzleFields }
    case 'communityPuzzles':
      if (p.before === undefined || (typeof p.before === 'string' && isCommunityPuzzle(p.before)))
        return { op, before: p.before, limit: communityPageSize, omit: privatePuzzleFields }
      return
    case 'communityPuzzle':
      if (!identifier(p.puzzle) || !isCommunityPuzzle(p.puzzle)) return
      // A pinned attempt takes precedence over an obsolete link key.
      return { op, puzzle: p.puzzle, key: p.puzzleKey === undefined || identifier(p.puzzleKey) ? p.puzzleKey : '',
        now: Date.now(), omit: privatePuzzleFields }
    case 'puzzleStats':
      if (Array.isArray(p.puzzles) && p.puzzles.length <= puzzleStatsLimit && p.puzzles.every(identifier))
        return { op, puzzles: p.puzzles }
      return
    case 'puzzleComments':
      if (!identifier(p.puzzle)) return
      // Discussion availability takes precedence over pagination validation.
      const before = p.before === undefined ? undefined : typeof p.before === 'number' && Number.isSafeInteger(p.before) ? p.before : 0
      return { op, puzzle: p.puzzle, before }
  }
}

// Never return unprojected setup or hidden inventory to a browsing client.
// Apply the same authored clues and legacy solution rules as the engine.
export async function read(player: SocketIdentity, op: Read, p: Fields, publicKey: string): Promise<ReadResult> {
  // Text searches depend on the localized card and story catalog.
  if (op === 'matchHistory' && p.query !== '') return { status: 'unsupported' }
  let fields: ReturnType<typeof request>
  let rejection: string | undefined
  try { fields = request(player, op, p, publicKey) }
  catch (error) {
    if (!(error instanceof Invalid)) throw error
    rejection = error.message
  }
  const raw = await query({ player, responseId: p.id, ...(fields ?? { op: 'invalid' }) })
  // Only a fully projected socket reply carries the wire marker. Status
  // objects and engine-dependent reads still need the worker.
  if (raw.charCodeAt(0) === 1) return { status: 'wire', raw: raw.slice(1) }
  const reply: Result = JSON.parse(raw)
  if (reply.status === 'invalid' && rejection) return { status: 'invalid', reason: rejection }
  if (reply.status === 'draft') {
    if (op !== 'puzzleDraft') throw Error('Unexpected draft')
    return { status: 'ok', value: { ...reply.value, puzzle: migrateSolution(reply.value.puzzle, true) } }
  }
  if (reply.status !== 'listing') return reply
  const items = reply.items.map(row => {
    const summary = puzzleSummary(row.position, row.alternatives)
    return row.edition ? { ...summary, id: row.edition, author: row.author, public: row.public } : summary
  })
  if (op === 'puzzles') items.sort((a, b) => a.difficulty - b.difficulty)
  return { status: 'ok', value: op === 'communityPuzzle' ? items[0] : items }
}

type Mutation = 'postPuzzleComment' | 'deletePuzzleComment' | 'deletePuzzleDraft' | 'opponentSteps'
export function writes(op: Operation): op is Mutation {
  return op === 'postPuzzleComment' || op === 'deletePuzzleComment' || op === 'deletePuzzleDraft' || op === 'opponentSteps'
}
type Receipt = { id: string; hash: string; recovering: boolean; channel: string; publisher: number }
type WriteResult =
  | { status: 'missingtable' | 'expiredopen' | 'expiredhidden' | 'expiredreplay' }
  | { status: 'invalid'; reason: string }
  | { status: 'committed' | 'replayed' | 'conflict' | 'missing' | 'session' | 'disconnected' | 'error' | 'unsupported' }

// Preserve receipt and revocation precedence even for malformed fields.
// Unpaired UTF-16 surrogates cannot be represented in Rust strings. Treat
// them like other invalid message text without crossing the pipe.
function mutation(op: Mutation, p: Fields, publisher: number) {
  const validName = p.name === undefined || plain(p.name, 24)
  if (op === 'opponentSteps') return { op, pace: {
    table: validName && identifier(p.match) ? p.match : undefined,
    enabled: typeof p.enabled === 'boolean' ? p.enabled : undefined, publisher, legacy: legacyAdaptiveLevel,
  } }
  if (op === 'deletePuzzleDraft') {
    // Check the revision only after locking the owned draft. An unknown
    // draft should never reveal whether the supplied revision was current.
    return { op, draft: validName && identifier(p.draft) ? p.draft : undefined,
      revision: Number.isSafeInteger(p.revision) ? p.revision : undefined }
  }
  if (!validName) return { op: 'changeComment', change: { action: 'invalid' } }
  const puzzle = identifier(p.puzzle) ? p.puzzle : undefined
  if (op === 'deletePuzzleComment')
    return { op: 'changeComment', change: { action: 'delete', puzzle, n: Number.isSafeInteger(p.n) ? p.n : undefined } }
  const text = typeof p.text === 'string' ? p.text.trim() : undefined
  return { op: 'changeComment', change: { action: 'post', puzzle,
    text: text && (text.length > puzzleCommentLimit || /\p{Cs}/u.test(text)) ? '' : text } }
}

export async function write(player: SocketIdentity, op: Mutation, p: Fields, receipt: Receipt,
  active: () => boolean) {
  const reply: WriteResult = JSON.parse(await query({ player, receipt, ...mutation(op, p, receipt.publisher) }, active))
  // Unsupported settings before BEGIN or a confirmed compatibility rollback
  // can fall back. Never retry after losing a COMMIT acknowledgement.
  if (reply.status === 'unsupported') return
  if (reply.status === 'error') {
    annotateCommand({ write_result: 'unknown' })
    throw Error('Database write failed')
  }
  if (reply.status === 'committed' || reply.status === 'replayed') {
    annotateCommand({ write_result: reply.status })
    return reply.status
  }
  annotateCommand({ write_result: 'rolled_back' })
  if (reply.status === 'session') return reply.status
  if (reply.status === 'invalid') throw new Invalid(reply.reason)
  check(reply.status !== 'missingtable', 'Table unavailable', 'table_unavailable')
  check(reply.status !== 'expiredhidden', 'Table unavailable', 'expired')
  check(reply.status !== 'expiredopen', matchErrors.expired, 'expired')
  check(reply.status !== 'expiredreplay', 'The recording expired. The result is still in Match history.', 'expired')
  check(reply.status !== 'conflict', 'Request ID already used', 'receipt_conflict')
  check(reply.status !== 'missing', missingReceipt, 'missing_receipt')
  check(reply.status !== 'disconnected', 'Seat disconnected', 'session')
  throw Error('Unexpected write result')
}
