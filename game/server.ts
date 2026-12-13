import type { IncomingMessage } from 'node:http'
import { randomUUID } from 'node:crypto'
import { DatabaseError } from 'pg'
import { lostSession } from './server/primary.ts'
import { annotateCommand, traceStep, traceSync } from './server/tracing.ts'
import { WebSocket } from 'ws'
import { servingRelease } from './server/releases.ts'
import { heistEdition } from './heist/model.ts'
import { version } from './version.ts'
import { InvalidInstall } from './engine.ts'
import { InvalidPick } from './engine/groupPick.ts'
import { InvalidDiscard } from './engine/turnDiscard.ts'
import { InvalidBreak } from './engine/breakers.ts'
import { replayExpired, rival, type Brief, type ReleaseInfo } from './protocol.ts'
import { playSpeed } from './playSpeed.ts'
import type { Side } from './types.ts'
import { playBotTurn, type BotTurn } from './server/botTurn.ts'
import type { DraftSummary } from './puzzles/author.ts'
import { confirmedDraft } from './server/puzzleDrafts.ts'
import { storageUsage } from './server/storageUsage.ts'
import { openReplica, openStorage } from './server/storage.ts'
import { accounts } from './server/auth.ts'
import { isAdmin } from './server/adminRole.ts'
import { adminSnapshot } from './server/adminPlayback.ts'
import { digest } from './server/accounts/credentials.ts'
import { clientNetwork, publicOrigin, publicOrigins } from './server/network.ts'
import { budget, listen, send, sendEncoded } from './server/transport.ts'
import { archiveClient } from './server/archiveClient.ts'
import type { ArchiveOperation } from './server/archiveCommands.ts'
import { drainQueues, scheduleJob, type QueueJob } from './server/queues.ts'
import { createTelemetry, type MeasuredCommand, type CommandOutcome } from './server/telemetry.ts'
import { limits } from './server/limits.ts'
import { submitBugReport } from './server/bugReports.ts'
import { startReportMail } from './server/bugReportMail.ts'
import { bugReportEmailEnabled, sendBugReport } from './server/accounts/email.ts'
import { chatLines, postLobbyChat, readLobbyChat, spectatorChatEnabled } from './server/chat.ts'
import { matchStore } from './server/matchStore.ts'
import { compressReplay } from './server/history.ts'
import { linkChanged } from './server/replayLinks.ts'
import { readReceipt, writeReceipt, sweepTransient } from './server/receipts.ts'
import { sweepReplays } from './server/replayRetention.ts'
import { sweepWaitingRooms } from './server/rooms.ts'
import { saveTotals, type Backfill } from './server/scorecards.ts'
import { clusterEvents } from './server/clusterEvents.ts'
import { commandPolicy, handleCommand, type PlayerConnection } from './server/commands.ts'
import { permitsViewing, viewingSnapshot } from './server/spectator.ts'
import type { ChatEvent, Perspective, Snapshot, SpectatorRoom } from './protocol.ts'
import { opponentDelay } from './server/opponentDelay.ts'
import { allowsSpectatorChat, isSolo, isViewer, publicFullViewing, savedScorecards, seat, seatOwners, roomInfo, snapshot, type RoomProfile, type Match, type Head } from './server/model.ts'
import { check, identifier, Invalid, isRecord, report } from './server/validation.ts'

if (!process.versions.bun) throw Error('The game server requires Bun. Start it with ./play or npm start.')
const port = Number(process.env.PORT || 4310)
const multiActive = process.env.GAME_MULTI_ACTIVE === '1'
if (process.env.GAME_WRITER_SOCKET) throw Error('Remove the legacy game socket and set GAME_MULTI_ACTIVE=1 for replicated play.')
let stopping = false
let stopRuntime: (() => Promise<void>) | undefined
process.on('SIGTERM', shutdown)
process.on('SIGINT', shutdown)
if (process.env.DB) throw Error('Set DATABASE_URL to the PostgreSQL database and unset DB.')
const connections = new Map<WebSocket, PlayerConnection>()
// Session locks, presence and revocation subscriptions belong together.
// Let Kubernetes start a clean process. A normal drain could acknowledge
// queued work using a session that no longer owns its locks.
function databaseLost(): never {
  console.error('PostgreSQL session lost. Restarting from committed decisions.')
  for (const ws of connections.keys()) ws.close(1012, 'Server restarting')
  process.exit(1)
}
const db = multiActive ? await openReplica() : await openStorage()
db.on('error', databaseLost)
const auth = await accounts(db, multiActive, databaseLost)
const reportMail = bugReportEmailEnabled ? startReportMail(sendBugReport) : undefined
const telemetry = createTelemetry()
const store = matchStore(db, telemetry.gameplay)
const quota = limits(db)
const timers = new Set<string>()
const missingTotals = new Set<string>()

// The role in hello controls the interface only. Check membership after
// session validation in the transaction that reads or changes private data.
async function adminAccess(ws: WebSocket, c: PlayerConnection) {
  if (c.user && await isAdmin(db, c.owner)) return true
  delete c.adminWatch
  send(ws, { role: 'player' })
  return false
}

// An AI timer runs only where its human seat has a live socket. The match
// transaction rechecks the revision when two tabs reach different pods.
function online(owner: string) {
  let latest: PlayerConnection | undefined
  for (const [ws, connection] of connections) {
    if (connection.owner !== owner || ws.readyState !== WebSocket.OPEN) continue
    if (!latest || connection.speedSetAt >= latest.speedSetAt) latest = connection
  }
  return latest
}
async function publish(matchId: string, { reopened, renamed, rooms, privateTo, audienceEvent }: {
  reopened?: boolean; renamed?: boolean; rooms?: boolean; privateTo?: string; audienceEvent?: ChatEvent
} = {}) {
  let revoked = false
  await store.read(async () => {
    const m = await store.get('matches', matchId)
    if (replayExpired(m)) return
    if (m.winner && !savedScorecards(m)) queueTotals(m.id)
    const interested = [...connections].filter(([, c]) => privateTo ? c.owner === privateTo : c.user
      ? seat(m, c.owner) || c.following?.match === m.id || c.adminWatch?.match === m.id
      : isSolo(m) && seat(m, c.owner))
    const recipients = await auth.authorizedSockets(interested.map(([ws]) => ws), db)
    if (recipients.size) {
      const prev = await store.head(m)
      const portraits = await store.portraits.get(m)
      const boards = new Map<Perspective, Snapshot>()
      let adminBoard: Snapshot | undefined
      const viewers = cluster.audience.names(m.id)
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
        if (watch?.match === m.id && (renamed || watch.revision !== m.revision) && await adminAccess(ws, c)) {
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
        if (rooms || renamed || c.following.revision !== m.revision || c.following.chatNumber !== chatNumber) {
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
  })
  if (revoked) await cluster.audience.update(connections.values())
}
// Match snapshots update the two players' game lists. Only a newly
// connected client needs the recent and resumable games and progress.
let trackedRoomOwners: string[] = []
let trackedOnline = new Set<string>()
function presenceChanged(current: Set<string>) {
  return trackedRoomOwners.some(owner => current.has(owner) !== trackedOnline.has(owner))
}
async function refreshPresence() {
  if (trackedRoomOwners.length && presenceChanged(await cluster.present(trackedRoomOwners))) await roomsChanged()
}
async function roomsChanged(initial?: WebSocket, starting?: string, roomChat?: string[], event?: ChatEvent) {
  const players = [...connections].filter(([, c]) => c.user && (!roomChat || roomChat.includes(c.owner))).map(([ws]) => ws)
  if (!players.length) {
    if (!roomChat) trackedRoomOwners = []
    return
  }
  return store.read(async () => {
    const recipients = await auth.authorizedSockets(players, db)
    const owner = initial && recipients.has(initial) && connections.get(initial)?.owner
    const games = owner ? await store.archive.lobbyGames(owner) : undefined
    const profiles = new Map<string, RoomProfile>()
    const all = await store.listRooms(starting, profiles)
    const owners = [...new Set(seatOwners(all))]
    const current = await cluster.present(owners)
    // A new socket needs its own lobby. Existing players only need to
    // hear about a connection if a seat they can see changed presence.
    const broadcast = !initial || presenceChanged(current)
    // A room chat delivery covers just the seats. Keep tracking
    // presence for every other room on this pod.
    if (!roomChat) {
      trackedRoomOwners = owners
      trackedOnline = current
    }
    const present = (owner: string) => current.has(owner)
    const viewers = all.map(r => cluster.audience.names(r.match ?? r.id))
    const directory = all.map((r, i) => roomInfo(r, present, undefined, viewers[i], profiles))
    const waiting = event?.room && all.find(r => r.id === event.room && !r.match && (event.side || isViewer(r, event.name)))
    for (const ws of recipients) {
      if (ws !== initial && !broadcast) continue
      const c = connections.get(ws)
      if (!c) continue
      const rooms = all.map((r, i) => seat(r, c.owner) ? roomInfo(r, present, c.owner, viewers[i], profiles) : directory[i])
      // Direct inspections use the real room ID. Keep the directory masked
      // and end the preview on seating, closure or the start of play.
      const id = c.inspectedRoom
      let roomPreview
      if (id) {
        const i = all.findIndex(r => r.id === id)
        if (i < 0 || all[i].match || rooms[i].side) {
          delete c.inspectedRoom
          roomPreview = { id }
        } else roomPreview = { id, value: roomInfo(all[i], present, c.owner, viewers[i], profiles) }
      }
      send(ws, ws === initial ? { lobby: { games, rooms, publicOrigins } } : { rooms, roomPreview })
      if (event && waiting && c.user !== event.name) {
        const sub = c.spectatorRoom
        if (seat(waiting, c.owner)) send(ws, { spectatorEvent: event })
        else if (sub?.room === waiting.id && allowsSpectatorChat(waiting, sub.id))
          send(ws, { spectatorEvent: { ...event, room: sub.id } })
      }
    }
    return all
  })
}
async function sendLobbyChat(recipients: Iterable<WebSocket>) {
  const chat = await readLobbyChat(db)
  for (const ws of recipients) {
    const player = connections.get(ws)
    if (player) send(ws, { lobbyChat: chat(player.owner) })
  }
}
async function lobbyChatChanged() {
  const players = [...connections].filter(([, c]) => c.user && c.inLobby).map(([ws]) => ws)
  if (players.length) await store.read(async () => sendLobbyChat(await auth.authorizedSockets(players, db)))
}
// A waiting-room subscription ends at the deal. Only the real invitation
// grants a private watch key. Live chat then follows the board subscription.
async function sendSpectatorRoom(recipients: Iterable<WebSocket>, key: string, seatedOwner?: string) {
  const seated = new Set(seatedOwner ? [seatedOwner] : [])
  const room = await store.spectatorRoom(key)
  const match = room?.match && room.spectators ? await store.get('matches', room.match) : undefined
  for (const ws of recipients) {
    const c = connections.get(ws)
    if (!c?.spectatorRoom) continue
    const { id } = c.spectatorRoom
    const state: SpectatorRoom = { id, lines: [] }
    // The join is authoritative even if the player has already left by
    // the time this replica reads the room. Close all their watching tabs.
    if (room && seat(room, c.owner)) seated.add(c.owner)
    if (!room || seated.has(c.owner) || !allowsSpectatorChat(room, id)) state.closed = true
    else if (match) {
      if (match.room !== room.id || !match.spectators || replayExpired(match)) state.closed = true
      else {
        state.match = match.id
        if (publicFullViewing(match)) state.publicFullInfo = true
        if (id === room.id && room.private && !room.publicSpectators) state.watchKey = match.watchKey
      }
    } else {
      c.spectatorRoom.room = room.id
      state.lines = chatLines(room, c.owner)
    }
    if (state.closed || state.match) delete c.spectatorRoom
    send(ws, { spectatorRoom: state })
  }
  if (room && seated.size) return { room: room.id, owners: seated }
}
async function spectatorRoomChanged(room: string, seatedOwner?: string) {
  const players = [...connections].filter(([, c]) => c.spectatorRoom?.room === room).map(([ws]) => ws)
  if (!players.length) return
  const seated = await store.read(async () => sendSpectatorRoom(await auth.authorizedSockets(players, db), room, seatedOwner))
  await cluster.audience.update(connections.values(), seated)
}
function enqueue(work: QueueJob, fn: () => Promise<void>) {
  if (stopping) return Promise.resolve()
  return scheduleJob(work, telemetry.queued(work, fn))
}
function schedule(m: Match, prev: Head) {
  if (m.room || m.winner || timers.has(m.id) || store.botErrors.has(m.id)) return
  const s = seat(m, 'AI')!
  const human = rival(s)
  const player = online(m.seats[human].owner)
  if (!player || prev.frame[s].decision !== s) return
  const pace = opponentDelay(player.speed, m.revision, prev.frame[human])
  timers.add(m.id)
  const turn = { match: m, head: prev, side: s }
  setTimeout(() => enqueue('bot', () => playBot(turn)), Number(process.env.AI_DELAY ?? pace))
}

const botContext = {
  store, online: (owner: string) => !!online(owner), metrics: telemetry.gameplay,
  changed: (match: Match) => cluster.changed(db, { match }),
}

async function playBot(turn: BotTurn) {
  const { match: scheduled, side } = turn
  timers.delete(scheduled.id)
  let result
  try {
    result = await playBotTurn(botContext, turn)
  } catch (e) {
    telemetry.gameplay?.aiError(scheduled, side)
    report(e)
    store.botErrors.set(scheduled.id, e instanceof Invalid ? e.message : 'Opponent paused. Retry the decision.')
    await publish(scheduled.id)
    return
  }
  if (result?.retry) schedule(result.retry.match, result.retry.head)
  if (result?.moved) await publish(result.moved.id)
}

const requests = budget(120, 10)
const refreshes = budget(12, 1)
const commands = {
  db, store, quota, schedule, reportBug: (owner: string, fields: Record<string, unknown>) =>
    submitBugReport(db, owner, fields, bugReportEmailEnabled),
  postLobbyChat: postLobbyChat.bind(null, db),
  present: (owners: string[]) => cluster.present(owners),
  spectatorNames: (id: string) => cluster.audience.names(id),
}

// Initialize the reader before binding, publishing this release or serving /healthz.
const archive = await archiveClient(telemetry.gameplay)
async function archiveMessage(ws: WebSocket, op: ArchiveOperation, id: string, wire: string,
  connection: PlayerConnection): Promise<CommandOutcome> {
  const identity = auth.socket(ws)
  if (!identity) return 'disconnected'
  const following = op === 'spectatorLog' ? connection.following : undefined
  const adminWatch = op === 'adminLog' ? connection.adminWatch : undefined
  const { reply, backfill } = await archive.run({ op, wire, player: { ...identity, following, adminWatch } })
  if (backfill) persistTotals(backfill)
  const connected = identity === auth.socket(ws)
  // Keep server failures visible even when the requester has gone away.
  if (reply.status === 'error') {
    annotateCommand({ error_type: reply.kind })
    if (connected) send(ws, { id, error: 'Could not apply this decision. Reopen the saved board.' })
    return 'error'
  }
  if (!connected) return 'disconnected'
  switch (reply.status) {
    case 'session':
      ws.close(4001, 'Session changed')
      return 'rejected'
    case 'admin':
      delete connection.adminWatch
      send(ws, { role: 'player' })
      throw new Invalid('Admin access required.')
    case 'invalid':
      throw new Invalid(reply.reason)
    case 'ok':
      // Live fanout can revoke a subscription while reconstruction runs.
      if (op === 'spectatorLog') check(following === connection.following, 'Open the live board first')
      if (op === 'adminLog') check(adminWatch === connection.adminWatch, 'Open the live board first')
      traceSync('ws.reply', () => sendEncoded(ws, reply.raw, reply.size))
      return 'ok'
  }
}

async function message(ws: WebSocket, req: IncomingMessage, raw: string, p: unknown) {
  const started = performance.now()
  let operation: MeasuredCommand = 'invalid'
  let outcome: CommandOutcome = 'disconnected'
  let requestId: string | undefined
  try {
    if (p === undefined) throw new SyntaxError()
    check(isRecord(p))
    const connection = connections.get(ws)
    if (!connection) {
      check(p.op === 'hello' && p.protocol === 1)
      operation = 'hello'
      const player = await traceStep('ws.authorize', () => auth.hello(ws, req, p))
      if (!player) {
        outcome = 'rejected'
        return
      }
      if (ws.readyState !== WebSocket.OPEN) return
      if (publicOrigin && !refreshes(player.owner)) {
        outcome = 'rejected'
        ws.close(1013, 'Reconnecting too quickly')
        return
      }
      // Only signed-in accounts can occupy multiplayer seats.
      if (player.user && !await cluster.join(ws, player.owner)) {
        outcome = 'rejected'
        ws.close(1013, 'Server updating. Please reconnect.')
        return
      }
      if (ws.readyState !== WebSocket.OPEN) {
        await cluster.leave(ws)
        return
      }
      const connectionId = randomUUID()
      connections.set(ws, { connectionId, owner: player.owner, user: player.user, speed: playSpeed(p.playSpeed), speedSetAt: performance.now() })
      const role = player.user && await isAdmin(db, player.owner) ? 'admin' : 'player'
      traceSync('ws.reply', () => send(ws, { hello: version, release, heistEdition, connectionId, role }))
      if (player.user) await roomsChanged(ws)
      else await store.read(async () => {
        if ((await traceStep('ws.authorize', () => auth.authorizedSockets([ws], db))).has(ws))
          send(ws, { lobby: { games: await store.archive.lobbyGames(player.owner, true), rooms: [] } })
      })
      outcome = 'ok'
      return
    }
    const o = connection.owner
    check(identifier(p.id))
    const id = p.id
    requestId = id
    const command = commandPolicy(p.op, !connection.user, p)
    operation = command
    check(!publicOrigin || requests(o, command.cost), 'Too many requests. Please wait.')
    if ('archive' in command) {
      outcome = await archiveMessage(ws, command.op, id, raw, connection)
      return
    }
    if (command.access === 'read') {
      const read = await store.read(async () => {
        if (!(await traceStep('ws.authorize', () => auth.authorizedSockets([ws], db))).has(ws)) return
        if (command.admin) check(await adminAccess(ws, connection), 'Admin access required.')
        const result = await traceStep('ws.dispatch', () => handleCommand(commands, command.op, p, connection))
        if (result.lobbyChat) await sendLobbyChat([ws])
        const seated = result.spectatorRoom === undefined ? undefined : await sendSpectatorRoom([ws], result.spectatorRoom)
        return { reply: result, seated }
      })
      if (!read) {
        outcome = 'rejected'
        return
      }
      const { reply, seated } = read
      if (command.op === 'spectate' || command.op === 'unfollow' || command.op === 'followSpectators')
        await cluster.audience.update(connections.values(), seated)
      if (ws.readyState !== WebSocket.OPEN) return
      // Release the read transaction before compressing a completed replay.
      const value = reply.gzipReplay ? await traceStep('ws.compress', () => compressReplay(reply.gzipReplay!)) : reply.value ?? null
      traceSync('ws.reply', () => send(ws, { id: p.id, value: reply.bookmark === undefined ? value : { replay: value, bookmark: reply.bookmark } }))
      outcome = 'ok'
      return
    }
    // A reconnect can repeat the same wire request on a different worker
    // before the first transaction commits. Wait for its receipt under lock.
    const hash = digest(raw)
    const result = await store.write(async () => {
      if (!await traceStep('ws.authorize', () => auth.authorize(ws, db))) return
      if (command.admin) check(await adminAccess(ws, connection), 'Admin access required.')
      const previous = await traceStep('db.receipt', () => readReceipt(db, o, id))
      if (previous) {
        check(previous.hash === hash, 'Request ID already used')
        const { guestMatch, ...response } = JSON.parse(previous.result)
        // Never replay a saved capability. Recheck ownership, expiration,
        // branch and revocation before confirming a retried link change.
        if (command.op === 'publishPuzzle' || command.op === 'savePuzzleDraft')
          return { response: { id, value: await confirmedDraft(db, o, response.value) } }
        if (command.op === 'setReplayLink') {
          const { value } = await traceStep('ws.dispatch', () => handleCommand(commands, 'replayLink', p, connection))
          check(response.value === digest(JSON.stringify(value)), linkChanged)
          return { response: { id, value } }
        }
        // Old board receipts can still reference multiplayer seats.
        if (guestMatch || (!connection.user && command.op !== 'solo')) {
          const match = guestMatch ?? p.match
          check(identifier(match))
          const m = await store.get('matches', match)
          check(isSolo(m) && seat(m, o), 'Table unavailable')
        }
        return { response }
      }
      // New clients resend the original connection ID. A missing receipt on
      // reconnect is ambiguous, so fail closed even after time/volume eviction.
      check(p.connectionId === undefined || p.connectionId === connection.connectionId,
        'Could not confirm the previous request. Check the table before trying again.')
      check(ws.readyState === WebSocket.OPEN, 'Seat disconnected')
      check(!publicOrigin || !command.lobby || refreshes(o), 'Too many table changes. Please wait.')
      const reply = await traceStep('ws.dispatch', () => handleCommand(commands, command.op, p, connection))
      // Only new solo boards consume a guest slot. Retries have already
      // returned their receipt and reopening a puzzle returns only its ID.
      if (publicOrigin && !connection.user && reply.match &&
          (command.op === 'solo' || command.op === 'rematch'))
        await quota.guestStart(clientNetwork(req))
      const response = { id: p.id, value: reply.value ?? null }
      // Repeated visits from tabs must not evict game receipts or wake other replicas.
      if (command.op === 'roomActive' && !reply.rooms) return { reply, response }
      // Opening a puzzle a second time only returns the existing table ID.
      const board = reply.match ?? (!connection.user && command.op === 'solo' && typeof reply.value === 'string'
        ? await store.get('matches', reply.value) : undefined)
      const draft = command.op === 'publishPuzzle' || command.op === 'savePuzzleDraft' ? reply.value as DraftSummary : undefined
      const saved = draft ? { id, value: { id: draft.id, revision: draft.revision } }
        : command.op === 'setReplayLink' ? { id, value: digest(JSON.stringify(response.value)) } : response
      const receipt = board?.guestExpiresAt ? { ...saved, guestMatch: board.id } : saved
      await traceStep('db.receipt', () => writeReceipt(db, o, id, hash, receipt))
      await cluster.changed(db, reply)
      return { reply, response }
    }, ws)
    if (!result) {
      outcome = 'rejected'
      return
    }
    const { reply, response } = result
    if (reply && command.op === 'reportBug') reportMail?.wake()
    annotateCommand({ write_result: reply ? 'committed' : 'replayed' })
    if (reply) await traceStep('ws.publish', async () => {
      if (reply.rooms) await roomsChanged(undefined, reply.match?.winner ? undefined : reply.match?.room, reply.roomChat, reply.roomEvent)
      if (reply.lobbyChat) await lobbyChatChanged()
      if (reply.spectatorRoom) await spectatorRoomChanged(reply.spectatorRoom, reply.seatedOwner)
      if (reply.match) await publish(reply.match.id, reply)
    })
    traceSync('ws.reply', () => send(ws, response))
    outcome = 'ok'
  } catch (e) {
    if (lostSession(e)) {
      if (!connections.has(ws)) ws.close(1012, 'Server restarting')
      databaseLost()
    }
    const invalid = e instanceof Invalid || e instanceof InvalidInstall || e instanceof InvalidBreak || e instanceof InvalidDiscard || e instanceof InvalidPick
    outcome = invalid || (e instanceof SyntaxError && operation === 'invalid') ? 'rejected' : 'error'
    annotateCommand({ error_type: invalid ? 'validation' : e instanceof SyntaxError ? 'syntax' :
      e instanceof DatabaseError ? 'database' : 'internal' })
    if (!requestId) {
      ws.close(1008, 'Invalid request')
      return
    }
    if (!invalid) report(e)
    send(ws, {
      id: requestId,
      errorMessage: e instanceof Invalid ? e.detail : undefined,
      error: invalid ? e.message : 'Could not apply this decision. Reopen the saved board.',
    })
  } finally {
    if (outcome === 'ok' && ws.readyState !== WebSocket.OPEN) outcome = 'disconnected'
    telemetry.command(operation, outcome, performance.now() - started)
  }
}

const cluster = await clusterEvents(db, change => {
  if (!connections.size && !change.portraitOwner) return
  enqueue('cluster', async () => {
    if (change.audienceEvent) {
      const { room, match } = change.audienceEvent
      const event = change.sync ? undefined : change.audienceEvent
      await roomsChanged(undefined, undefined, undefined, room ? event : undefined)
      if (match) await publish(match, { audienceEvent: event })
    } else if (change.presenceOnly) await refreshPresence()
    else if (change.portraitOwner) {
      store.portraits.invalidate(change.portraitOwner)
      if (trackedRoomOwners.includes(change.portraitOwner)) {
        const rooms = await roomsChanged()
        for (const r of rooms ?? []) if (r.match && seat(r, change.portraitOwner))
          await publish(r.match, { rooms: true })
      }
    } else if (change.rooms) await roomsChanged(undefined, change.starting, change.roomChat, change.roomEvent)
    if (change.lobbyChat) await lobbyChatChanged()
    if (change.spectatorRoom) await spectatorRoomChanged(change.spectatorRoom, change.seatedOwner)
    for (const id of change.expiredRooms ?? []) await spectatorRoomChanged(id)
    // Recheck subscriptions after any in-flight spectate request on this pod.
    if (change.match && [...connections.values()].some(c =>
      change.seats?.includes(c.owner) || (!change.privateTo &&
        (c.following?.match === change.match || c.adminWatch?.match === change.match))))
      await publish(change.match, change)
  })
}, process.env.DATABASE_URL, databaseLost)
// PostgreSQL releases the presence locks of a crashed pod, even though the
// pod cannot send its departure notice. Refresh only rooms whose seats changed.
const presenceCheck = setInterval(() => {
  if (connections.size && trackedRoomOwners.length) enqueue('presence', refreshPresence)
  enqueue('presence', cluster.audience.prune)
}, 10000).unref()
let release: ReleaseInfo
const stopListening = await listen(port, {
  async onBound() { release = await servingRelease(multiActive ? db : undefined) },
  http: auth.http, enqueue: scheduleJob, message, telemetry,
  authenticated: ws => connections.has(ws),
  close(ws) {
    const player = connections.get(ws)
    if (!connections.delete(ws)) return
    enqueue('presence', async () => {
      if (player?.following || player?.spectatorRoom) await cluster.audience.update(connections.values())
      await cluster.leave(ws)
      if (player?.user) await refreshPresence()
    })
  },
})

// Repair cold finishes and results found by the retention sweep. Never hold the
// gameplay queue or a match lock while reading the old recording.
function queueTotals(id: string) {
  if (missingTotals.size < 4096) missingTotals.add(id)
}
function persistTotals(result: Backfill) {
  enqueue('maintenance', () => store.write(() => saveTotals(db, result)))
}
let backfilling = false
const totalsCheck = setInterval(() => {
  const id = missingTotals.values().next().value
  if (stopping || backfilling || !id) return
  missingTotals.delete(id)
  backfilling = true
  void enqueue('archiveMaintenance', async () => {
    const result = await archive.backfill(id)
    if (result) persistTotals(result)
  }).finally(() => { backfilling = false })
}, 30_000).unref()

// Share the serialized game connection but let live decisions run between batches.
function sweep(after?: string) {
  enqueue('maintenance', async () => {
    const next = await store.write(() => sweepReplays(db, after, Date.now(), queueTotals))
    if (next) sweep(next)
  })
}
function sweepTemporary() {
  enqueue('maintenance', async () => {
    if (await store.write(() => sweepTransient(db))) sweepTemporary()
    else if (telemetry.storage) telemetry.storage(await storageUsage(db))
  })
}
function sweepLobby() {
  sweepTemporary()
  enqueue('maintenance', async () => {
    const closed = await store.write(async () => {
      const expiredRooms = await sweepWaitingRooms(db)
      if (expiredRooms.length) await cluster.changed(db, { rooms: true, expiredRooms })
      return expiredRooms
    })
    if (closed.length) await roomsChanged()
    for (const id of closed) await spectatorRoomChanged(id)
  })
}
sweepLobby()
const transientCheck = setInterval(sweepLobby, 5 * 60 * 1000).unref()
sweep()
const replayCheck = setInterval(() => sweep(), 86400000).unref()

stopRuntime = async () => {
  clearInterval(totalsCheck)
  clearInterval(presenceCheck)
  clearInterval(replayCheck)
  clearInterval(transientCheck)
  await stopListening(drainQueues())
  const flush = telemetry.shutdown().catch(() => {})
  await cluster.close()
  await auth.close()
  await archive.close()
  await reportMail?.close()
  await db.end()
  await flush
}

async function shutdown() {
  if (stopping) return
  stopping = true
  if (!stopRuntime) process.exit(0)
  // A stalled client cannot hold a rollout open. PostgreSQL rolls back any
  // unfinished transaction if the process hits this deadline.
  setTimeout(() => process.exit(1), 5000).unref()
  try {
    await stopRuntime()
    process.exit(0)
  } catch (error) {
    report(error)
    process.exit(1)
  }
}
