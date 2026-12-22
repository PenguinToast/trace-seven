import type { IncomingMessage } from 'node:http'
import type { Request } from './channel.ts'
import { isIP } from 'node:net'

// Each public hostname reaches the same loopback proxy. Only configured
// origins may be used for cookies, account links and WebSocket upgrades.
export const publicOrigin = process.env.PUBLIC_ORIGIN || undefined
const aliases = process.env.PUBLIC_ORIGIN_ALIASES
if (aliases && !publicOrigin) throw Error('PUBLIC_ORIGIN_ALIASES requires PUBLIC_ORIGIN')
export const publicOrigins: readonly string[] = publicOrigin
  ? [publicOrigin, ...(aliases ? aliases.split(',').map(value => value.trim()) : [])]
  : []
const originsByHost = new Map<string, string>()
for (const value of publicOrigins) {
  const url = new URL(value)
  if (url.origin !== value || url.protocol !== 'https:' || !/^[a-z0-9.-]+$/.test(url.hostname))
    throw Error('Public origins must be exact HTTPS origins with no trailing slash')
  originsByHost.set(url.host, value)
}
export const host = process.env.HOST || '127.0.0.1'
if (!['127.0.0.1', '::1'].includes(host))
  throw Error('Bind HOST to loopback. For remote play configure PUBLIC_ORIGIN and a local HTTPS proxy.')
if (publicOrigin && process.geteuid?.() === 0)
  throw Error('Run the public game under a dedicated unprivileged account.')

function realIP(req: IncomingMessage) {
  const ip = req.headers['x-real-ip']
  if (typeof ip !== 'string' || ip.includes('%') || !isIP(ip)) return
  return isIP(ip) === 6 ? new URL('http://[' + ip + ']').hostname : ip
}

// Also checked before accepting a WebSocket upgrade and before setting cookies.
export function accountOrigin(req: Request): string | undefined {
  if ('body' in req) return req.client.origin
  if (!['127.0.0.1', '::1', '::ffff:127.0.0.1'].includes(req.socket.remoteAddress || '')) return
  const authority = req.headers.host
  if (req.headersDistinct.host?.length !== 1 || !authority) return
  if (publicOrigin) {
    if (req.headers['x-forwarded-proto'] === 'https' && realIP(req))
      return originsByHost.get(authority)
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
  return publicOrigin ? realIP(req)! : req.socket.remoteAddress!
}

// Count one public IPv4 address or IPv6 /64. realIP normalizes IPv6
// through URL, including brackets and compressed zero groups.
export function clientNetwork(req: Request): string {
  if ('body' in req) return req.client.network
  const ip = clientAddress(req)
  if (!ip.startsWith('[')) return ip
  const [a, b] = ip.slice(1, -1).split('::')
  const first = a ? a.split(':') : []
  const last = b ? b.split(':') : []
  const words = [...first, ...Array<string>(8 - first.length - last.length).fill('0'), ...last]
  if (words.slice(0, 6).join(':') === '0:0:0:0:0:ffff') {
    const bytes = words.slice(6).map(word => parseInt(word, 16))
    return bytes.flatMap(word => [word >> 8, word & 255]).join('.')
  }
  return words.slice(0, 4).join(':') + '::/64'
}
