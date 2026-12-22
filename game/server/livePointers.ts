import type { GameSocket } from './channel.ts'
import type { BoardPointer, PointerTarget } from '../protocol.ts'
import type { Side, View } from '../types.ts'
import type { PlayerConnection } from './commands.ts'
import type { Head, Match } from './model.ts'
import { identifier, isRecord, type Fields } from './validation.ts'

function locations(v: View) {
  const ids = new Set(v.rig.map(card => 'card:' + card.uid))
  for (const site of v.servers) {
    ids.add('server:' + site.id)
    for (const card of [...site.root, ...site.ice]) ids.add('card:' + card.uid)
  }
  return ids
}

// Keep only the public installation handles. A facedown card has a
// public position but its printing, hosted cards and controls can be private.
export function pointerBoard(m: Match, { frame }: Head) {
  if (!m.room || !m.livePointers || m.winner || m.openExpired) return
  const ids = locations(frame.runner)
  for (const view of [frame.corp, frame.spectator]) {
    if (!view) continue // Rooms with no spectators omit the public recording.
    const visible = locations(view)
    for (const id of ids) if (!visible.has(id)) ids.delete(id)
  }
  return { match: m.id, revision: m.revision, ids, expires: m.openExpiresAt ?? Infinity }
}

type Board = NonNullable<ReturnType<typeof pointerBoard>>
type Grant = { board: Board; side?: Side }
const boards = new WeakMap<PlayerConnection, Map<string, Grant>>()
const watching = new WeakMap<PlayerConnection, string>()

// Only checked live deliveries grant access. Keep the active board and
// a few recent ones for the interval between delivery and mounting a tab.
export function grantPointers(c: PlayerConnection, board: Board | undefined, side?: Side) {
  if (!board) return
  let recent = boards.get(c)
  if (!recent) boards.set(c, recent = new Map())
  recent.delete(board.match)
  recent.set(board.match, { board, side })
  if (recent.size > 4) {
    for (const id of recent.keys()) if (id !== watching.get(c)) {
      recent.delete(id)
      break
    }
  }
}

const percent = (n: unknown): n is number =>
  typeof n === 'number' && Number.isInteger(n) && n >= 0 && n <= 100

function readTarget(value: unknown, ids: Set<string>): PointerTarget | null | undefined {
  if (value === null) return null
  if (!isRecord(value)) return
  const { kind, id, x, y } = value
  if ((kind === 'card' || kind === 'server') && typeof id === 'string' &&
      ids.has(kind + ':' + id) && percent(x) && percent(y)) return { kind, id, x, y }
}

// Command policy and telemetry also load the board helpers in Node. Only
// the running server needs the WebSocket transport supplied by Bun.
type PointerTransport = Pick<typeof import('./transport.ts'), 'budget' | 'sendEncoded' | 'socketActive'>

export function pointerRelay(connections: Map<GameSocket, PlayerConnection>, { budget, sendEncoded, socketActive }: PointerTransport) {
  const limit = budget(20, 12)
  return {
    // Fail closed between a committed policy/board change and its checked
    // publication, including revocations and remote replica notifications.
    invalidate(match: string) {
      for (const c of connections.values()) boards.get(c)?.delete(match)
    },
    receive(ws: GameSocket, frame: Fields) {
      const c = connections.get(ws)
      if (!c?.user || !socketActive(ws)) return
      if ('pointerWatch' in frame) {
        if (identifier(frame.pointerWatch)) watching.set(c, frame.pointerWatch)
        else watching.delete(c)
        return
      }
      const match = watching.get(c)
      const p = frame.pointer
      if (!match || !isRecord(p) || match !== p.match) return
      const grant = boards.get(c)?.get(match)
      if (!grant?.side || grant.board.revision !== p.revision || grant.board.expires <= Date.now() ||
          !limit(c.owner)) return
      const target = readTarget(p.target, grant.board.ids)
      if (target === undefined) return
      const pointer: BoardPointer = { match, revision: grant.board.revision, side: grant.side, target }
      const raw = JSON.stringify({ pointer }), size = Buffer.byteLength(raw)
      for (const [reader, recipient] of connections) {
        if (recipient.owner === c.owner || watching.get(recipient) !== match) continue
        const to = boards.get(recipient)?.get(match)
        if (!to || to.board.revision !== pointer.revision || to.board.expires <= Date.now()) continue
        if (!to.side && recipient.following?.match !== match) continue
        sendEncoded(reader, raw, size, true)
      }
    },
  }
}
