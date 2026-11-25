import type { IncomingMessage } from 'node:http'
import { isIP, type Socket } from 'node:net'

// A public instance has exactly one TLS origin and one trusted proxy hop.
// Never infer a public origin or a client identity from an arbitrary Host
// or a chain of client-supplied forwarding headers.
export const publicOrigin = process.env.PUBLIC_ORIGIN || undefined
export const host = process.env.HOST || '127.0.0.1'
const writerConnections = new WeakSet<Socket>()
export function trustWriterConnection(socket: Socket) {
  writerConnections.add(socket)
}
if (!['127.0.0.1', '::1'].includes(host))
  throw Error('Bind HOST to loopback. For remote play configure PUBLIC_ORIGIN and a local HTTPS proxy.')
if (publicOrigin && process.geteuid?.() === 0)
  throw Error('Run the public game under a dedicated unprivileged account.')
const external = publicOrigin && new URL(publicOrigin)
if (
  external &&
  (external.origin !== publicOrigin ||
    external.protocol !== 'https:' ||
    !/^[a-z0-9.-]+$/.test(external.hostname))
)
  throw Error('PUBLIC_ORIGIN must be one canonical HTTPS origin with no trailing slash')

function realIP(req: IncomingMessage) {
  const ip = req.headers['x-real-ip']
  if (typeof ip !== 'string' || ip.includes('%') || !isIP(ip)) return
  return isIP(ip) === 6 ? new URL('http://[' + ip + ']').hostname : ip
}

// Also checked before accepting a WebSocket upgrade and before setting cookies.
export function accountOrigin(req: IncomingMessage): string | undefined {
  if (!writerConnections.has(req.socket) && !['127.0.0.1', '::1', '::ffff:127.0.0.1'].includes(req.socket.remoteAddress || '')) return
  const authority = req.headers.host
  if (req.headersDistinct.host?.length !== 1 || !authority) return
  if (external) {
    if (authority === external.host && req.headers['x-forwarded-proto'] === 'https' && realIP(req))
      return external.origin
  } else {
    if (
      Object.keys(req.headers).some(
        (k) => k === 'forwarded' || k === 'x-real-ip' || k.startsWith('x-forwarded-'),
      )
    )
      return
    const port = req.socket.localPort === 80 ? '' : ':' + req.socket.localPort
    if (['localhost', '127.0.0.1', '[::1]'].some((name) => authority === name + port))
      return 'http://' + authority
  }
}

// Only called for requests which passed accountOrigin.
export function clientAddress(req: IncomingMessage): string {
  return external ? realIP(req)! : req.socket.remoteAddress!
}
