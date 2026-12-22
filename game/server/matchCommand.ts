// The store has already locked the match and authenticated the seat. Keep
// client fields separate from persisted facts and never send private decks,
// IDs, arbitrary keys or unbounded data into the rules adapter.
import { native } from '../engine/native.ts'
import { rival } from '../protocol.ts'
import type { Side } from '../types.ts'
import type { Match } from './model.ts'
import { check, Invalid, missingReceipt, type Fields, type Rejection } from './validation.ts'

const errors = {
  stale: ['The board changed. Select the action again.', 'stale_board'],
  finished: ['The match is over', 'match_over'],
  missing: [missingReceipt, 'missing_receipt'],
  unfinished: ['Complete the match first'],
  pending: ['Resolve the pending rewind first'],
  invalid: ['Invalid request'],
  changed: ['The offer changed. Check the result again.'],
  duplicate: ['You already agreed.'],
  puzzle: ['Restart this puzzle on its current board.'],
  sides: ['Both players must agree on sides for the rematch.'],
  alreadyShared: ['This replay view was already shared.'],
  withdrawn: ['That offer is no longer pending.'],
} satisfies Record<string, [string, Rejection?]>
type Block = keyof typeof errors
type Decision = { kind: 'decide'; reserve: number | null; reopen: boolean; recheck: boolean }
type Response =
  | { kind: 'solo' | 'dismissRematch' }
  | { kind: 'rematch'; votes: Side[]; swap: boolean }
  | { kind: 'share'; shares: Side[]; granted?: Side | null }
type Request = 'share' | 'rematch' | 'swapRematch' | 'dismissOffer'
type Reply<T> = { Ok: T } | { Err: Block }

function reject(reason: Block): never {
  const [message, code] = errors[reason]
  throw new Invalid(message, code)
}
function unwrap<T>(reply: Reply<T>) {
  return 'Ok' in reply ? reply.Ok : reject(reply.Err)
}
function position(n: unknown) {
  if (typeof n === 'number' && Number.isSafeInteger(n) && n >= 0) return n
}
function board(m: Match, p: Fields) {
  return {
    branch: m.branch, revision: m.revision, requestedBranch: position(p.branch), requestedRevision: position(p.revision),
    multiplayer: !!m.room, finished: !!m.winner, puzzle: !!m.puzzle,
  }
}

export function checkBoard(m: Match, p: Fields, allowAdvance = false) {
  const revision = position(p.revision)
  if (m.branch !== p.branch || revision === undefined ||
    (revision !== m.revision && !(allowAdvance && revision < m.revision))) reject('stale')
}

// The database quota checks take place after the eligibility checks and
// before issuing any response. A proposal leaves room for both acceptance
// and one playable decision. Rejection never consumes a new seat.
export function authorizeDecision(m: Match, op: 'move' | 'rewind' | 'answer', p: Fields): Decision {
  const action = op === 'move' && (p.key === 'concede' || p.key === 'undo') ? p.key : op
  if (native) return unwrap(native<Reply<Decision>>('command', {
    op: action, board: board(m, p), approve: p.agree === true,
  }))
  checkBoard(m, p, action === 'concede')
  if (!m.winner)
    return { kind: 'decide', reserve: action === 'concede' || op === 'answer' ? null : 0, recheck: false, reopen: false }
  if (op === 'move' && !(m.puzzle && action === 'undo')) reject('finished')
  const recheck = op !== 'answer' || p.agree === true
  const proposing = op === 'rewind' && !!m.room
  return { kind: 'decide', reserve: recheck ? proposing ? 2 : 1 : null, recheck, reopen: recheck && !proposing }
}

function response(m: Match, op: Request, actor: Side, p: Fields, reconnect: boolean): Response {
  const offer = p.offer === 'share' || p.offer === 'rematch' || p.offer === 'swapRematch' ? p.offer : undefined
  const by = p.by === 'corp' || p.by === 'runner' ? p.by : undefined
  if (native) return unwrap(native<Reply<Response>>('command', {
    op, board: board(m, p),
    result: {
      actor, reconnect, pending: !!m.rewind, offer, by, grant: p.grant === true,
      accept: p.accept === undefined ? undefined : p.accept === true ? 'yes' : p.accept === false ? 'no' : 'invalid',
      shares: m.shares, votes: m.votes, swap: !!m.swapSides, granted: m.grantedView,
    },
  }))
  if ((op === 'rematch' || op === 'swapRematch') && reconnect) {
    if (m.room) reject('missing')
    checkBoard(m, p)
  }
  if (!m.winner) reject('unfinished')
  if (m.room) checkBoard(m, p)
  if (m.rewind) reject('pending')
  const vote = (votes: Side[]) => {
    if (p.accept !== undefined && p.accept !== votes.includes(rival(actor))) reject('changed')
    if (votes.includes(actor)) reject('duplicate')
    return [...votes, actor]
  }
  if (op === 'share') {
    check(m.room)
    const shares = vote(m.shares)
    return { kind: 'share', shares, granted: shares.length === 2 ? undefined : p.grant === true ? actor : m.grantedView }
  }
  if (op === 'dismissOffer') {
    check(m.room && (offer === 'share' || offer === (m.swapSides ? 'swapRematch' : 'rematch')))
    const votes = offer === 'share' ? m.shares : m.votes
    if (offer === 'share' && m.grantedView) reject('alreadyShared')
    if (votes.length !== 1 || votes[0] !== by) reject('withdrawn')
    return offer === 'share' ? { kind: 'share', shares: [] } : { kind: 'dismissRematch' }
  }
  if (m.puzzle) reject('puzzle')
  const swap = op === 'swapRematch'
  if (!m.room) {
    check(!swap)
    return { kind: 'solo' }
  }
  if (m.votes.length && swap !== !!m.swapSides) reject('sides')
  return { kind: 'rematch', votes: vote(m.votes), swap }
}

export function respondToResult(m: Match, op: Request, actor: Side, p: Fields, connectionId?: string) {
  const result = response(m, op, actor, p, p.connectionId !== undefined && p.connectionId !== connectionId)
  switch (result.kind) {
    case 'solo': break
    case 'rematch':
      m.votes = result.votes
      m.swapSides = result.swap
      break
    case 'share':
      m.shares = result.shares
      if (result.granted) m.grantedView = result.granted
      else delete m.grantedView
      break
    case 'dismissRematch':
      m.votes = []
      delete m.swapSides
  }
  return result.kind
}
