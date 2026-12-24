import { useState, useEffect, useLayoutEffect, useMemo, useRef } from 'react'
import { msg, readMessageData, type Message } from '../engine/messages.ts'
import { errorMessage, MessageError } from '../engine/messageError.ts'
import { heistEdition } from '../heist/model.ts'
import { useAnimationSpeed } from './animationSpeed.ts'
import type { ChatActivity } from './ChatLog.tsx'
import { passRoomRead } from './chatRead.ts'
import { browserErrors, RequestError } from './browserErrors.ts'
import { retryConnection } from './reconnect.ts'
import { decodeLiveFrame, failedBoard } from './liveMessages.ts'
import { receiveBoard, rememberPrintings } from './seatBoards.ts'
import { guestToken, local, uid } from './storage.ts'
import type { SessionControl } from './profile.ts'
import {
  currentGames, matchErrors,
  type BoardPointer, type Brief, type Lobby, type ReleaseInfo, type RoomInfo, type Snapshot, type SpectatorRoom, type WatchTarget,
} from '../protocol.ts'

const unreadableBoard = msg('Could not display the latest board. Reopen the game before making another move.')

let socket: WebSocket, connectionId: string | undefined,
  ready = false
let pointerSocket: WebSocket | undefined
let receivePointer: ((pointer: BoardPointer) => void) | undefined

// Disposable updates belong to the live socket. Never queue them behind
// moves, retry them after reconnect or fold them into a saved board.
export function followPointers(match: string, receive: (pointer: BoardPointer) => void) {
  const ws = pointerSocket
  if (!ws || ws.readyState !== WebSocket.OPEN) return
  receivePointer = receive
  ws.send(JSON.stringify({ pointerWatch: match }))
  return () => {
    if (receivePointer !== receive) return
    receivePointer = undefined
    if (ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify({ pointerWatch: null }))
  }
}

export function pointAt(pointer: Omit<BoardPointer, 'side'>) {
  const ws = pointerSocket
  if (ws?.readyState === WebSocket.OPEN && ws.bufferedAmount < 4096)
    ws.send(JSON.stringify({ pointer }))
}
// Reauthorization, not the handshake, makes spectator history readable.
// Follow snapshots by their brief since WatchScreen reorients the view.
const spectatorSessions = new WeakMap<Brief, string>()
export const spectatorSession = (brief: Brief) => spectatorSessions.get(brief)

// Private lobby reads can race a newer board. Unlocks only accumulate.
function includeRewards(prior: string[] | undefined, next: string[] | undefined) {
  if (!prior) return next
  if (!next?.some(id => !prior.includes(id))) return prior
  return [...new Set([...prior, ...next])]
}

function needsMatchNotice(op: string, message: string) {
  if (message === matchErrors.full || message === matchErrors.opponentFull ||
      message === 'A player has 16 open matches. Finish or concede one first.') return true
  // Navigation handles a failed watch only if the player is still there.
  // Passive reads such as the log must never interrupt another match.
  return (message === matchErrors.expired || message === 'Table unavailable') &&
    ['move', 'rewind', 'answer', 'rematch', 'swapRematch', 'solo', 'opponentSteps', 'opponentNext'].includes(op)
}

// A tab can stay open past the next deadline without receiving another lobby.
// Keep earned solves for the library even after the playable attempt expires.
function useCurrentGames(games: Brief[]) {
  const [tick, refresh] = useState(0)
  const now = useMemo(() => Date.now(), [games, tick])
  useEffect(() => {
    let next = Infinity
    for (const g of games) {
      if (g.openExpiresAt && g.openExpiresAt > now) next = Math.min(next, g.openExpiresAt)
      if (g.guestExpiresAt && g.guestExpiresAt > now) next = Math.min(next, g.guestExpiresAt)
    }
    if (!Number.isFinite(next)) return
    // A 30-day deadline exceeds the maximum browser timer delay.
    const timer = setTimeout(() => refresh(n => n + 1), Math.min(next - Date.now(), 2_147_483_647))
    return () => clearTimeout(timer)
  }, [games, now])
  return useMemo(() => currentGames(games, now), [games, now])
}

// A caller handling its own retries also owns its error UI. In particular,
// a batch of concessions needs fresh consent after an interrupted request.
type Retry = 'manual' | undefined
const pending = new Map<string, { op: string; raw: string; retry: Retry; resolve: (v: unknown) => void; reject: (e: Error) => void }>()
export function rpc<T = unknown>(op: string, body: object = {}, retry?: Retry): Promise<T> {
  return request(op, body, retry)
}
function request<T>(op: string, body: object, retry: Retry, requestId?: string): Promise<T> {
  if (!ready) return Promise.reject(new RequestError('Reconnecting. Please try again in a moment.'))
  return new Promise((resolve, reject) => {
    const id = requestId ?? uid(),
      raw = JSON.stringify({ op, ...body, id, connectionId })
    pending.set(id, { op, raw, retry, resolve: value => resolve(value as T), reject })
    socket.send(raw)
  })
}
// A move or vote applies only to the board or result the player saw.
export function boardCommand<T = unknown>(b: Brief, op: 'abandonHeist' | 'move' | 'rewind' | 'answer' | 'share' | 'rematch' | 'swapRematch' | 'dismissOffer' | 'opponentSteps' | 'opponentNext', body: object = {}, retry?: Retry) {
  return rpc<T>(op, { ...body, match: b.id, revision: b.revision, branch: b.branch }, retry)
}

export function useConnection({ session, handshake }: SessionControl) {
  const { user } = session
  const accountId = session.user !== null ? session.accountId : undefined
  const animation = useAnimationSpeed()
  const speed = useRef(animation.speed)
  const sentSpeed = useRef(animation.speed)
  const [error, report] = useState<string | Message>('')
  const [matchIssue, showMatchIssue] = useState<string>()
  const [online, setOnline] = useState(false)
  const [admin, setAdmin] = useState(false)
  const adminFeed = useRef<{ match: string; receive: (board?: Snapshot) => void }>(undefined)
  const [heistProblem, setHeistProblem] = useState<string>()
  const [version, setVersion] = useState(0)
  const [release, setRelease] = useState<ReleaseInfo>()
  const [lobby, setLobby] = useState<Lobby>({ games: [], rooms: [] })
  const games = useCurrentGames(lobby.games)
  const currentLobby = useMemo(() => ({ ...lobby, games }), [lobby, games])
  const [chatEvents, setChatEvents] = useState<ChatActivity[]>([])
  const nextEvent = useRef(0)
  const previousRooms = useRef(lobby.rooms)
  useLayoutEffect(() => {
    passRoomRead(previousRooms.current, lobby.rooms)
    // A rematch reuses the room ID but starts a new conversation.
    const started = new Set(lobby.rooms.filter(r => r.match || r.status === 'playing').map(r => r.id))
    if (started.size) setChatEvents(events => events.some(e => e.room && started.has(e.room))
      ? events.filter(e => !e.room || !started.has(e.room)) : events)
    previousRooms.current = lobby.rooms
  }, [lobby.rooms])
  // The connection handshake precedes the first archive read. An empty
  // placeholder says nothing about whether this player is new.
  const [lobbySession, startLobby] = useState(0)
  const followingLobby = useRef(false)
  const inspection = useRef<{ room: string; receive: (value?: RoomInfo) => void }>(undefined)
  const spectators = useRef<{ room: string; receive: (feed: SpectatorRoom) => void }>(undefined)
  const watched = useRef<string>(undefined)
  const [snaps, set] = useState<Record<string, Snapshot>>({})
  const [observed, observe] = useState<Snapshot>()
  const [closed, close] = useState<string>()
  useEffect(() => {
    speed.current = animation.speed
    if (online && ready && socket.readyState === WebSocket.OPEN && speed.current !== sentSpeed.current) {
      // A new socket gets the current preference in hello. Never replay an
      // older speed update from the queue of unacknowledged game commands.
      socket.send(JSON.stringify({ op: 'playSpeed', playSpeed: speed.current, id: uid() }))
      sentSpeed.current = speed.current
    }
  }, [animation.speed, online])

  function update(snapshot: Snapshot) {
    const g = snapshot.brief
    if (snapshot.spectator) {
      if (connectionId) spectatorSessions.set(g, connectionId)
      observe(prev => rememberPrintings(prev, snapshot))
      return
    }
    const table = watched.current
    set(boards => receiveBoard(boards, table, snapshot))
    setLobby((l) => ({ ...l, rewards: includeRewards(l.rewards, snapshot.rewards), games: [g, ...l.games.filter((m) => m.id !== g.id)] }))
  }
  useEffect(() => {
    let stopped = false
    let delay = 1200
    let cancelRetry: (() => void) | undefined
    const token = user ? undefined : guestToken()
    const announced = new WeakSet<Error>()
    const reject = (e: PromiseRejectionEvent) => {
      if (announced.has(e.reason)) e.preventDefault()
      else report(errorMessage(e.reason))
    }
    window.addEventListener('unhandledrejection', reject)
    function connect() {
      if (stopped) return
      const ws = (socket = new WebSocket(location.origin.replace(/^http/, 'ws')))
      // The auth frame and its 4001 close describe one failed handshake.
      let rejected = false
      let decodeReported = false
      function rejectSession() {
        if (stopped || rejected || socket !== ws) return
        rejected = true
        browserErrors.disconnected(ws)
        handshake('rejected')
      }
      ws.onopen = () => {
        if (stopped) return
        sentSpeed.current = speed.current
        ws.send(JSON.stringify({ op: 'hello', protocol: 1, user, accountId, token, playSpeed: speed.current }))
      }
      ws.onclose = (e) => {
        browserErrors.disconnected(ws)
        if (stopped) return
        pointerSocket = undefined
        setOnline((ready = false))
        // Watching belongs to this socket. Navigation will resubscribe if
        // the viewer is still at the table when the connection returns.
        for (const [id, job] of pending) {
          if (job.op === 'spectatorLog' || job.retry === 'manual') {
            pending.delete(id)
            job.reject(new RequestError('Reconnecting. Please try again in a moment.'))
            continue
          }
          if (job.op === 'adminDirectory' || job.op === 'adminLog') {
            pending.delete(id)
            job.reject(new RequestError('Reconnect to refresh the dashboard.'))
            continue
          }
          if (job.op !== 'roomActive' && job.op !== 'inspect' && job.op !== 'spectate' && job.op !== 'adminSpectate' && job.op !== 'unfollow') continue
          pending.delete(id)
          job.resolve(undefined)
        }
        if (e.code === 4001) setTimeout(rejectSession, 350)
        else if (e.code === 1008 || e.code === 1009) {
          for (const job of pending.values()) job.reject(new RequestError('Connection refused. Check the board after reconnecting.'))
          pending.clear()
          report('Connection refused. Refresh the page to reconnect.')
        } else {
          // The replacement pod is already serving when the writer requests
          // a restart. Stagger the first reconnect across players, then use
          // the ordinary backoff if the connection still fails.
          const wait = e.code === 1012 && delay === 1200 ? 100 : delay
          cancelRetry = retryConnection(connect, wait)
          delay = Math.min(delay * 2, 30000)
        }
      }
      ws.onmessage = (e) => {
        if (stopped || rejected || socket !== ws) return
        const msg = JSON.parse(e.data)
        const reply = msg?.id && pending.has(msg.id) ? msg.id : undefined
        try {
          decodeLiveFrame(msg)
        } catch (error) {
          // Never publish a partially decoded view or resubmit a move. A
          // watch must settle even if its reply contains an unreadable log.
          const notice = failedBoard(msg)
          let related = reply
          if (notice && ready && !decodeReported) {
            decodeReported = true
            const id = uid()
            void request('boardDecodeFailure', notice, 'manual', id).catch(() => {})
            // A pushed board has no request ID. Its verified rejection is
            // the only command that can be associated with this failure.
            related ??= id
          }
          browserErrors.report(error, 'decode', ws, related)
          const failure = new MessageError(unreadableBoard)
          const job = pending.get(msg?.id)
          if (job) {
            pending.delete(msg.id)
            announced.add(failure)
            job.reject(failure)
          }
          report(failure.detail)
          return
        }
        try {
          receive(msg)
        } catch (error) {
          browserErrors.report(error, 'reply', ws, reply)
          throw error
        }
      }
      function receive(msg: any) {
        if (msg.pointer) {
          if (ws === pointerSocket) receivePointer?.(msg.pointer)
          return
        }
        if (msg.auth) {
          if (msg.auth === 'claimed' && token === local.get('seatToken')) local.set('seatToken', uid())
          rejectSession()
          return
        }
        if (msg.profileVersion !== undefined) setVersion(msg.profileVersion)
        if (msg.hello || msg.role) setAdmin(msg.role === 'admin')
        const feed = adminFeed.current
        if (feed && msg.adminBoard?.brief.id === feed.match) feed.receive(msg.adminBoard)
        if (feed && msg.adminClosed === feed.match) feed.receive()
        if (msg.hello) {
          browserErrors.connected(ws, msg.browserErrors === true)
          handshake('accepted')
          pointerSocket = msg.livePointers ? ws : undefined
          connectionId = msg.connectionId
          setRelease(msg.release)
          setHeistProblem(msg.heistEdition === heistEdition ? undefined :
            (msg.heistEdition ?? 0) < heistEdition && msg.release?.live.number === 0
              ? 'This local server predates the current heist decks. Restart ./play, then reload the game.'
              : 'The server and this tab have different heist decks. Reload the game once the update finishes.')
          delay = 1200
          setOnline((ready = true))
          for (const job of pending.values()) socket.send(job.raw)
        }
        if (msg.spectatorEvent) {
          const event = { ...msg.spectatorEvent, key: 'activity-' + nextEvent.current++ }
          setChatEvents(history => [...history.slice(-63), event])
        }
        if (msg.snapshot) update(msg.snapshot)
        if (msg.viewingClosed) {
          observe(undefined)
          close(msg.viewingClosed)
        }
        if (msg.lobby) {
          setLobby(l => ({ ...msg.lobby, rewards: includeRewards(l.rewards, msg.lobby.rewards) }))
          startLobby(n => n + 1)
        }
        if (msg.lobbyChat && followingLobby.current) setLobby(l => ({ ...l, chat: msg.lobbyChat }))
        if (msg.spectatorRoom && spectators.current?.room === msg.spectatorRoom.id) {
          const feed = msg.spectatorRoom
          if (feed.match || feed.closed) setChatEvents(events => events.filter(e => e.room !== feed.id))
          spectators.current?.receive(feed)
        }
        if (msg.roomPreview && inspection.current?.room === msg.roomPreview.id)
          inspection.current?.receive(msg.roomPreview.value)
        if (msg.games) setLobby(l => ({ ...l, games: msg.games }))
        if (msg.rooms) setLobby((l) => ({ ...l, rooms: msg.rooms }))
        const job = pending.get(msg.id)
        const diagnostic = msg.error && readMessageData(msg.errorMessage)
        const error = msg.error && (diagnostic ? new MessageError(diagnostic) : new RequestError(msg.error))
        if (job) {
          pending.delete(msg.id)
          // Local handlers still need the rejection to reset their buttons.
          // For fire-and-forget actions, avoid a second error over the dialog.
          if (error && job.retry !== 'manual' && needsMatchNotice(job.op, error.message)) {
            announced.add(error)
            showMatchIssue(error.message)
          }
          error ? job.reject(error) : job.resolve(msg.value)
        } else if (error) report(errorMessage(error))
      }
    }
    connect()
    return () => {
      stopped = true
      ready = false
      pointerSocket = undefined
      cancelRetry?.()
      browserErrors.disconnected(socket)
      socket.close()
      window.removeEventListener('unhandledrejection', reject)
      for (const job of pending.values())
        job.reject(new RequestError('Player changed. Check the table before replaying.'))
      pending.clear()
    }
  }, [])
  useEffect(() => {
    if (error) {
      const t = setTimeout(() => report(''), 6500)
      return () => clearTimeout(t)
    }
  }, [error])
  return {
    user,
    accountId,
    admin,
    followAdmin: (match: string, receive: (board?: Snapshot) => void, fail: (error: Error) => void) => {
      const feed = { match, receive }
      adminFeed.current = feed
      rpc<Snapshot | undefined>('adminSpectate', { match }).then(
        board => { if (board && adminFeed.current === feed) receive(board) },
        error => { if (adminFeed.current === feed) fail(error) },
      )
      return () => {
        adminFeed.current = undefined
        if (ready) void rpc('unfollow', { match }).catch(() => {})
      }
    },
    animation,
    version,
    online,
    release,
    heistProblem: online ? heistProblem : undefined,
    lobby: currentLobby,
    chatEvents,
    lobbyReady: lobbySession > 0,
    lobbySession,
    // A subscription belongs to this socket. Don't put it in the command
    // retry queue or a reconnect could reopen chat outside the directory.
    followLobby: () => {
      if (!lobbySession || !user || !ready) return
      const ws = socket
      const subscribe = (watch: boolean) => {
        if (ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify({ op: 'followLobby', watch, id: uid() }))
      }
      followingLobby.current = true
      subscribe(true)
      return () => {
        followingLobby.current = false
        subscribe(false)
        setLobby(l => ({ ...l, chat: undefined }))
      }
    },
    inspectRoom: (room: string, receive: (value?: RoomInfo) => void, fail: (error: Error) => void) => {
      const feed = { room, receive }, ws = socket
      inspection.current = feed
      rpc<RoomInfo | undefined>('inspect', { room, watch: true }).then(
        value => { if (value && inspection.current === feed) receive(value) },
        error => { if (inspection.current === feed) fail(error) },
      )
      return () => {
        inspection.current = undefined
        if (ws === socket && ready) void rpc('inspect', { room, watch: false }).catch(() => {})
      }
    },
    followSpectators: (room: string, receive: (feed: SpectatorRoom) => void) => {
      if (!lobbySession || !user || !ready) return
      const ws = socket
      const subscribe = (watch: boolean) => {
        if (ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify({ op: 'followSpectators', room, watch, id: uid() }))
      }
      spectators.current = { room, receive }
      subscribe(true)
      return () => {
        spectators.current = undefined
        subscribe(false)
      }
    },
    snaps,
    matchIssue, showMatchIssue,
    error,
    report,
    observed, closed,
    spectate: async (target: WatchTarget) => {
      close(undefined)
      const board = await rpc<Snapshot | undefined>('spectate', target)
      if (board) update(board)
    },
    unfollow: (match: string) => {
      observe(undefined)
      close(undefined)
      if (ready) void rpc('unfollow', { match }).catch(() => {})
    },
    watch: async (match: string) => {
      watched.current = match
      update(await rpc<Snapshot>('watch', { match }))
    },
  }
}
export type Connection = ReturnType<typeof useConnection>
