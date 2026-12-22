import type { GameSocket } from './channel.ts'
import type { Client } from 'pg'
import { guestExpired, openExpired, replayExpired, type Brief, type Perspective, type Snapshot } from '../protocol.ts'
import type { Side } from '../types.ts'
import { adminSnapshot } from './adminPlayback.ts'
import { isAdmin } from './adminRole.ts'
import type { accounts, CheckedSockets } from './auth.ts'
import { chatLines, spectatorChatEnabled } from './chat.ts'
import type { Change } from './clusterEvents.ts'
import type { PlayerConnection } from './commands.ts'
import { grantPointers, pointerBoard } from './livePointers.ts'
import type { MatchStore } from './matchStore.ts'
import { isSolo, reopenDeadline, savedScorecards, seat, snapshot, type Head, type Match } from './model.ts'
import { permitsViewing, viewingSnapshot } from './spectator.ts'
import type { spectatorPresence } from './spectatorPresence.ts'
import { send, sendEncoded } from './transport.ts'
import { check } from './validation.ts'

type Notice = Pick<Change, 'seats' | 'privateTo' | 'renamed' | 'rooms' | 'reopened' | 'audienceEvent'>
type PublicationContext = {
  db: Client
  store: MatchStore
  connections: Map<GameSocket, PlayerConnection>
  audience: Awaited<ReturnType<typeof spectatorPresence>>
  checkSockets: Awaited<ReturnType<typeof accounts>>['checkSockets']
  schedule(m: Match, head: Head): void
  queueTotals(id: string): void
  queueCompaction(id: string, at: number): void
  deliveryFailed(error: unknown): void
  repair(run: () => Promise<void>): void
}

type Board = {
  head: Head
  portraits?: Snapshot['portraits']
  progress?: Map<Side, Brief[]>
  admins?: Map<string, boolean>
}

type Publication = { match: Match; readers: CheckedSockets; board?: Board }
type Delivery = Pick<Notice, 'rooms' | 'audienceEvent'> & { refresh: boolean; viewers?: string[]; botError?: string }

function adminWatch(c: PlayerConnection, m: Match, refresh: boolean) {
  const watch = c.adminWatch
  if (watch?.match === m.id && (refresh || watch.revision !== m.revision)) return watch
}

// Both paths have completed their snapshot before any sends or changes to
// subscriptions. Each seat's private payload is shared only by its own tabs.
function deliver(m: Match, board: Board, recipients: Map<GameSocket, PlayerConnection>, delivery: Delivery) {
  const { head: prev, portraits, progress, admins } = board
  const { refresh, viewers, botError, rooms, audienceEvent } = delivery
  const seats = new Map<Side, { raw: string; size: number }>()
  for (const c of recipients.values()) {
    const s = seat(m, c.owner)
    if (!s || seats.has(s)) continue
    const view = snapshot(m, s, prev, botError, viewers)
    view.portraits = portraits
    const raw = JSON.stringify({ snapshot: view, games: progress?.get(s) })
    seats.set(s, { raw, size: Buffer.byteLength(raw) })
  }
  const perspectives = new Map<Perspective, Snapshot>()
  const chatNumber = spectatorChatEnabled(m) ? m.messages?.at(-1)?.n : undefined
  let adminBoard: Snapshot | undefined
  let revoked = false
  const pointers = pointerBoard(m, prev)
  for (const [ws, c] of recipients) {
    const s = seat(m, c.owner)
    if (s) {
      grantPointers(c, pointers, s)
      const payload = seats.get(s)!
      sendEncoded(ws, payload.raw, payload.size)
      if (audienceEvent) send(ws, { spectatorEvent: audienceEvent })
    }
    const watch = adminWatch(c, m, refresh)
    if (watch) {
      if (!c.user || !admins?.get(c.owner)) {
        delete c.adminWatch
        send(ws, { role: 'player' })
      } else if (prev.frame.omni) {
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
    grantPointers(c, pointers)
    if (audienceEvent && spectatorChatEnabled(m) && c.user !== audienceEvent.name)
      send(ws, { spectatorEvent: audienceEvent })
    // A viewing policy change refreshes the directory and may remove
    // the perspective switcher without advancing the board.
    if (refresh || rooms || c.following.revision !== m.revision || c.following.chatNumber !== chatNumber) {
      const { perspective } = c.following
      if (!perspectives.has(perspective)) perspectives.set(perspective, viewingSnapshot(m, prev, c.following))
      const view = perspectives.get(perspective)!
      view.portraits = portraits
      send(ws, { snapshot: view.allowSpectatorChat ? { ...view, chat: chatLines(m, c.owner) } : view })
      c.following.revision = m.revision
      c.following.chatNumber = chatNumber
    }
  }
  return revoked
}

export function boardPublisher({
  db, store, connections, audience, checkSockets, schedule, queueTotals, queueCompaction, deliveryFailed, repair,
}: PublicationContext) {
  function interested(m: Match, privateTo?: string) {
    return [...connections].filter(([, c]) => privateTo ? c.owner === privateTo : c.user
      ? seat(m, c.owner) || c.following?.match === m.id || c.adminWatch?.match === m.id
      : isSolo(m) && seat(m, c.owner))
  }
  // The writer already projected this head. Use it only if all private
  // reads fit in the same statement that confirms its committed row.
  async function localPublication(target: Match, privateTo?: string): Promise<Publication | undefined> {
    const saved = store.publication(target)
    if (!saved) return
    const { portraits, missing } = store.portraits.lookup(saved.match)
    if (missing.length) return
    const candidates = interested(saved.match, privateTo)
    if (candidates.some(([, c]) => c.adminWatch?.match === saved.match.id)) return
    const readers = await checkSockets(candidates.map(([ws]) => ws), db, saved.row)
    if (readers) return { match: saved.match, readers, board: { head: saved.head, portraits } }
  }
  async function readPublication(id: string, notice: Notice, refresh: boolean): Promise<Publication | undefined> {
    const match = await store.get('matches', id)
    if (replayExpired(match)) return
    const readers = await checkSockets(interested(match, notice.privateTo).map(([ws]) => ws), db)
    if (!readers.allowed.size) return { match, readers }
    const head = await store.head(match)
    const portraits = await store.portraits.get(match)
    // Reopening a result can reveal older wins or lesson completions
    // omitted from the compact lobby. Fetch once per seat.
    const progress = notice.reopened ? new Map<Side, Brief[]>() : undefined
    const admins = new Map<string, boolean>()
    for (const ws of readers.allowed) {
      const c = connections.get(ws)
      if (!c) continue
      const side = seat(match, c.owner)
      if (progress && side && !progress.has(side))
        progress.set(side, await store.archive.lobbyGames(c.owner, !c.user))
      if (adminWatch(c, match, refresh) && c.user && !admins.has(c.owner))
        admins.set(c.owner, await isAdmin(db, c.owner))
    }
    return { match, readers, board: { head, portraits, progress, admins } }
  }
  async function publish(target: string | Match, notice: Notice, resync = false) {
    const refresh = resync || !!notice.renamed
    const local = typeof target === 'string' || notice.reopened ? undefined : await localPublication(target, notice.privateTo)
    const id = typeof target === 'string' ? target : target.id
    const publication = local ?? await store.read(() => readPublication(id, notice, refresh))
    let revoked = false
    if (publication && !replayExpired(publication.match)) {
      const { match, readers, board } = publication
      check(!guestExpired(match) && !openExpired(match), 'Table unavailable')
      if (match.winner && !savedScorecards(match)) queueTotals(id)
      if (match.winner && !match.playbackOnly) queueCompaction(id, reopenDeadline(match)!)
      const recipients = new Map<GameSocket, PlayerConnection>()
      for (const ws of readers.active()) {
        const c = connections.get(ws)
        if (c) recipients.set(ws, c)
      }
      if (board && recipients.size) {
        revoked = deliver(match, board, recipients, {
          rooms: notice.rooms, audienceEvent: notice.audienceEvent, refresh,
          viewers: audience.names(id), botError: store.botErrors.get(id),
        })
        if (!match.winner) schedule(match, board.head)
      }
      if (match.winner) store.release(id)
    }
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
