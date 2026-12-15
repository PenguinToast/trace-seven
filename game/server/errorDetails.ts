import { fileURLToPath } from 'node:url'

// Both Bun isolates need the deeper stack at throw time. The default is ten.
const maxFrames = 128
if (process.env.OTEL_EXPORTER_OTLP_TRACES_ENDPOINT) Error.stackTraceLimit = maxFrames

// Values here also pass through the independent home telemetry filter. Treat
// even plain-looking words as private unless the application emits a literal.
const types = new Set([
  'Error', 'TypeError', 'RangeError', 'ReferenceError', 'SyntaxError', 'URIError', 'EvalError', 'AggregateError',
  'AbortError', 'TimeoutError', 'DOMException', 'SystemError', 'DatabaseError', 'Invalid', 'IncompatibleHeist',
  'InvalidInstall', 'InvalidPick', 'InvalidBreak', 'InvalidDiscard', 'MessageError', 'AccountError',
  'ReportMailRejected', 'Standby',
])
const codes = new Set([
  'ECONNREFUSED', 'ECONNRESET', 'ECONNABORTED', 'EHOSTUNREACH', 'ENETUNREACH', 'ETIMEDOUT', 'EPIPE',
  'EAI_AGAIN', 'ENOTFOUND', 'ENOSPC', 'ENOMEM', 'EMFILE', 'EACCES', 'EPERM', 'ENOENT', 'EADDRINUSE', 'EIO',
  'ERR_SOCKET_CLOSED', 'ERR_STREAM_DESTROYED', 'ERR_STREAM_WRITE_AFTER_END', 'ERR_INVALID_ARG_TYPE',
  'ERR_OUT_OF_RANGE', 'ERR_INVALID_STATE', 'ABORT_ERR',
])
const messages = new Set([
  'Unexpected archive worker reply', 'Archive worker did not initialize', 'Archive reader unavailable',
  'Archive worker timed out', 'Archive worker unavailable', 'Scorecard recovery failed', 'Concurrent archive read',
  'Replay exceeds 32 MiB. Open the final board or match log instead.',
  'Could not reproduce this save. The recorded match was preserved.', 'This recording is incomplete.',
  'This position was removed when the match was rewound.', 'The match was rewound. Reopen the log.',
  'The board changed. Select the action again.', 'The match is over', 'That action is unavailable',
  'Seat disconnected', 'Table unavailable', 'This is no longer your current heist.', 'This heist has already ended.',
  'This choice changed after an update. Refresh the board and choose again.',
  'Missing playable state', 'Missing live decision', 'Missing decision state', 'Invalid rules continuation',
  'Unsupported game decision', 'Invalid state delta', 'Invalid stored board', 'Invalid recorded log',
  'Invalid recorded move', 'Invalid recorded message', 'Inconsistent recorded log', 'Inconsistent recorded decisions',
  'Saved deal does not match the position', 'Unsupported rule state', 'Invalid action source',
  'Invalid action interruption', 'Invalid lesson opening', 'Invalid system card', 'Invalid system location',
  'Missing raid system', 'Missing Audit project', 'Timed out waiting for writable PostgreSQL',
  'Connection terminated unexpectedly', 'Connection terminated', 'Connection terminated due to connection timeout',
  'Query read timeout', 'deadlock detected', 'canceling statement due to statement timeout',
  'could not serialize access due to concurrent update', 'Maximum call stack size exceeded',
  'Maximum call stack size exceeded.', 'Invalid array length', 'Unexpected end of JSON input',
  'Cannot convert undefined or null to object', 'fetch failed', 'socket hang up',
  'The operation timed out.', 'The operation was aborted.',
])

// Preserve the actual Node/Bun frame text, including library and runtime
// locations. Reject eval, arguments, remote URLs, query strings and other paths.
const game = new URL('../', import.meta.url)
const roots = ['/srv/netrunner/game/', 'file:///srv/netrunner/game/', fileURLToPath(game), game.href]
const caller = /^(?:(?:new|get|set) )?(?:[\w$#.]+|<anonymous>)(?:\.<anonymous>)?(?: \[as [\w$]+\])?$/
function safeFrame(line: string) {
  if (!line.startsWith('    at ') || /[^\x20-\x7e]|\.\./.test(line)) return false
  if (/[0-9a-f]{24,}|[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}/i.test(line) ||
      /eyJ|ghp_|github_pat_|sk_live_|AKIA|ASIA|xoxb-|xoxp-/.test(line)) return false
  let location = line.slice(7).replace(/^async /, '')
  const open = location.indexOf(' (')
  if (open >= 0) {
    const name = location.slice(0, open)
    if (!location.endsWith(')') || !(caller.test(name) || name === 'module code' || name === 'global code')) return false
    location = location.slice(open + 2, -1)
  }
  if (/^(?:native|<anonymous>|index \d{1,6})$/.test(location)) return true
  if (/^(?:(?:node|bun):[\w.-]+(?:\/[\w.-]+)*|native):\d{1,8}:\d{1,8}$/.test(location)) return true
  const root = roots.find(path => location.startsWith(path))
  return root && /^(?:@?[\w.+-]+[/\\])*[\w.-]+\.[cm]?[jt]s:\d{1,8}:\d{1,8}$/.test(location.slice(root.length))
}

// Tempo truncates individual attributes at 2048 bytes. Only ASCII frames
// pass safeFrame, so string length here is the exact UTF-8 size.
export const stackKeys = Array.from({ length: 8 }, (_, i) => i ? 'exception.stacktrace.' + (i + 1) : 'exception.stacktrace')

export function errorDetails(error: unknown): Record<string, string | number> {
  const details: Record<string, string | number> = { 'exception.type': 'Unknown', stack_incomplete: 1 }
  try {
    if (!(error instanceof Error)) return details
    const type = error.constructor.name
    const { name, message } = error
    details['exception.type'] = type !== 'Error' && types.has(type) ? type : types.has(name) ? name : 'Error'
    const code = (error as NodeJS.ErrnoException).code
    if (typeof code === 'string') {
      const sqlState = type === 'DatabaseError' && /^(?:[0-9]{2}|XX|HV|F0|P0)[A-Z0-9]{3}$/.test(code)
      if (sqlState || codes.has(code)) details['exception.code'] = code
    }
    if (messages.has(message)) details['exception.message'] = message

    // A multiline message can itself contain convincing stack frames.
    const stack = error.stack
    if (typeof stack !== 'string' || typeof message !== 'string' || typeof name !== 'string' || /[\r\n]/.test(name)) return details
    const header = message.includes('\n') ? name + ': ' + message : ''
    if (header && !stack.startsWith(header)) return details
    const start = stack.indexOf('\n', header.length) + 1
    if (!start) return details
    const end = start + 2 * 16384
    const lines = stack.slice(start, end).split(/\r?\n/)
    if (stack.length > end) lines.pop()
    else if (lines.length < maxFrames) delete details.stack_incomplete
    let part = 0
    let frames = ''
    for (const line of lines) {
      if (line.length > 2048 || !safeFrame(line)) {
        details.stack_incomplete = 1
        continue
      }
      if (frames && frames.length + line.length + 1 > 2048) {
        details[stackKeys[part++]] = frames
        frames = ''
        if (part === stackKeys.length) {
          details.stack_incomplete = 1
          break
        }
      }
      frames += (frames ? '\n' : '') + line
    }
    if (frames) details[stackKeys[part]] = frames
  } catch { /* A thrown value or a custom stack formatter may have hostile getters. */ }
  return details
}
