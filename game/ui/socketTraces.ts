import type { Brief, Snapshot } from '../protocol.ts'
import { validOpaqueId } from '../types.ts'

type Channel = Pick<WebSocket, 'readyState' | 'bufferedAmount' | 'send'>
type Route = { op: 'watch' | 'spectate' | 'adminSpectate'; match: string }
type Seen = { match: string; revision: number; hidden: boolean; leaving?: true }

// One instance per connection effect. Retain the prior signed ID only for
// the next hello on this origin, including retries before a greeting arrives.
export function socketTraces(pending: () => number, hidden = () => document.hidden, now = () => performance.now()) {
  let live: { ws: Channel; id: string; paused: boolean } | undefined
  let loss: { previous: string; at: number; pending: number; hidden: boolean } | undefined
  let recovery: (Route & { at: number }) | undefined
  let active: Route | undefined
  let candidate: Brief | undefined
  let seen: Seen | undefined
  let leaving = false
  const elapsed = (at: number) => Math.max(0, Math.floor(now() - at))

  function send(boardSeen: (Seen & { elapsedMs?: number; pending?: number }) | null) {
    const ws = live?.ws
    if (!ws || live?.paused || ws.readyState !== 1 || ws.bufferedAmount >= 4096) return false
    try {
      ws.send(JSON.stringify({ boardSeen }))
      return true
    } catch {
      // Best effort only. Never queue a report or fail a watch over it.
      return false
    }
  }

  function publish(match: string, revision: number) {
    const next: Seen = { match, revision, hidden: hidden() }
    if (leaving) next.leaving = true
    if (seen && seen.revision === revision && seen.hidden === next.hidden && seen.leaving === next.leaving) return
    const timing = recovery && { elapsedMs: elapsed(recovery.at), pending: pending() }
    if (send({ ...next, ...timing })) {
      seen = next
      recovery = undefined
    }
  }

  function clear() {
    if (seen) send(null)
    active = candidate = seen = undefined
    if (live) recovery = undefined
  }

  function accept(ws: Channel, board: Snapshot, opening?: Route) {
    if (live?.ws !== ws || live.paused || !active || !board?.view ||
        (opening ? active !== opening : !candidate)) return
    const op = board.admin ? 'adminSpectate' : board.spectator ? 'spectate' : 'watch'
    const brief = board.brief
    if (op !== active.op || !validOpaqueId(brief?.id) || brief.id.length !== 24 || brief.id !== active.match ||
        !Number.isSafeInteger(brief.revision) || brief.revision < (candidate?.revision ?? 0)) return
    candidate = brief
    // The admin screen accepts its own feed directly in the callback.
    if (op === 'adminSpectate') publish(brief.id, brief.revision)
  }

  return {
    hello() {
      const resumeSocket = loss && {
        previous: loss.previous, elapsedMs: elapsed(loss.at), pending: loss.pending, hidden: loss.hidden,
      }
      return { socketTraces: true, resumeSocket }
    },
    connected(ws: Channel, greeting: { socketTraces?: boolean; connectionId?: string }) {
      const id = greeting.connectionId
      live = greeting.socketTraces === true && typeof id === 'string' && id ? { ws, id, paused: false } : undefined
      if (!live) recovery = undefined
      candidate = seen = loss = undefined
    },
    pause(ws: Channel) {
      if (live?.ws === ws) live.paused = true
    },
    disconnected(ws: Channel) {
      if (live?.ws !== ws) return
      const at = now()
      loss = { previous: live.id, at, pending: pending(), hidden: hidden() }
      // A replacement can authenticate and then drop before watch returns.
      // Link each socket to its immediate predecessor, but measure the
      // table's whole interruption through to the first accepted board.
      recovery ??= active && { ...active, at }
      live = candidate = seen = undefined
    },
    follow(op: Route['op'], match: string) {
      if (active) clear()
      if (recovery && (recovery.op !== op || recovery.match !== match)) recovery = undefined
      const route = active = { op, match }
      return {
        opened(ws: Channel, board: Snapshot) { accept(ws, board, route) },
        stop() { if (active === route) clear() },
      }
    },
    closed(op: Route['op'], match: string) {
      if (active?.op === op && active.match === match) clear()
    },
    pushed(ws: Channel, board: Snapshot) { accept(ws, board) },
    committed(boards: Record<string, Snapshot>, observed?: Snapshot) {
      // Retained boards and stale snapshots rejected by receiveBoard must
      // never count as delivery. The accepted view keeps its fresh brief.
      if (!candidate || !active || active.op === 'adminSpectate') return
      const current = active.op === 'watch' ? boards[active.match] : observed
      if (current?.brief === candidate) publish(candidate.id, candidate.revision)
    },
    visibility() { if (seen) publish(seen.match, seen.revision) },
    page(event: PageTransitionEvent) {
      // pagehide can precede navigation, tab closure or the back/forward
      // cache. Undo it when the same document returns from that cache.
      leaving = event.type === 'pagehide'
      if (seen) publish(seen.match, seen.revision)
    },
  }
}
