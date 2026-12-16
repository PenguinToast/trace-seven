import { createServer, type IncomingMessage, type ServerResponse } from 'node:http'
import { WebSocket, WebSocketServer } from 'ws'
import { accountOrigin, clientAddress, host, publicOrigin } from './network.ts'
import { isAssetPath, securityHeaders, serveAsset } from './files.ts'
import type { CloseReason, GameTelemetry } from './telemetry.ts'
import { routeFrame, type FrameRoute } from './commands.ts'
import { isRecord, type Fields } from './validation.ts'
import { traceDisconnected } from './tracing.ts'

// Keep the accounting itself bounded. Expired buckets are at the front;
// active clients keep their budget even if they reconnect or open more tabs.
export function budget(burst: number, perSecond: number) {
  const clients = new Map<string, { at: number; tokens: number }>()
  return (key: string, cost = 1, now = performance.now()) => {
    for (const [id, b] of clients) {
      if (now - b.at < (1000 * burst) / perSecond) break
      clients.delete(id)
    }
    const old = clients.get(key)
    if (!old && clients.size >= 8192) return false
    const tokens = old ? Math.min(burst, old.tokens + ((now - old.at) * perSecond) / 1000) : burst
    if (tokens < cost) return false
    clients.delete(key)
    clients.set(key, { at: now, tokens: tokens - cost })
    return true
  }
}

// A forced termination usually surfaces as 1006. Keep its cause until the
// single close event, and never export the peer's free-form code or text.
const forced = new WeakMap<WebSocket, CloseReason>()
function terminate(ws: WebSocket, reason: CloseReason) {
  if (ws.readyState === WebSocket.OPEN) forced.set(ws, reason)
  ws.terminate()
}
function closeClass(code: number): CloseReason {
  switch (code) {
    case 1000:
    case 1001:
    case 1005: return 'normal'
    case 1006: return 'abnormal'
    case 1008: return 'policy'
    case 1012: return 'restart'
    case 1013: return 'retry'
    case 4001: return 'session'
    case 1002:
    case 1003:
    case 1007:
    case 1009: return 'protocol'
    default: return 'other'
  }
}

// Only signed-in players have a session deadline. HTTP can renew it.
const deadlines = new WeakMap<WebSocket, number>()

// Closing the connection cancels its timer, but an accepted move still
// needs the credential deadline until it submits COMMIT.
export function sessionUnexpired(ws: WebSocket) {
  return Date.now() < (deadlines.get(ws) ?? Infinity)
}

export function socketActive(ws: WebSocket) {
  if (ws.readyState !== WebSocket.OPEN) return false
  if (sessionUnexpired(ws)) return true
  ws.close(4001, 'Session expired')
  return false
}

export function extendSocket(ws: WebSocket, expiresAt: number) {
  if (expiresAt > (deadlines.get(ws) ?? Infinity)) deadlines.set(ws, expiresAt)
}

export function expireSocket(ws: WebSocket, expiresAt: number) {
  deadlines.set(ws, expiresAt)
  let timer: NodeJS.Timeout | undefined
  const check = () => {
    // Timeouts accept at most a signed 32-bit millisecond delay.
    if (socketActive(ws)) timer = setTimeout(check, Math.min(deadlines.get(ws)! - Date.now(), 2 ** 31 - 1)).unref()
  }
  ws.once('close', () => clearTimeout(timer))
  check()
}

const MiB = 1024 * 1024
let sending = 0
export function send(ws: WebSocket, value: unknown) {
  if (!socketActive(ws)) return
  const raw = JSON.stringify(value)
  sendEncoded(ws, raw, Buffer.byteLength(raw))
}

export function sendEncoded(ws: WebSocket, raw: string, size: number, disposable = false) {
  if (disposable && (ws.bufferedAmount || sending >= 64 * MiB)) return
  if (!socketActive(ws)) return
  // One replay can be large. Don't retain more tapes for slow readers.
  if (size + ws.bufferedAmount > 40 * MiB || size + sending > 72 * MiB) {
    terminate(ws, 'backpressure')
    return
  }
  sending += size
  ws.send(raw, () => {
    sending -= size
  })
}

type Handlers = {
  telemetry: GameTelemetry
  onBound: () => Promise<void>
  http: (req: IncomingMessage, res: ServerResponse) => Promise<void>
  enqueue: (work: FrameRoute['work'], fn: () => Promise<void>) => Promise<void>
  message: (ws: WebSocket, req: IncomingMessage, raw: string, frame: unknown) => Promise<void>
  pointer: (ws: WebSocket, frame: Fields) => void
  close: (ws: WebSocket) => void
  owner: (ws: WebSocket) => string | undefined
}

export async function listen(port: number, handlers: Handlers) {
  const assets = budget(600, 70)
  const api = budget(60, 5)
  const upgrades = budget(20, 1)
  const messages = budget(publicOrigin ? 150 : 600, publicOrigin ? 30 : 200)
  const pointers = budget(180, 90)
  const awaitingHello = new Set<WebSocket>()
  const accountRequests = new Set<Promise<void>>()
  let accepting = false
  let streams = 0
  const server = createServer(
    {
      maxHeaderSize: 8192,
      headersTimeout: 10000,
      requestTimeout: 30000,
      connectionsCheckingInterval: 5000,
    },
    (req, res) => {
      const arrived = performance.now()
      const url = (req.url || '').split('?')[0]
      const account = url.startsWith('/api/')
      const route = account ? 'api' : url === '/healthz' ? 'health' : isAssetPath(url) ? 'asset' : 'other'
      const trace = account ? handlers.telemetry.startHttp?.(req.method, url, arrived) : undefined
      const observe = () => {
        res.off('finish', observe)
        res.off('close', observe)
        handlers.telemetry.http(req.method, route, res.writableFinished ? res.statusCode : 0, performance.now() - arrived, trace)
      }
      res.once('finish', observe)
      res.once('close', observe)
      securityHeaders(res, !!publicOrigin)
      if (!accepting) {
        res.writeHead(503, { Connection: 'close', 'Retry-After': '1' }).end()
        return
      }
      const origin = accountOrigin(req)
      if (!origin || (req.headers.origin !== undefined && req.headers.origin !== origin)) {
        res.writeHead(403, { Connection: 'close', 'Content-Type': 'application/json' })
        res.end('{"error":"Invalid request origin."}')
        return
      }
      if (!(account ? api : assets)(clientAddress(req))) {
        res.writeHead(429, { Connection: 'close', 'Retry-After': '1', 'Content-Type': 'application/json' })
        res.end('{"error":"Too many requests. Please wait."}')
        return
      }
      if (account) {
        // Account work may outlive its HTTP connection if the browser disconnects.
        const request = trace ? trace.run(() => handlers.http(req, res)) : handlers.http(req, res)
        accountRequests.add(request)
        void request.finally(() => accountRequests.delete(request))
      } else if (url === '/healthz' && (req.method === 'GET' || req.method === 'HEAD')) {
        res.writeHead(200, { 'Content-Type': 'text/plain' }).end('ok')
      } else if (streams >= 128) {
        res.writeHead(503, { Connection: 'close', 'Retry-After': '1' }).end()
      } else {
        streams++
        void serveAsset(req, res, url, origin).finally(() => {
          streams--
        })
      }
    },
  )
  server.maxRequestsPerSocket = 500
  server.timeout = 45000

  const sockets = new WebSocketServer({
    noServer: true,
    perMessageDeflate: false,
    maxPayload: 65536,
  })
  server.on('upgrade', (req, socket, head) => {
    if (!accepting) {
      handlers.telemetry.socketUpgrade('unavailable')
      socket.end('HTTP/1.1 503 Service Unavailable\r\nConnection: close\r\n\r\n')
      return
    }
    const origin = accountOrigin(req)
    if (req.url !== '/' || !origin || req.headers.origin !== origin) {
      handlers.telemetry.socketUpgrade('origin')
      socket.end('HTTP/1.1 403 Forbidden\r\nConnection: close\r\nContent-Length: 0\r\n\r\n')
      return
    }
    const address = clientAddress(req)
    // Limit the cost of new handshakes without counting established players
    // against other players on this pod or sharing the same network.
    const full = awaitingHello.size >= 16
    if (full || !upgrades(address)) {
      handlers.telemetry.socketUpgrade(full ? 'capacity' : 'rate_limit')
      socket.end('HTTP/1.1 429 Too Many Requests\r\nConnection: close\r\nContent-Length: 0\r\n\r\n')
      return
    }
    // Leave ws in charge of malformed handshakes and its HTTP error response.
    const failed = () => handlers.telemetry.socketUpgrade('protocol')
    socket.once('close', failed)
    sockets.handleUpgrade(req, socket, head, ws => {
      socket.off('close', failed)
      accept(ws, req, address)
    })
  })

  const queued = new Set<Promise<void>>()
  let archivePending = 0
  function accept(ws: WebSocket, req: IncomingMessage, address: string) {
    handlers.telemetry.socketUpgrade('accepted')
    awaitingHello.add(ws)
    let pending = 0
    let prior: { done: Promise<void>; op: FrameRoute['op'] } | undefined
    let archiveOnSocket = 0
    let alive = true
    const hello = setTimeout(() => {
      if (!handlers.owner(ws)) terminate(ws, 'hello_timeout')
    }, 10000)
    const heartbeat = setInterval(() => {
      if (!alive) return terminate(ws, 'heartbeat_timeout')
      alive = false
      ws.ping()
    }, 30000)
    ws.on('pong', () => {
      // One reply to our own heartbeat is expected from each live socket.
      // Only unsolicited control frames consume the shared message budget.
      if (alive && !messages(address)) return terminate(ws, 'rate_limit')
      alive = true
    })
    ws.on('ping', () => {
      if (!messages(address)) terminate(ws, 'rate_limit')
    })
    ws.on('error', () => ws.terminate())
    ws.on('close', code => {
      handlers.telemetry.socketClosed(forced.get(ws) ?? closeClass(code))
      clearTimeout(hello)
      clearInterval(heartbeat)
      awaitingHello.delete(ws)
      handlers.close(ws)
    })
    ws.on('message', (raw, binary) => {
      if (!accepting || ws.readyState !== WebSocket.OPEN) return
      // Tiny, unacknowledged pointer frames have their own address budget.
      // They never wait behind a command or consume a move's queue slot.
      let frame: unknown
      if (!binary && Buffer.isBuffer(raw) && raw.length <= 512 && handlers.owner(ws)) {
        try { frame = JSON.parse(raw.toString()) } catch { /* Reject below. */ }
        if (isRecord(frame) && !('op' in frame) && !('id' in frame) &&
            ('pointer' in frame || 'pointerWatch' in frame)) {
          if (pointers(address)) handlers.pointer(ws, frame)
          return
        }
      }
      const full = pending >= 12 || queued.size >= 128
      if (binary || full || !messages(address)) {
        forced.set(ws, binary ? 'protocol' : full ? 'capacity' : 'rate_limit')
        ws.close(1008, 'Invalid or excessive requests')
        return
      }
      const wire = raw.toString()
      try { frame ??= JSON.parse(wire) } catch { /* Reject in order at dispatch. */ }
      const { op, work } = routeFrame(frame)
      const owner = handlers.owner(ws)
      // Reserve half the slots for live work, including when a socket
      // pipelines commands behind an archive read.
      const behindArchive = work === 'archive' || archiveOnSocket > 0
      if (behindArchive && archivePending >= 64) {
        forced.set(ws, 'capacity')
        ws.close(1013, 'Server busy. Please reconnect.')
        return
      }
      if (work === 'archive') archiveOnSocket++
      if (behindArchive) archivePending++
      pending++
      const arrived = performance.now()
      const run = handlers.telemetry.queued(work, async () => {
        try {
          handlers.telemetry.queueWait(performance.now() - arrived, work)
          if (ws.readyState === WebSocket.OPEN) await handlers.message(ws, req, wire, frame)
          else traceDisconnected(op, owner, frame)
        } finally {
          if (awaitingHello.has(ws) && handlers.owner(ws)) {
            awaitingHello.delete(ws)
            clearTimeout(hello)
          }
          pending--
          if (work === 'archive') archiveOnSocket--
          if (behindArchive) archivePending--
        }
      }, prior?.op)
      // Wait for this socket's prior reply *outside* either shared queue.
      const submit = () => handlers.enqueue(work, run)
      const done = prior ? prior.done.then(submit) : submit()
      prior = { done, op }
      queued.add(done)
      void done.then(() => {
        queued.delete(done)
        if (prior?.done === done) prior = undefined
      })
    })
  }
  await new Promise<void>((resolve, reject) => {
    server.once('error', reject)
    const ready = () => {
      server.removeListener('error', reject)
      resolve()
    }
    server.listen(port, host, ready)
  })
  // Publish only after binding. Keep readiness and game traffic gated together.
  await handlers.onBound()
  accepting = true
  console.log('Netrunner • http://' + (host === '::1' ? '[::1]' : host) + ':' + (server.address() as { port: number }).port)
  return async (gameQueue: Promise<void>) => {
    accepting = false
    const closed = new Promise<void>(resolve => server.close(() => resolve()))
    await Promise.all([gameQueue, ...queued, ...accountRequests])
    // Send replies for accepted moves before asking players to reconnect.
    const seatsClosed = new Promise<void>(resolve => sockets.close(() => resolve()))
    for (const ws of sockets.clients) {
      if (ws.readyState === WebSocket.OPEN) forced.set(ws, 'restart')
      ws.close(1012, 'Server restarting')
    }
    await Promise.all([closed, seatsClosed])
  }
}
