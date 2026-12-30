import type { ErrorInfo } from 'react'
import { MessageError } from '../engine/messageError.ts'
import { readRoute } from './routeUrl.ts'

// Read only the current screen, a possible game ID and an explicit replay
// step. Invite and replay keys can occur in fragments or old query fields.
function errorRoute(url: URL) {
  const path = readRoute(url)
  function game(route: string, match: string, params?: URLSearchParams) {
    if (match.length !== 24) return { route }
    const step = params?.get('step')
    return { route, match, step: step && /^\d{1,9}$/.test(step) ? Number(step) : undefined }
  }
  if (path.page === 'table') return path.replay
    ? game('replay', path.match, url.searchParams)
    : game(path.viewing ? 'spectate' : 'match', path.match)
  if (path.page === 'shared') return game('shared', path.match, url.searchParams)
  if (path.page === 'admin' && path.adminTable) return path.adminTable.mode === 'live'
    ? game('admin_live', path.adminTable.match)
    : game('admin_replay', path.adminTable.match, new URLSearchParams(url.hash.slice(1)))
  if (path.page === 'puzzles' && path.puzzlePage) return { route: 'puzzle_' + path.puzzlePage.section }
  return { route: path.page }
}

// A rejected command or a closed socket already has its own recovery path.
// Keep the original error text local, even if a caller didn't catch it.
export class RequestError extends Error {}

type Source = 'error' | 'rejection' | 'react' | 'decode' | 'reply'
type Frame = { module: string; line: number; column: number }
const maxFrames = 5
type Channel = Pick<WebSocket, 'readyState' | 'bufferedAmount' | 'send'>
const kinds = ['TypeError', 'RangeError', 'ReferenceError', 'SyntaxError', 'URIError', 'EvalError', 'AggregateError']

// Trust only scripts pinned by this page. The game's main module and lazy
// modules have separate content hashes, independent of the server release.
function gameScripts() {
  const scripts = new Map<string, string>()
  for (const tag of document.querySelectorAll<HTMLScriptElement>('script[type=module][src^="/static/"]')) {
    const src = tag.getAttribute('src')
    const pin = src?.match(/^\/static\/([a-f\d]{64})\.js$/)
    if (pin) scripts.set(location.origin + src, pin[1].slice(0, 12))
  }
  for (const tag of document.querySelectorAll<HTMLMetaElement>('meta[name^="module-"]')) {
    if (/^[a-f\d]{64}$/.test(tag.content))
      scripts.set(location.origin + '/modules/' + tag.name.slice(7) + '/' + tag.content + '.js', tag.content.slice(0, 12))
  }
  return scripts
}

// V8 uses "at function (URL:line:column)" or "at URL:line:column".
// WebKit and Firefox use "function@URL:line:column". Discard the rest,
// including function names, the message, URLs and nested error causes.
function locations(stack: string, scripts: Map<string, string>) {
  const frames: Frame[] = []
  for (const row of stack.slice(0, 8192).split('\n')) {
    const m = /^(?:\s*at (?:.* \()?|[^@\s]*@)(https?:\/\/[^\s?#()]+?)(?:\?retry=\d+)?:([1-9]\d{0,7}):([1-9]\d{0,7})\)?$/.exec(row)
    if (!m) continue
    const module = scripts.get(m[1]), line = Number(m[2]), column = Number(m[3])
    if (module && line <= 10_000_000 && column <= 10_000_000) frames.push({ module, line, column })
    if (frames.length === maxFrames) break
  }
  return frames
}

export function browserReporter(scripts = gameScripts, page = () => new URL(location.href)) {
  const seen = new Set<string>()
  let active: Channel | undefined
  function report(error: unknown, source: Source, origin?: Channel, request?: string, info?: ErrorInfo) {
    try {
      if (seen.size >= 4 || !(error instanceof Error) || error instanceof MessageError || error instanceof RequestError) return
      const pins = scripts()
      const frames = locations(error.stack ?? '', pins)
      if (!frames.length) return
      const kind = kinds.find(name => name === error.name) ?? 'Error'
      // The window's copy has only the original stack. Deduplicate before
      // adding the nearest components to a stack of React commit frames.
      const key = JSON.stringify([kind, frames])
      if (seen.has(key)) return
      seen.add(key)
      if (source === 'react' && info?.componentStack) {
        const tail = frames.splice(maxFrames - 2)
        for (const site of [...locations(info.componentStack, pins), ...tail]) {
          if (!frames.some(f => f.module === site.module && f.line === site.line && f.column === site.column))
            frames.push(site)
          if (frames.length === maxFrames) break
        }
      }
      const fault = { kind, source, ...errorRoute(page()), frames }
      // Only the handshaken socket knows the account. A reply from an old
      // connection must never be attributed to its replacement.
      if (active?.readyState === 1 && active.bufferedAmount < 4096 &&
          (origin === active || (!origin && !request))) {
        const related = (source === 'decode' || source === 'reply') && request && /^[a-f\d]{64}$/.test(request)
          ? request : undefined
        active.send(JSON.stringify({ browserError: { ...fault, request: related } }))
      } else void fetch('/browser-error', {
        method: 'POST', mode: 'same-origin', credentials: 'omit', referrerPolicy: 'no-referrer', redirect: 'error',
        headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(fault), keepalive: true,
      }).catch(() => {})
    } catch {
      // Reading a thrown object or sending a diagnostic can itself fail.
    }
  }
  return {
    report,
    reportReact(error: unknown, info: ErrorInfo) { report(error, 'react', undefined, undefined, info) },
    connected(socket: Channel, supported: boolean) { active = supported ? socket : undefined },
    disconnected(socket: Channel) { if (active === socket) active = undefined },
  }
}

export const browserErrors = browserReporter()
export const reportBrowserError = browserErrors.report

export function reportReactError(error: unknown, info: ErrorInfo) {
  browserErrors.reportReact(error, info)
  // Preserve React's normal reporting. A second window event is deduplicated.
  if (typeof reportError === 'function') reportError(error)
  else console.error(error)
}
