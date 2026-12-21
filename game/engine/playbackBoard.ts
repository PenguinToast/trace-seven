import { winLabels } from '../outcomes.ts'
import type { Face, Player, View } from '../types.ts'
import { playbackFields, type Board } from './playbackDelta.ts'

function memoize<T extends object, U extends object>(read: (input: T) => U) {
  const cache = new WeakMap<T, U>()
  return (input: T) => {
    let result = cache.get(input)
    if (!result) cache.set(input, result = read(input))
    return result
  }
}

// Keep one field allowlist for live views, downloads and compact archives.
function projection(reuse: typeof memoize) {
  const card: (input: Face) => Face = reuse(({ selected, overadvanceBenefit, hosted, ...face }: Face): Face =>
    hosted ? { ...face, hosted: cards(hosted) } : face)
  const cards = reuse((input: Face[]) => input.map(card))
  const player = reuse(({ identityAbility, identity, hand, discard, scored, other, ...state }: Player) =>
    ({ ...state, identity: card(identity), hand: cards(hand), discard: cards(discard),
      scored: cards(scored), other: cards(other) }))
  const site = reuse(({ root, ice, ...rest }: View['servers'][number]) =>
    ({ ...rest, root: cards(root), ice: cards(ice) }))
  const servers = reuse((input: View['servers']) => input.map(site))
  return (view: View) => {
    const board: Board = {}
    for (const key of playbackFields) if (view[key] !== undefined) board[key] = view[key]
    board.corp = player(view.corp)
    board.runner = player(view.runner)
    board.rig = cards(view.rig)
    board.servers = servers(view.servers)
    if (view.focus) board.focus = card(view.focus)
    if (view.winCondition && view.reason === winLabels[view.winCondition]) delete board.reason
    return board as Pick<View, typeof playbackFields[number]>
  }
}

// Live views can change in place. Log redaction also edits the output.
export const playbackBoard = projection(read => read)

// One immutable, already verified recording from one viewer's perspective.
export function archiveBoards() {
  return { project: projection(memoize), size: expandedSize() }
}

// Charge the full UTF-8 size of every restored board. Decompose the root,
// players and rolling arrays so that unchanged cards, events and captions
// need only one native JSON encoding across many successive positions.
function expandedSize() {
  const sizes = new WeakMap<object, number>()
  const strings = new Map<string, number>()
  const utf8 = new TextEncoder()
  const bytes = (value: unknown) => utf8.encode(JSON.stringify(value)).byteLength
  function quoted(s: string) {
    const cached = strings.get(s)
    if (cached !== undefined) return cached
    const n = bytes(s)
    if (strings.size < 4096 && s.length < 256) strings.set(s, n)
    return n
  }

  function size(value: unknown, player = false): number {
    if (value === undefined || value === null) return 4
    if (typeof value === 'string') return quoted(value)
    if (typeof value === 'boolean') return value ? 4 : 5
    if (typeof value === 'number') return Number.isFinite(value) ? String(value).length : 4
    if (typeof value !== 'object') throw Error('Expected archive JSON')
    const cached = sizes.get(value)
    if (cached !== undefined) return cached
    let total: number
    if (Array.isArray(value)) {
      total = 2 + Math.max(0, value.length - 1)
      for (const item of value) total += size(item)
    } else {
      total = player ? fields(value as Board, false) : bytes(value)
    }
    sizes.set(value, total)
    return total
  }

  function fields(board: Board, root: boolean) {
    // restorePlayback supplies actions even when the tape omits them.
    let total = root ? '{"actions":[]}'.length : 2
    for (const key of Object.keys(board)) {
      const value = board[key]
      if (value === undefined || (root && key === 'actions')) continue
      if (total > 2) total++
      total += quoted(key) + 1 + size(value, root && (key === 'corp' || key === 'runner'))
    }
    return total
  }

  return (board: Board) => fields(board, true)
}
