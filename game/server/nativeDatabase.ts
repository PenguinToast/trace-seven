import { communityPageSize, isCommunityPuzzle, type PuzzleDraft } from '../puzzles/author.ts'
import { puzzleCommentLimit, puzzleStatsLimit } from '../puzzles/social.ts'
import type { Puzzle } from '../puzzles/types.ts'
import type { Operation } from './commands.ts'
import { joinPushDevice } from './joinPush.ts'
import { query } from './nativeTransport.ts'
import { privatePuzzleFields, puzzleSummary } from './puzzleCatalog.ts'
import { migrateSolution } from './puzzleSolution.ts'
import type { SocketIdentity } from './session.ts'
import { annotateCommand } from './tracing.ts'
import { check, identifier, Invalid, missingReceipt, plain, type Fields } from './validation.ts'

type ReadResult =
  | { status: 'ok'; value: unknown }
  | { status: 'session' | 'error' | 'unsupported' }
  | { status: 'invalid'; reason: string }

type Position = { position: Puzzle; alternatives: number | null; edition?: string; author?: string; public: boolean }
type Result = ReadResult | { status: 'listing'; items: Position[] } | { status: 'draft'; value: PuzzleDraft }

const operations = [
  'roomDefaults', 'joinPushStatus', 'puzzleDrafts', 'puzzleDraft', 'puzzles',
  'communityPuzzles', 'communityPuzzle', 'puzzleStats', 'puzzleComments',
] as const satisfies readonly Operation[]
type Read = (typeof operations)[number]
export function supports(op: Operation): op is Read {
  return operations.some(value => value === op)
}

// Send only bounded protocol fields. The worker's authenticated player is
// separate from client input, including any forged owner or session fields.
// An invalid read still checks revocation before returning a validation error.
function request(player: SocketIdentity, op: Read, p: Fields, publicKey: string) {
  if (p.name !== undefined && !plain(p.name, 24)) return
  switch (op) {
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
  let fields: ReturnType<typeof request>
  let rejection: string | undefined
  try { fields = request(player, op, p, publicKey) }
  catch (error) {
    if (!(error instanceof Invalid)) throw error
    rejection = error.message
  }
  const reply: Result = JSON.parse(await query({ player, ...(fields ?? { op: 'invalid' }) }))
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

type CommentOperation = 'postPuzzleComment' | 'deletePuzzleComment'
type Receipt = { id: string; hash: string; recovering: boolean; channel: string }
type WriteResult =
  | { status: 'invalid'; reason: string }
  | { status: 'committed' | 'replayed' | 'conflict' | 'missing' | 'session' | 'disconnected' | 'error' | 'unsupported' }

// Preserve receipt and revocation precedence even for malformed fields.
// Unpaired UTF-16 surrogates cannot be represented in Rust strings. Treat
// them like other invalid message text without crossing the pipe.
function commentChange(op: CommentOperation, p: Fields) {
  if (p.name !== undefined && !plain(p.name, 24)) return { action: 'invalid' }
  const puzzle = identifier(p.puzzle) ? p.puzzle : undefined
  if (op === 'deletePuzzleComment')
    return { action: 'delete', puzzle, n: Number.isSafeInteger(p.n) ? p.n : undefined }
  const text = typeof p.text === 'string' ? p.text.trim() : undefined
  return { action: 'post', puzzle, text: text && (text.length > puzzleCommentLimit || /\p{Cs}/u.test(text)) ? '' : text }
}

export async function comment(player: SocketIdentity, op: CommentOperation, p: Fields, receipt: Receipt,
  active: () => boolean) {
  const reply: WriteResult = JSON.parse(await query({ player, op: 'changeComment', receipt, change: commentChange(op, p) }, active))
  // Only an unsupported DSN before BEGIN can fall back. Never retry on the
  // gameplay session after losing a COMMIT acknowledgement.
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
  check(reply.status !== 'conflict', 'Request ID already used', 'receipt_conflict')
  check(reply.status !== 'missing', missingReceipt, 'missing_receipt')
  check(reply.status !== 'disconnected', 'Seat disconnected', 'session')
  throw Error('Unexpected comment result')
}
