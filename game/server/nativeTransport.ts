// Private worker pipe for the Rust listener. No local TCP endpoint, proxy
// headers, JSON envelopes around boards, or credentials in the command line.
// Each frame is (payload length u32 LE, stream id u32 LE, kind u8, payload).
import { EventEmitter } from 'node:events'
import { archiveOperations } from './archiveCommands.ts'
import { routeFrame } from './commands.ts'
import type { AdmittedRequest, NativeSocket, Reply } from './channel.ts'
import type { CloseReason, GameTelemetry, HttpRoute } from './telemetry.ts'
import type { Handlers } from './transport.ts'
import { socketQueue } from './socketQueue.ts'
import { isRecord } from './validation.ts'

const ready = 1, shutdown = 2, account = 3, result = 4, httpSample = 5, upgrade = 6
const opened = 10, message = 11, pointer = 12, closed = 13
const sendText = 20, disposableText = 21, close = 22, abort = 23, complete = 24
const databaseRequest = 30, databaseResponse = 31, checkActive = 32, active = 33

function write(kind: number, id: number, data: string | Buffer, length = Buffer.byteLength(data), done?: () => void) {
  const frame = Buffer.allocUnsafe(9 + length)
  frame.writeUInt32LE(length)
  frame.writeUInt32LE(id, 4)
  frame[8] = kind
  const written = typeof data === 'string' ? frame.write(data, 9) : data.copy(frame, 9)
  if (written !== length) throw Error('Incorrect worker frame length')
  process.stdout.write(frame, done)
}

const queries = new Map<number, { resolve(value: string): void; active?: () => boolean }>()
let nextQuery = 0
export function query(value: object, active?: () => boolean) {
  const raw = JSON.stringify(value)
  return new Promise<string>(resolve => {
    nextQuery = (nextQuery + 1) >>> 0
    queries.set(nextQuery, { resolve, active })
    write(databaseRequest, nextQuery, raw)
  })
}

class Peer extends EventEmitter implements NativeSocket {
  id: number
  dispatch: ReturnType<typeof socketQueue>
  readyState = 1
  buffered = 0

  constructor(id: number, request: AdmittedRequest, handlers: Handlers, pending: Set<Promise<void>>) {
    super()
    this.id = id
    this.dispatch = socketQueue(handlers, this, request, pending)
  }
  close(code: number, reason: string) {
    if (this.readyState !== 1) return
    this.readyState = 2
    const data = Buffer.allocUnsafe(2 + Buffer.byteLength(reason))
    data.writeUInt16LE(code)
    data.write(reason, 2)
    write(close, this.id, data)
  }
  abort(reason: CloseReason) {
    this.readyState = 2
    write(abort, this.id, reason)
  }
  deliver(raw: string, size: number, disposable: boolean) {
    // Rust separately charges bytes until the actual socket flush. Bound
    // the pipe too, even if the listener stops reading during a broadcast.
    const pending = process.stdout.writableLength
    // One pipe read can coalesce a pointer and its clear before either flushes.
    if (disposable && (this.buffered >= 4096 || pending >= 64 * 1024 * 1024)) return
    if (size + this.buffered > 40 * 1024 * 1024 || size + pending > 72 * 1024 * 1024)
      return this.abort('backpressure')
    this.buffered += size
    // The publisher counted UTF-8 bytes once for all tabs on this seat.
    write(disposable ? disposableText : sendText, this.id, raw, size, () => { this.buffered -= size })
  }
}

function decode(data: Buffer): AdmittedRequest {
  const end = 4 + data.readUInt32LE()
  const info = JSON.parse(data.toString('utf8', 4, end))
  return { ...info, body: data.subarray(end), complete: true }
}

async function http(handlers: Handlers, id: number, req: AdmittedRequest) {
  const arrived = performance.now()
  const headers = new Map<string, string | string[]>()
  const trace = handlers.telemetry.startHttp?.(req.method, req.url!.split('?')[0], arrived)
  const res: Reply = {
    statusCode: 200,
    setHeader(name, value) { headers.set(name.toLowerCase(), value) },
    getHeader(name) { return headers.get(name.toLowerCase()) },
    end(body = '') {
      const lines = [...headers].flatMap(([name, value]) =>
        (Array.isArray(value) ? value : [value]).map(s => [name, s]))
      write(result, id, JSON.stringify([res.statusCode, lines]) + '\n' + body)
    },
  }
  if (trace) await trace.run(() => handlers.http(req, res))
  else await handlers.http(req, res)
  handlers.telemetry.http(req.method, 'api', res.statusCode, performance.now() - arrived, trace)
}

function receive(dispatch: (kind: number, id: number, data: Buffer) => void) {
  // Keep fragmented large requests linear. A subarray of the input must
  // remain valid until the owning account request or socket is released.
  const header = Buffer.allocUnsafe(9)
  let at = 0, data: Buffer | undefined
  process.stdin.on('data', (chunk: Buffer) => {
    let off = 0
    while (off < chunk.length) {
      if (!data) {
        const count = chunk.copy(header, at, off, off + 9 - at)
        at += count
        off += count
        if (at !== 9) return
        const size = header.readUInt32LE()
        if (size > 8 * 1024 * 1024) throw Error('Oversized listener frame')
        data = Buffer.allocUnsafe(size)
        at = 0
      }
      const count = chunk.copy(data, at, off, off + data.length - at)
      at += count
      off += count
      if (at === data.length) {
        dispatch(header[8], header.readUInt32LE(4), data)
        data = undefined
        at = 0
      }
    }
  })
  // The listener owns the public socket. Do not retain database leases
  // after it dies, even if a request was in flight.
  process.stdin.on('end', () => process.exit(1))
}

export async function attach(handlers: Handlers) {
  const { telemetry } = handlers
  const sockets = new Map<number, Peer>()
  const pending = new Set<Promise<void>>()
  function track(job: Promise<void>) {
    pending.add(job)
    void job.then(() => pending.delete(job))
  }

  function frame(ws: Peer, kind: number, raw: string) {
    let value: unknown
    try { value = JSON.parse(raw) } catch { /* Reject in order at dispatch. */ }
    if (kind === pointer) {
      if (isRecord(value) && handlers.owner(ws)) handlers.pointer(ws, value)
      return
    }
    ws.dispatch(raw, value, routeFrame(value), () => {
      write(complete, ws.id, handlers.owner(ws) ? '\x01' : '\x00')
    })
  }

  await handlers.onBound()
  receive((kind, id, data) => {
    switch (kind) {
      case opened:
        sockets.set(id, new Peer(id, decode(data), handlers, pending))
        return
      case message:
      case pointer:
        frame(sockets.get(id)!, kind, data.toString())
        return
      case closed: {
        const ws = sockets.get(id)!
        sockets.delete(id)
        ws.readyState = 3
        telemetry.socketClosed(data.toString() as CloseReason)
        ws.emit('close')
        handlers.close(ws)
        return
      }
      case account:
        track(http(handlers, id, decode(data)))
        return
      case checkActive:
        // Check the current socket immediately. The ordered queue is
        // waiting for this transaction, so enqueuing would deadlock.
        write(active, id, Buffer.from([queries.get(id)?.active?.() ? 1 : 0]))
        return
      case databaseResponse:
        queries.get(id)!.resolve(data.toString())
        queries.delete(id)
        return
      case httpSample: {
        const [method, route, status, ms]: [string, HttpRoute, number, number] = JSON.parse(data.toString())
        telemetry.http(method, route, status, ms)
        return
      }
      case upgrade:
        telemetry.socketUpgrade(data.toString() as Parameters<GameTelemetry['socketUpgrade']>[0])
        return
      case shutdown:
        process.emit('SIGTERM', 'SIGTERM')
        return
      default: throw Error('Unknown listener frame')
    }
  })
  write(ready, 0, JSON.stringify(Object.keys(archiveOperations)))
  return async (gameQueue: Promise<void>) => {
    await Promise.all([gameQueue, ...pending])
    await Promise.all([...sockets.values()].map(ws => new Promise<void>(resolve => {
      ws.once('close', resolve)
      ws.close(1012, 'Server restarting')
    })))
  }
}
