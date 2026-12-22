// Only the lifetime and delivery of a single peer belong to the game.
// The HTTP and WebSocket implementations own framing and backpressure.
import type { IncomingMessage, OutgoingHttpHeader } from 'node:http'
import type { WebSocket } from 'ws'
import type { accountOperation } from './accounts/operations.ts'
import type { CloseReason } from './telemetry.ts'

export type AdmittedRequest = Pick<IncomingMessage, 'headers' | 'method' | 'url' | 'complete'> & {
  client: {
    origin: string
    network: string
    // Only the private listener pipe supplies these origin-bound digests.
    access: { operation?: Exclude<ReturnType<typeof accountOperation>, 'other'>; session?: string; guest?: string }
  }
  body: Buffer
}
export type Request = IncomingMessage | AdmittedRequest
export interface Reply {
  statusCode: number
  setHeader(name: string, value: string | string[]): void
  getHeader(name: string): OutgoingHttpHeader | undefined
  end(body?: string): void
}
export interface NativeSocket {
  readyState: number
  close(code: number, reason: string): void
  once(event: 'close', handler: () => void): void
  deliver(raw: string, size: number, disposable: boolean): void
  abort(reason: CloseReason): void
}
export type GameSocket = WebSocket | NativeSocket
