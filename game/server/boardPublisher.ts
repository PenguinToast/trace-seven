import type { Client } from 'pg'
import type { WebSocket } from 'ws'
import { guestExpired, replayExpired, type Brief, type Perspective, type Snapshot } from '../protocol.ts'
import type { Side } from '../types.ts'
import { adminSnapshot } from './adminPlayback.ts'
import type { accounts } from './auth.ts'
import { chatLines, spectatorChatEnabled } from './chat.ts'
import type { Change } from './clusterEvents.ts'
import type { PlayerConnection } from './commands.ts'
import type { MatchStore } from './matchStore.ts'
import { isSolo, savedScorecards, seat, snapshot, type Head, type Match } from './model.ts'
import { permitsViewing, viewingSnapshot } from './spectator.ts'
import type { spectatorPresence } from './spectatorPresence.ts'
import { send } from './transport.ts'
import { check } from './validation.ts'

type Notice = Pick<Change, 'seats' | 'privateTo' | 'renamed' | 'rooms' | 'reopened' | 'audienceEvent'>
type PublicationContext = {
  db: Client
  store: MatchStore
  connections: Map<WebSocket, PlayerConnection>
  audience: Awaited<ReturnType<typeof spectatorPresence>>
  authorizedSockets: Awaited<ReturnType<typeof accounts>>['authorizedSockets']
  adminAccess(ws: WebSocket, player: PlayerConnection): Promise<boolean>
  schedule(m: Match, head: Head): void
  queueTotals(id: string): void
  deliveryFailed(error: unknown): void
  repair(run: () => Promise<void>): void
}

export function boardPublisher({
  db, store, connections, audience, authorizedSockets, adminAccess, schedule, queueTotals, deliveryFailed, repair,
}: PublicationContext) {
  function interested(m: Match, privateTo?: string) {
    return [...connections].filter(([, c]) => privateTo ? c.owner === privateTo : c.user
      ? seat(m, c.owner) || c.following?.match === m.id || c.adminWatch?.match === m.id
      : isSolo(m) && seat(m, c.owner))
  }
  // The writer already projected this head. Use it only if all private
  // reads fit in the same statement that confirms its committed row.
  async function localPublication(target: Match, privateTo?: string) {
    const saved = store.publication(target)
    if (!saved || !store.portraits.cached(saved.match)) return
    const candidates = interested(saved.match, privateTo)
    if (candidates.some(([, c]) => c.adminWatch?.match === saved.match.id)) return
    const recipients = await authorizedSockets(candidates.map(([ws]) => ws), db, saved.row)
    if (!recipients) return
    check(!guestExpired(saved.match), 'Table unavailable')
    return { match: saved.match, head: saved.head, recipients }
  }
  async function deliver(m: Match, recipients: Set<WebSocket>, notice: Notice, resync: boolean, projected?: Head) {
    const { reopened, renamed, rooms, audienceEvent } = notice
    let revoked = false
    if (replayExpired(m)) return
    if (m.winner && !savedScorecards(m)) queueTotals(m.id)
    if (recipients.size) {
      const prev = projected ?? await store.head(m)
      const portraits = await store.portraits.get(m)
      const boards = new Map<Perspective, Snapshot>()
      let adminBoard: Snapshot | undefined
      const viewers = audience.names(m.id)
      const chatNumber = spectatorChatEnabled(m) ? m.messages?.at(-1)?.n : undefined
      // Reopening a result can reveal earlier wins or lesson completions
      // omitted from the compact lobby. Refresh once per affected seat.
      const progress = reopened ? new Map<Side, Brief[]>() : undefined
      for (const ws of recipients) {
        const c = connections.get(ws)
        if (!c) continue
        const s = seat(m, c.owner)
        if (s) {
          if (progress && !progress.has(s)) progress.set(s, await store.archive.lobbyGames(c.owner, !c.user))
          const board = snapshot(m, s, prev, store.botErrors.get(m.id), viewers)
          board.portraits = portraits
          send(ws, { snapshot: board, games: progress?.get(s) })
          if (audienceEvent) send(ws, { spectatorEvent: audienceEvent })
        }
        const watch = c.adminWatch
        if (watch?.match === m.id && (resync || renamed || watch.revision !== m.revision) && await adminAccess(ws, c)) {
          if (prev.frame.omni) {
            adminBoard ??= adminSnapshot(m, prev)
            send(ws, { adminBoard })
            watch.revision = m.revision
          } else {
            delete c.adminWatch
            send(ws, { adminClosed: m.id })
          }
        }
        if (c.following?.match !== m.id) continue
        if (!permitsViewing(m, c.following) || !prev.frame.spectator || s) {
          delete c.following
          revoked = true
          send(ws, { viewingClosed: m.id })
          continue
        }
        if (audienceEvent && spectatorChatEnabled(m) && c.user !== audienceEvent.name)
          send(ws, { spectatorEvent: audienceEvent })
        // A viewing policy change refreshes the directory and may remove
        // the perspective switcher without advancing the board.
        if (resync || rooms || renamed || c.following.revision !== m.revision || c.following.chatNumber !== chatNumber) {
          const { perspective } = c.following
          if (!boards.has(perspective)) boards.set(perspective, viewingSnapshot(m, prev, c.following))
          const board = boards.get(perspective)!
          board.portraits = portraits
          send(ws, { snapshot: board.allowSpectatorChat ? { ...board, chat: chatLines(m, c.owner) } : board })
          c.following.revision = m.revision
          c.following.chatNumber = chatNumber
        }
      }
      if (!m.winner) schedule(m, prev)
    }
    if (m.winner) store.release(m.id)
    return revoked
  }

  async function publish(target: string | Match, notice: Notice, resync = false) {
    const { privateTo, reopened } = notice
    const local = typeof target === 'string' || reopened ? undefined : await localPublication(target, privateTo)
    const revoked = local
      ? await deliver(local.match, local.recipients, notice, resync, local.head)
      : await store.read(async () => {
        const m = await store.get('matches', typeof target === 'string' ? target : target.id)
        if (replayExpired(m)) return
        const recipients = await authorizedSockets(interested(m, privateTo).map(([ws]) => ws), db)
        return deliver(m, recipients, notice, resync)
      })
    // A partial delivery may already have removed a revoked subscription.
    if (revoked || resync) await audience.update(connections.values())
  }

  return async (target: string | Match, notice: Notice = {}) => {
    const id = typeof target === 'string' ? target : target.id
    const { privateTo, seats, reopened } = notice
    // Routing hints only skip work on other replicas. Actual recipients
    // and permissions always come from the checked snapshot above.
    const affected = (c: PlayerConnection) => privateTo ? c.owner === privateTo :
      (typeof target === 'string' ? seats?.includes(c.owner) : seat(target, c.owner)) ||
      c.following?.match === id || c.adminWatch?.match === id
    if (seats && ![...connections.values()].some(affected)) return
    try {
      await publish(target, notice)
    } catch (error) {
      deliveryFailed(error)
      // Let the command return its receipt. Refresh the latest board without
      // replaying an event or trusting the failed publication's permissions.
      repair(async () => {
        try {
          await publish(id, { privateTo, reopened }, true)
        } catch (retryError) {
          deliveryFailed(retryError)
          for (const [ws, c] of connections) if (affected(c)) ws.close(1012, 'Refresh the saved board')
        }
      })
    }
  }
}
