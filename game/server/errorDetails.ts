import { fileURLToPath } from 'node:url'

// Both Bun isolates need the deeper stack at throw time. The default is ten.
const maxFrames = 128
if (process.env.OTEL_EXPORTER_OTLP_TRACES_ENDPOINT) Error.stackTraceLimit = maxFrames

// Types and codes also pass through the independent home telemetry filter.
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

// Keep prose and unfamiliar error messages. Remove credentials before cutting
// attributes so a field boundary cannot hide the label or split a secret.
export const messageKeys = Array.from({ length: 4 }, (_, i) => i ? 'exception.message.' + (i + 1) : 'exception.message')
const mask = '[REDACTED]'
const maxInput = 32768

function credentials() {
  const values = new Set<string>()
  for (const name of Object.keys(process.env)) {
    if (!/(?:^|_)(?:SECRET|TOKEN|PASS(?:WORD|WD)?|PGPASSWORD|PRIVATE_KEY|API_KEY|ACCESS_KEY(?:_ID)?|COOKIE_KEY)$/i.test(name)) continue
    const value = process.env[name]
    if (value) values.add(value)
  }
  const password = URL.parse(process.env.DATABASE_URL ?? '')?.password
  if (password) {
    values.add(password)
    try { values.add(decodeURIComponent(password)) } catch { /* Keep the encoded spelling. */ }
  }
  return [...values].sort((a, b) => b.length - a.length)
}

function opaque(word: string) {
  // Grant IDs, session cookies, signatures and hashes. Lowercase hyphenated
  // prose and long repeated characters don't generally have this shape.
  if (/^[a-f0-9]{24,128}$/i.test(word)) return true
  const grant = word.length === 24 || word.length === 32 || word.length === 43
  return /[a-z]/.test(word) && /[A-Z]/.test(word) && (/\d/.test(word) || (grant && /(?:[A-Z].*){4}/.test(word))) &&
    new Set(word).size >= 10
}

const sensitiveKey = String.raw`(?:[\w.-]{0,48}?(?:password|passphrase|passwd|pwd|secret|token|signature|credential|session(?:[-_]?id)?|cookie|authorization|(?:private|access|api|signing|watch|full|replay|puzzle|secret)[-_]?key|recovery[-_]?code|code[-_]?verifier)|key|auth|proof|netrunner|__Host-(?:netrunner|trace7-(?:guest|google-flow|google-proof)))`
const assignments = new RegExp(String.raw`(\b${sensitiveKey}["']?\s*[:=]\s*|\bpassword[ \t]+(?=['"])|\b(?:password|passphrase|secret|api key|access token)[ \t]+is[ \t]+(?=["']|[^\s,;]*[\d_!@%+=-]))("(?:\\[\s\S]|[^"\\])*"?|'(?:\\[\s\S]|''|[^'\\])*'?|[^\s,;&}]+)`, 'gi')
// A library may quote an entire JSON document inside its error. Match
// the same escaping depth at both ends, even if the password contains quotes.
const embedded = new RegExp(String.raw`((?<!\\)(\\{1,15})"${sensitiveKey}\2"\s*:\s*\2")[\s\S]*?((?<!\\)\2"|$)`, 'gi')
function redact(input: string) {
  let text = input
  for (const value of credentials()) {
    if (text.includes(value)) text = text.replaceAll(value, mask)
  }
  return text
    .replace(/\r\n?/g, '\n')
    .replace(/[\x00-\x08\x0b-\x1f\x7f-\x9f\u202a-\u202e\u2066-\u2069]/g, ' ')
    .replace(/-----BEGIN [A-Z0-9 ]{0,32}PRIVATE KEY-----[\s\S]*?(?:-----END [A-Z0-9 ]{0,32}PRIVATE KEY-----|$)/g, mask)
    .replace(/(\b[a-z][a-z0-9+.-]{0,24}:\/\/)[^\s/?#]*@/gi, '$1' + mask + '@')
    .replace(/(\/(?:verify|reset|recovery|proof|invite)\/)[^/?#\s"'<>]+/gi, '$1' + mask)
    .replace(/([?#&](?:code|state|sig|verify|google-email|invite|recovery|reset|proof|key|token|access_token|auth)=)[^&#\s"'<>]*/gi, '$1' + mask)
    .replace(embedded, '$1' + mask + '$3')
    .replace(/((?<![?&#])\b(?:proxy-authorization|authorization|set-cookie|cookie)[ \t]*[:=][ \t]*)(?!["'])[^\n]+/gi, '$1' + mask)
    .replace(/(\bbearer[ \t]+)[\w.~+/=-]+/gi, '$1' + mask)
    .replace(/(\bbasic[ \t]+)([a-z0-9+/]+=*)/gi, (whole, label, value) =>
      Buffer.from(value, 'base64').includes(58) ? label + mask : whole)
    .replace(/(\((?:password|secret|token|session|api_key)\)=\()[^)\n]*/gi, '$1' + mask)
    .replace(assignments, (whole, label: string, value: string, offset: number, source: string) => {
      if (/^token\s*:/i.test(label) && /unexpected $/i.test(source.slice(Math.max(0, offset - 11), offset))) return whole
      const quote = /^["']/.test(value) ? value[0] : ''
      return label + quote + mask + quote
    })
    .replace(/\b(?:next|respond)\/\d+\.[\w-]+|\b(?:gh[pousr]_|github_pat_|xox[baprs]-|sk[-_]|re_|AKIA|ASIA|AIza|GOCSPX-|ya29\.|eyJ)[\w+./=-]{5,}/g, mask)
    .replace(/[\w-]{24,}/g, word => opaque(word) ? mask : word)
}

function addMessage(details: Record<string, string | number>, message: string) {
  if (message.length > maxInput) details.message_incomplete = 1
  const bytes = Buffer.from(redact(message.slice(0, maxInput)))
  let start = 0
  for (const key of messageKeys) {
    if (start === bytes.length) return
    let end = Math.min(start + 2048, bytes.length)
    while (end < bytes.length && (bytes[end] & 0xc0) === 0x80) end--
    details[key] = bytes.toString('utf8', start, end)
    start = end
  }
  if (start < bytes.length) details.message_incomplete = 1
}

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
    if (typeof message === 'string' && message) addMessage(details, message)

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
