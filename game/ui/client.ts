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
import { socketTraces } from './socketTraces.ts'
import { guestToken, local, uid } from './storage.ts'
import type { SessionControl } from './profile.ts'
import {
  currentGames, matchErrors,
  type BoardPointer, type Brief, type Lobby, type ReleaseInfo, type RoomInfo, type Snapshot, type SpectatorRoom, type WatchTarget,
} from '../protocol.ts'

const unreadableBoard = msg('Could not display the latest board. Reopen the game before making another move.')

let socket: WebSocket, connectionId: string | undefined,
  ready = false, handingOff = false
let authenticated: WebSocket | undefined
let pointerSocket: WebSocket | undefined
let pointerMatch: string | undefined
let receivePointer: ((pointer: BoardPointer) => void) | undefined

// Disposable updates belong to the live socket. Never queue them behind
// moves, retry them after reconnect or fold them into a saved board.
export function followPointers(match: string, receive: (pointer: BoardPointer) => void) {
  pointerMatch = match
  receivePointer = receive
  if (pointerSocket?.readyState === WebSocket.OPEN) pointerSocket.send(JSON.stringify({ pointerWatch: match }))
  return () => {
    if (receivePointer !== receive) return
    pointerMatch = undefined
    receivePointer = undefined
    if (pointerSocket?.readyState === WebSocket.OPEN) pointerSocket.send(JSON.stringify({ pointerWatch: null }))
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
type Job = {
  op: string; raw: string; sent: boolean; retry: Retry | 'socket'
  resolve: (v: unknown) => void; reject: (e: Error) => void
}
const pending = new Map<string, Job>()

// Freeze the player's choice when clicked. Only a command that has never
// left this tab can take a new connection ID. Receipts bind the exact bytes.
function resumeRequests(ws: WebSocket) {
  for (const job of pending.values()) {
    if (job.retry === 'socket') continue
    if (!job.sent) {
      job.raw = JSON.stringify({ ...JSON.parse(job.raw), connectionId })
      job.sent = true
    }
    ws.send(job.raw)
  }
}
export function rpc<T = unknown>(op: string, body: object = {}, retry?: Retry): Promise<T> {
  return request(op, body, retry)
}
function request<T>(op: string, body: object, retry: Job['retry'], requestId?: string): Promise<T> {
  if (!ready && !handingOff && retry !== 'socket') return Promise.reject(new RequestError('Reconnecting. Please try again in a moment.'))
  return new Promise((resolve, reject) => {
    const id = requestId ?? uid()
    const sent = (ready || retry === 'socket') && socket.readyState === WebSocket.OPEN
    const raw = JSON.stringify({ op, ...body, id, connectionId: sent ? connectionId : undefined })
    pending.set(id, { op, raw, retry, sent, resolve: value => resolve(value as T), reject })
    if (sent) socket.send(raw)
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
  const [handoffs, handedOff] = useState(0)
  const [admin, setAdmin] = useState(false)
  const [neural, setNeural] = useState(false)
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
  const traces = useRef<ReturnType<typeof socketTraces>>(undefined)
  const subscriptions = useRef(new Set<() => Promise<void>>())
  // A subscription belongs to an active screen. Restore only those still
  // mounted, and never deliver a response to a route the player has left.
  function follow<T>(op: string, body: object, receive: (value: T, ws: WebSocket) => void, fail: (error: Error) => void) {
    const active = subscriptions.current
    async function renew() {
      const ws = authenticated
      if (!ws) return
      try {
        const result = await request<T>(op, body, 'socket')
        if (ws === authenticated && active.has(renew)) receive(result, ws)
      } catch (error) {
        if (ws === authenticated && active.has(renew)) fail(error as Error)
      }
    }
    active.add(renew)
    void renew()
    return () => { active.delete(renew) }
  }
  function followBoard(op: 'watch' | 'spectate' | 'adminSpectate', target: { match: string },
    receive: (board: Snapshot) => void, fail: (error: Error) => void) {
    const feed = traces.current?.follow(op, target.match)
    const stop = follow<Snapshot>(op, target, (board, ws) => {
      receive(board)
      feed?.opened(ws, board)
    }, fail)
    return () => {
      stop()
      feed?.stop()
    }
  }
  // Sending chat requires a subscription on this exact socket. Restore the
  // open conversation before releasing any messages typed during a handoff.
  function followChat(op: 'followLobby' | 'followSpectators', body: object) {
    const stop = follow(op, { ...body, watch: true }, () => {}, error => report(errorMessage(error)))
    return () => {
      stop()
      if (authenticated) void request(op, { ...body, watch: false }, 'socket').catch(() => {})
    }
  }
  const [snaps, set] = useState<Record<string, Snapshot>>({})
  const [observed, observe] = useState<Snapshot>()
  const [closed, close] = useState<string>()
  useLayoutEffect(() => {
    traces.current?.committed(snaps, observed)
  }, [snaps, observed])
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
    const trace = traces.current = socketTraces(() => pending.size)
    document.addEventListener('visibilitychange', trace.visibility)
    window.addEventListener('pagehide', trace.page)
    window.addEventListener('pageshow', trace.page)
    let delay = 1200
    let cancelRetry: (() => void) | undefined
    let deadline: number | undefined
    function pause() {
      // Only the transport pauses. Keep forms, selected cards and the
      // current table mounted until the replacement authorizes this view.
      handingOff = true
      ready = false
      authenticated = pointerSocket = undefined
      deadline ??= window.setTimeout(() => {
        deadline = undefined
        handingOff = false
        setOnline(false)
      }, 8000)
    }
    function endPause() {
      window.clearTimeout(deadline)
      deadline = undefined
      handingOff = false
    }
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
      let retiring = false
      let decodeReported = false
      function rejectSession() {
        if (stopped || rejected || socket !== ws) return
        rejected = true
        browserErrors.disconnected(ws)
        handshake('rejected')
      }
      ws.onopen = () => {
        if (stopped || socket !== ws) return
        sentSpeed.current = speed.current
        ws.send(JSON.stringify({ op: 'hello', protocol: 1, handoff: true, ...trace.hello(), user, accountId, token, playSpeed: speed.current }))
      }
      ws.onclose = (e) => {
        browserErrors.disconnected(ws)
        if (stopped || socket !== ws) return
        trace.disconnected(ws)
        const restart = e.code === 1012 && ready
        if (restart) pause()
        authenticated = pointerSocket = undefined
        ready = false
        if (e.code === 4001 || e.code === 1008 || e.code === 1009) endPause()
        if (!handingOff) setOnline(false)
        for (const [id, job] of pending) {
          if (job.retry === 'socket') {
            pending.delete(id)
            job.resolve(undefined)
            continue
          }
          if (!job.sent) continue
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
          const wait = (handingOff || e.code === 1012) && delay === 1200 ? 100 : delay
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
          if (notice && authenticated === ws && !decodeReported) {
            decodeReported = true
            const id = uid()
            void request('boardDecodeFailure', notice, 'socket', id).catch(() => {})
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
        if (msg.restart === true && authenticated === ws && ws.readyState === WebSocket.OPEN) {
          retiring = true
          trace.pause(ws)
          pause()
          browserErrors.disconnected(ws)
          // WS ordering places the fence after every already sent command.
          // The old peer delivers their outcomes before the restart close.
          ws.send(JSON.stringify({ restartAck: true }))
          return
        }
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
        if (msg.hello || msg.role) {
          setAdmin(msg.role === 'admin')
          setNeural(msg.neural === true)
        }
        const feed = adminFeed.current
        if (feed && msg.adminBoard?.brief.id === feed.match) {
          feed.receive(msg.adminBoard)
          trace.pushed(ws, msg.adminBoard)
        }
        if (feed && msg.adminClosed === feed.match) {
          feed.receive()
          trace.closed('adminSpectate', feed.match)
        }
        if (msg.hello) {
          browserErrors.connected(ws, msg.browserErrors === true)
          handshake('accepted')
          authenticated = ws
          connectionId = msg.connectionId
          trace.connected(ws, msg)
          setRelease(msg.release)
          setHeistProblem(msg.heistEdition === heistEdition ? undefined :
            (msg.heistEdition ?? 0) < heistEdition && msg.release?.live.number === 0
              ? 'This local server predates the current heist decks. Restart ./play, then reload the game.'
              : 'The server and this tab have different heist decks. Reload the game once the update finishes.')
          delay = 1200
          const resume = () => {
            if (stopped || rejected || retiring || authenticated !== ws || ws.readyState !== WebSocket.OPEN) return
            if (handingOff) handedOff(n => n + 1)
            endPause()
            pointerSocket = msg.livePointers ? ws : undefined
            if (pointerSocket && pointerMatch) ws.send(JSON.stringify({ pointerWatch: pointerMatch }))
            // Replaying a committed receipt returns its result alone. The
            // reauthorized board must arrive before that result frees input.
            resumeRequests(ws)
            setOnline((ready = true))
          }
          if (subscriptions.current.size) void Promise.all([...subscriptions.current].map(renew => renew())).then(resume)
          else resume()
        }
        if (msg.spectatorEvent) {
          const event = { ...msg.spectatorEvent, key: 'activity-' + nextEvent.current++ }
          setChatEvents(history => [...history.slice(-63), event])
        }
        if (msg.snapshot) {
          update(msg.snapshot)
          trace.pushed(ws, msg.snapshot)
        }
        if (msg.viewingClosed) {
          trace.closed('spectate', msg.viewingClosed)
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
      document.removeEventListener('visibilitychange', trace.visibility)
      window.removeEventListener('pagehide', trace.page)
      window.removeEventListener('pageshow', trace.page)
      traces.current = undefined
      endPause()
      ready = false
      authenticated = pointerSocket = undefined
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
    neural: !!user && admin && neural,
    followAdmin: (match: string, receive: (board?: Snapshot) => void, fail: (error: Error) => void) => {
      adminFeed.current = { match, receive }
      const stop = followBoard('adminSpectate', { match }, receive, fail)
      return () => {
        stop()
        adminFeed.current = undefined
        if (authenticated) void rpc('unfollow', { match }).catch(() => {})
      }
    },
    animation,
    version,
    online,
    handoffs,
    release,
    heistProblem: online ? heistProblem : undefined,
    lobby: currentLobby,
    chatEvents,
    lobbyReady: lobbySession > 0,
    lobbySession,
    // A subscription belongs to this socket. Don't put it in the command
    // retry queue or a reconnect could reopen chat outside the directory.
    followLobby: () => {
      if (!lobbySession || !user) return
      followingLobby.current = true
      const stop = followChat('followLobby', {})
      return () => {
        followingLobby.current = false
        stop()
        setLobby(l => ({ ...l, chat: undefined }))
      }
    },
    inspectRoom: (room: string, receive: (value?: RoomInfo) => void, fail: (error: Error) => void) => {
      inspection.current = { room, receive }
      const stop = follow<RoomInfo>('inspect', { room, watch: true }, value => { if (value) receive(value) }, fail)
      return () => {
        stop()
        inspection.current = undefined
        if (authenticated) void rpc('inspect', { room, watch: false }).catch(() => {})
      }
    },
    followSpectators: (room: string, receive: (feed: SpectatorRoom) => void) => {
      if (!lobbySession || !user) return
      spectators.current = { room, receive }
      const stop = followChat('followSpectators', { room })
      return () => {
        spectators.current = undefined
        stop()
      }
    },
    snaps,
    matchIssue, showMatchIssue,
    error,
    report,
    observed, closed,
    followTable: (match: string, fail: (error: Error) => void) => {
      watched.current = match
      return followBoard('watch', { match }, update, fail)
    },
    // Read the current seat after a receipt without starting another
    // subscription or adding a watch for an old route to the retry queue.
    recheckTable: async (match: string) => {
      const ws = authenticated
      if (!ws || watched.current !== match) return false
      const board = await request<Snapshot>('watch', { match }, 'socket')
      if (!board || ws !== authenticated || watched.current !== match) return false
      update(board)
      traces.current?.pushed(ws, board)
      return true
    },
    spectate: (target: WatchTarget, fail: (error: Error) => void) => {
      close(undefined)
      return followBoard('spectate', target, board => { if (board) update(board) }, fail)
    },
    unfollow: (match: string) => {
      observe(undefined)
      close(undefined)
      if (ready) void rpc('unfollow', { match }).catch(() => {})
    },
    watch: async (match: string) => {
      watched.current = match
      const ws = authenticated
      const board = await rpc<Snapshot>('watch', { match })
      update(board)
      if (ws) traces.current?.pushed(ws, board)
    },
  }
}
export type Connection = ReturnType<typeof useConnection>
