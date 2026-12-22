// Tail sampling needs the completed command, including its time waiting on
// unrelated work. Keep only fixed diagnostic fields until that decision.
// Never retain wire frames, SQL, request IDs or exception objects.
import { AsyncLocalStorage } from 'node:async_hooks'
import { createHash, randomBytes } from 'node:crypto'
import { movePrefix } from '../protocol.ts'
import { accountOperation } from './accounts/operations.ts'
import { errorDetails, messageKeys, stackKeys } from './errorDetails.ts'
import type { FrameRoute } from './commands.ts'
import type { Fields, Rejection } from './validation.ts'
import type { Match } from './model.ts'
import { queueLane, type QueueJob, type QueueWork } from './queues.ts'
import type { CommandOutcome, HttpRoute, MeasuredCommand } from './telemetry.ts'
import type { ReconstructionReader, RestoreOutcome } from './gameplayTelemetry.ts'

type Step = 'ws.authorize' | 'ws.dispatch' | 'ws.publish' | 'ws.compress' | 'db.receipt' |
  'db.transaction' | 'db.commit' | 'db.rollback' | 'db.archive_read' | 'db.timeline' | 'db.get' | 'db.save' |
  'game.apply' | 'game.project' | 'game.encode' | 'ws.encode' | 'ws.reply' |
  'game.reconstruct' | 'game.restore' | 'game.recover' | 'game.expand' |
  'http.read_body' | 'http.encode' | 'auth.queue_wait' | 'auth.google' | 'auth.rate_limit' |
  'auth.lookup' | 'auth.verify_password' | 'auth.hash_password' | 'auth.send_email' | 'auth.profile' |
  'auth.google_exchange' | 'auth.google_verify' | 'db.issue_session' | 'db.claim_games' |
  'db.attempt' | 'db.session' | 'db.guest' | 'db.email_proof' | 'db.lock' | 'db.notify' | 'db.refresh'
export type CommitSample = {
  commit_probe: 'active' | 'finished' | 'other' | 'unavailable' | 'pending' | 'busy' | 'late'
  probe_lag_us?: number; probe_elapsed_us?: number; server_us?: number
  wait_event_type?: string; wait_event?: string
}
type StepFields = CommitSample | {
  rows?: number; steps?: number; reader?: ReconstructionReader
  outcome?: RestoreOutcome | 'ok' | 'cancelled'
  error_type?: 'database' | 'internal'
}
type Span = {
  name: Step | 'ws.command' | 'ws.queue_wait' | 'http.request' | 'game.job'
  parent?: number
  start: number
  end: number
  fields: Record<string, string | number>
  error?: boolean
}
type Trace = { spans: Span[]; closed: boolean; diagnostic?: Span['fields']; requestedMatch?: string }
type Verification = { verified_steps: number; verify_us: number; digest_us: number }
type ExportOutcome = 'sent' | 'failed' | 'dropped'
const active = new AsyncLocalStorage<{ trace: Trace; index: number; verification?: Verification; suppressed?: boolean }>()
const maxSpans = 32
const batchLimit = 256
const prefixes = Object.values(movePrefix)
// Recognize a recently served match even if a retry fails before the
// database lookup. Only generated or stored IDs enter this bounded set.
const recentMatches = new Set<string>()

function context() {
  const ctx = active.getStore()
  if (ctx && !ctx.trace.closed) return ctx
}

export function tracingActive() { return !!context() }

// Keep reproduction data off successful spans, including slow and deliberately
// sampled requests. Only server-owned identities are database lookup keys.
function diagnostic(trace: Trace) {
  return trace.diagnostic ??= {}
}

export function traceOwner(owner: string) {
  const ctx = context()
  if (ctx && typeof owner === 'string' && /^[a-f0-9]{64}$/.test(owner)) diagnostic(ctx.trace).user_id = owner
}

export function traceRequest(p: Fields) {
  const ctx = context()
  if (!ctx) return
  const { trace } = ctx
  if (typeof p.match === 'string' && /^[A-Za-z0-9_-]{24}$/.test(p.match)) trace.requestedMatch = p.match
  const fields = diagnostic(trace)
  // A rejected start may never have a stored board. Keep only the requested
  // mode, never a puzzle address, deck, run identifier or heist setup.
  if (p.op === 'solo') fields.solo_mode = p.heist !== undefined ? 'heist' : p.puzzle !== undefined ? 'puzzle'
    : p.runId === 'lessons' ? 'lesson' : p.chapter !== undefined ? 'campaign' : 'skirmish'
  for (const [field, value] of [['requested_revision', p.revision], ['requested_branch', p.branch],
    ['rewind_to', p.op === 'rewind' ? p.to : undefined]] as const) {
    if (typeof value === 'number' && Number.isSafeInteger(value) && value >= 0) fields[field] = value
  }
  if (p.op === 'move' && typeof p.key === 'string') {
    // Recognize controls and menu positions, never a signed response or user text.
    const wire = p.key
    const key = wire.slice(prefixes.find(prefix => wire.startsWith(prefix))?.length ?? 0)
    if (/^(?:undo|concede|windows|hold|keep|mulligan|free-play|respond|cancel-order|\d{1,9}\.\d{1,9})$/.test(key))
      fields.move_action = key
  }
}

// A queued frame can outlive its socket. Dispatch never ran in this case.
export function traceDisconnected(op: FrameRoute['op'], owner: string | undefined, frame: unknown) {
  const ctx = context()
  if (!ctx || op === 'invalid' || op === 'hello') return
  ctx.trace.spans[0].fields.operation = op
  if (owner) traceOwner(owner)
  if (frame && typeof frame === 'object') traceRequest(frame as Fields)
}

// Capture the database snapshot before dispatch can change it or roll it back.
export function traceMatch(m: Pick<Match, 'id' | 'revision' | 'branch' | 'head'>, id = m.id) {
  const ctx = context()
  if (!ctx || typeof id !== 'string' || !/^[A-Za-z0-9_-]{24}$/.test(id)) return
  recentMatches.add(id)
  if (recentMatches.size > 1024) recentMatches.delete(recentMatches.values().next().value!)
  const fields = diagnostic(ctx.trace)
  const root = ctx.trace.spans[0]
  if (fields['exception.type'] || (fields.match_id && (root.name !== 'game.job' || root.fields.operation === 'bot'))) return
  fields.match_id = id
  for (const [field, value] of [['match_revision', m.revision], ['match_branch', m.branch], ['match_head', m.head]] as const) {
    if (Number.isSafeInteger(value) && value >= (field === 'match_head' ? -1 : 0)) fields[field] = value
    else delete fields[field]
  }
}

export function traceException(error: unknown) {
  const ctx = context()
  if (ctx && !ctx.trace.diagnostic?.['exception.type']) Object.assign(diagnostic(ctx.trace), errorDetails(error))
}

function attachDiagnostic(trace: Trace) {
  const fields = trace.spans[0].fields
  Object.assign(fields, trace.diagnostic)
  // Some requests fail before the match lookup (e.g. a missing receipt).
  // A client can put a capability in the match slot. Hash unknown values.
  if (!fields.match_id && trace.requestedMatch) {
    if (recentMatches.has(trace.requestedMatch)) fields.match_id = trace.requestedMatch
    else fields.match_lookup = createHash('sha256').update(trace.requestedMatch).digest('hex').slice(0, 20)
  }
}

// A batch can apply many earlier deltas without projecting any of them.
// Keep the totals on this expansion, never on a reusable archive cursor.
export function verificationTotals() { return context()?.verification }

// Runtime support varies. Never substitute process CPU: it includes the
// other thread, GC helpers and concurrent work unrelated to this request.
function threadCpu() {
  try {
    const time = process.threadCpuUsage?.()
    if (time) return time.user + time.system
  } catch { /* Optional clock. */ }
}
function recordCpu(span: Span, key: 'thread_cpu_us' | 'archive_cpu_us', start?: number) {
  if (start === undefined) return
  const end = threadCpu()
  if (end !== undefined && end >= start) span.fields[key] = end - start
}

// The worker has its own performance clock and no exporter. Index zero is
// only a place for command annotations; the real root stays on the main thread.
export type WorkerTrace = { origin: number; fields: Span['fields']; spans: Span[]; diagnostic?: Span['fields'] }

export async function captureWorkerTrace<T>(enabled: boolean, run: () => Promise<T>): Promise<{
  result: T; trace?: WorkerTrace
}> {
  if (!enabled) return { result: await run() }
  const root: Span = { name: 'ws.command', start: performance.now(), end: -1, fields: {} }
  const trace: Trace = { spans: [root], closed: false }
  try {
    const cpu = threadCpu()
    const result = await active.run({ trace, index: 0 }, run)
    recordCpu(root, 'archive_cpu_us', cpu)
    return { result, trace: { origin: performance.timeOrigin, fields: root.fields, spans: trace.spans.slice(1), diagnostic: trace.diagnostic } }
  } finally {
    trace.closed = true
  }
}

export function attachWorkerTrace(worker?: WorkerTrace) {
  const ctx = context()
  if (!ctx || !worker) return
  const { spans } = ctx.trace
  const offset = spans.length - 1
  const delta = worker.origin - performance.timeOrigin
  const now = performance.now()
  Object.assign(spans[0].fields, worker.fields)
  if (worker.diagnostic) Object.assign(diagnostic(ctx.trace), worker.diagnostic)
  // Children follow their parents. Keep room for the main thread's reply,
  // and clamp sub-millisecond clock skew to the enclosing span.
  for (const span of worker.spans) {
    if (spans.length >= maxSpans - 1) {
      spans[0].fields.truncated = 1
      break
    }
    const parent = span.parent ? offset + span.parent : ctx.index
    const enclosing = spans[parent]
    const limit = parent === ctx.index ? now : enclosing.end
    const start = Math.max(enclosing.start, Math.min(limit, span.start + delta))
    const end = span.end < 0 ? limit : Math.max(start, Math.min(limit, span.end + delta))
    if (span.end < 0) span.fields.incomplete = 1
    spans.push({ ...span, parent, start, end })
  }
}

// Wall time in game.expand includes cooperative pauses. Keep their sum
// on the command without spending a span on each slice.
export function archiveYield(ms: number) {
  const fields = context()?.trace.spans[0].fields
  if (fields) fields.archive_yield_us = Number(fields.archive_yield_us ?? 0) + Math.round(ms * 1000)
}

export function annotateStep(fields: StepFields) {
  const ctx = context()
  if (ctx && !ctx.suppressed) Object.assign(ctx.trace.spans[ctx.index].fields, fields)
}

export function annotateCommand(fields: {
  archive_executor?: 'worker' | 'inline'
  archive_failure?: 'timeout' | 'unavailable'
  scorecard?: 0 | 1
  write_result?: 'committed' | 'replayed' | 'rolled_back' | 'unknown'
  reconnect?: 'retry'
  slow_commit?: 1
  delivery_failure?: 1
  rejection?: Rejection
  error_type?: 'validation' | 'syntax' | 'database' | 'internal'
}) {
  const ctx = context()
  if (ctx) Object.assign(ctx.trace.spans[0].fields, fields)
}

function child(name: Step) {
  const ctx = context()
  if (!ctx || ctx.suppressed) return
  const { trace, index } = ctx
  // Large reconstructions can touch dozens of batches. Reserve space for
  // the transaction outcome, publish and reply after the batch details.
  const detail = name === 'db.archive_read' || name === 'game.expand' || name === 'auth.queue_wait'
  if (trace.spans.length >= (detail ? maxSpans - 8 : maxSpans)) {
    trace.spans[0].fields.truncated = 1
    return
  }
  const start = performance.now()
  const verification = name === 'game.expand' ? { verified_steps: 0, verify_us: 0, digest_us: 0 } : undefined
  const span: Span = { name, start, end: -1, fields: verification ?? {}, parent: index }
  trace.spans.push(span)
  return { trace, span, index: trace.spans.length - 1, verification }
}

export function traceStep<T>(name: Step, run: () => Promise<T>): Promise<T> {
  if (!tracingActive()) return run()
  const item = child(name)
  // Keep root diagnostics (especially post-commit failures) even when a
  // long reconstruction has exhausted the budget for child spans.
  if (!item) return active.run({ trace: context()!.trace, index: 0, suppressed: true }, run)
  return active.run(item, async () => {
    try {
      return await run()
    } catch (error) {
      if (!item.trace.closed) item.span.error = true
      throw error
    } finally {
      if (!item.trace.closed) item.span.end = performance.now()
    }
  })
}

type SyncStep = 'game.apply' | 'game.project' | 'game.encode' | 'game.recover' | 'game.expand' | 'ws.encode' | 'ws.reply' | 'http.encode' | 'auth.profile'
export function traceSync<T>(name: SyncStep, run: () => T): T {
  if (!tracingActive()) return run()
  const item = child(name)
  const cpu = item && threadCpu()
  try {
    return item?.verification ? active.run(item, run) : run()
  } catch (error) {
    if (item) item.span.error = true
    throw error
  } finally {
    if (item) {
      recordCpu(item.span, 'thread_cpu_us', cpu)
      item.span.end = performance.now()
    }
  }
}

// Registration happens on the caller's async chain, before joining the
// serialized account connection. End the wait when its callback starts.
export function authQueueWait(depth: number) {
  const item = child('auth.queue_wait')
  if (!item) return
  item.span.fields.queue_depth = depth
  return () => {
    if (!item.trace.closed) item.span.end = performance.now()
  }
}

export function startHttp(method: string | undefined, path: string, start: number) {
  const root: Span = { name: 'http.request', start, end: start, fields: { operation: accountOperation(method, path) } }
  const trace: Trace = { spans: [root], closed: false }
  return { trace, run: <T>(fn: () => T) => active.run({ trace, index: 0 }, fn) }
}

export type HttpTrace = ReturnType<typeof startHttp>

export function sampleCommand(operation: string, outcome: CommandOutcome, ms: number, wait: number, roll: number) {
  return outcome === 'error' || ms > 250 || wait > 100 ||
    operation === 'history' || operation === 'log' || operation === 'rewind' ||
    (operation !== 'hello' && operation !== 'invalid' && outcome !== 'ok') ||
    roll < (outcome === 'rejected' ? 0.01 : 0.005)
}

function noteworthyWrite(fields: Span['fields']) {
  return fields.slow_commit || fields.reconnect || fields.write_result === 'replayed' ||
    (fields.kind === 'write' && fields.outcome !== 'ok')
}

export function sampleHttp(route: HttpRoute, status: string, ms: number, roll: number) {
  if (status === '5xx' || status === 'aborted') return true
  return route !== 'health' && (ms > 250 || roll < (status === '4xx' ? 0.01 : 0.005))
}

// OTLP/HTTP JSON. Generate IDs and serialize only on the exporter timer,
// after sampling. Span indices keep whole parent/child groups together.
function attributes(fields: Span['fields']) {
  return Object.entries(fields).map(([key, v]) => ({
    key, value: typeof v === 'string' ? { stringValue: v } : { intValue: String(v) },
  }))
}

const epoch = BigInt(Math.floor(performance.timeOrigin * 1000)) * 1000n
const timestamp = (ms: number) => String(epoch + BigInt(Math.round(ms * 1e6)))

function clientSpan(name: Span['name']) {
  return (name.startsWith('db.') && name !== 'db.transaction') || name === 'auth.send_email' || name === 'auth.google_exchange'
}

function encode(spans: Span[]) {
  const traceId = randomBytes(16).toString('hex')
  const ids = spans.map(() => randomBytes(8).toString('hex'))
  return spans.map(({ name, parent, start, end, fields, error }, i) => ({
    traceId, spanId: ids[i], parentSpanId: parent === undefined ? undefined : ids[parent],
    name, kind: parent === undefined ? 2 : clientSpan(name) ? 3 : 1,
    startTimeUnixNano: timestamp(start), endTimeUnixNano: timestamp(end), flags: 1,
    attributes: attributes(fields), status: error ? { code: 2 } : undefined,
  }))
}

// The two collectors each allow 32 attributes per span. Keep the database
// keys and outcome, then the message and as much of the stack as will fit.
function fitDiagnostics(batch: Span[][]) {
  const roots = batch.map(([root]) => root.fields).filter(fields => fields[messageKeys[0]] || fields[stackKeys[0]])
  const groups = [[messageKeys, 'message_incomplete'], [stackKeys, 'stack_incomplete']] as const
  for (const fields of roots) {
    let count = Object.keys(fields).length
    if (count <= 32) continue
    for (const [keys, flag] of [groups[1], groups[0]]) {
      for (let i = keys.length - 1; count > 32 && i >= 0; i--) {
        if (!(keys[i] in fields)) continue
        delete fields[keys[i]]
        if (fields[flag]) count--
        fields[flag] = 1
      }
    }
  }
  // Budget UTF-8 JSON bytes across the batch. Give shorter errors a chance
  // to keep their first part before any one failure gets its continuation.
  let remaining = 192 * 1024
  for (const [keys, flag] of groups) {
    for (const [i, key] of keys.entries()) {
      for (const fields of roots) {
        if (!(key in fields)) continue
        const bytes = Buffer.byteLength(JSON.stringify(fields[key]))
        if (bytes <= remaining && (!i || keys[i - 1] in fields)) remaining -= bytes
        else {
          delete fields[key]
          fields[flag] = 1
        }
      }
    }
  }
}

// OTLP success responses are tiny. Never buffer a large collector response.
async function accepted(response: Response) {
  if (response.status !== 200 || !response.body) {
    await response.body?.cancel()
    return false
  }
  const reader = response.body.getReader()
  const parts: Uint8Array[] = []
  let size = 0
  while (true) {
    const { done, value } = await reader.read()
    if (done) break
    size += value.length
    if (size > 4096) {
      await reader.cancel()
      return false
    }
    parts.push(value)
  }
  const ack = JSON.parse(Buffer.concat(parts).toString())
  return ack && typeof ack === 'object' && !Array.isArray(ack) && Number(ack.partialSuccess?.rejectedSpans ?? 0) === 0
}

export function createTracing(env: NodeJS.ProcessEnv, countExports: (outcome: ExportOutcome, count: number) => void) {
  if (!env.OTEL_EXPORTER_OTLP_TRACES_ENDPOINT) return
  const url = URL.parse(env.OTEL_EXPORTER_OTLP_TRACES_ENDPOINT)
  const pod = env.POD_UID ?? ''
  const version = env.GAME_RELEASE_NUMBER ?? ''
  if (!url || !['http:', 'https:'].includes(url.protocol) || url.username || url.password || url.search || url.hash ||
      !/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(pod) || !/^[1-9][0-9]{0,17}$/.test(version) ||
      !env.OTEL_RESOURCE_ATTRIBUTES?.split(',').some(field => field.trim() === 'deployment.environment.name=production')) {
    console.warn('Game tracing disabled: invalid OTLP traces endpoint or production identity.')
    return
  }
  const resource = { attributes: attributes({
    'service.name': 'trace7', 'service.namespace': 'trace7', 'deployment.environment.name': 'production',
    'service.instance.id': pod, 'service.version': version,
  }) }
  const endpoint = url.href
  let pending: Span[][] = []
  let size = 0
  let sending: Promise<void> | undefined
  let stopped = false
  function offer(spans: Span[]) {
    // A burst of ordinary samples must leave room for a rejection or
    // recovery, and those in turn must leave room for a server error.
    const { error, fields } = spans[0]
    const reserve = error || fields.delivery_failure ? 0 : noteworthyWrite(fields) ? 1 : 2
    const limit = batchLimit - reserve * maxSpans
    if (stopped || size + spans.length > limit) return countExports('dropped', 1)
    // A disconnect can finish the request before its work. Freeze open
    // children at their parent's end. Parents always precede their children.
    for (const span of spans) {
      if (span.end < 0 && span.parent !== undefined) {
        span.end = spans[span.parent].end
        span.fields.incomplete = 1
      }
    }
    pending.push(spans)
    size += spans.length
  }

  async function send(batch: Span[][]) {
    try {
      fitDiagnostics(batch)
      const body = JSON.stringify({ resourceSpans: [{ resource, scopeSpans: [{ spans: batch.flatMap(encode) }] }] })
      if (Buffer.byteLength(body) > 512 * 1024) return countExports('dropped', batch.length)
      const response = await fetch(endpoint, {
        method: 'POST', redirect: 'error', headers: { 'Content-Type': 'application/json' },
        body, signal: AbortSignal.timeout(1800),
      })
      countExports(await accepted(response) ? 'sent' : 'failed', batch.length)
    } catch {
      countExports('failed', batch.length)
    }
  }
  function flush() {
    if (sending || !size) return sending
    const batch = pending
    pending = []
    size = 0
    sending = send(batch).finally(() => { sending = undefined })
    return sending
  }
  const timer = setInterval(flush, 5000).unref()
  async function background(operation: QueueJob, run: () => Promise<void>) {
    const root: Span = { name: 'game.job', start: performance.now(), end: -1, fields: { operation } }
    const trace: Trace = { spans: [root], closed: false }
    try {
      await active.run({ trace, index: 0 }, run)
    } catch (error) {
      Object.assign(diagnostic(trace), errorDetails(error))
      throw error
    } finally {
      trace.closed = true
      if (trace.diagnostic?.['exception.type'] || root.fields.slow_commit) {
        root.end = performance.now()
        if (trace.diagnostic?.['exception.type']) {
          root.error = true
          attachDiagnostic(trace)
        }
        offer(trace.spans)
      }
    }
  }
  type Queue = { waiting: number; running?: QueueWork; current?: Span }
  const queues: Record<'game' | 'archive', Queue> = { game: { waiting: 0 }, archive: { waiting: 0 } }
  return {
    queued(work: QueueJob, run: () => Promise<void>, prior?: FrameRoute['op']) {
      const arrived = performance.now()
      const queue = queueLane(work)
      const state = queues[queue]
      const blocked_by = prior ? 'socket' : state.running ?? 'idle'
      // Dispatch resolves the allowlisted operation after arrival. Keep only
      // the running job's summary until this command reaches the front.
      const blocker = state.current
      const queue_depth = state.waiting++
      return async () => {
        state.waiting--
        state.running = work === 'archiveMaintenance' ? 'maintenance' : work
        try {
          if (work !== 'command' && work !== 'archive') return await background(work, run)
          const start = performance.now()
          const root: Span = { name: 'ws.command', start: arrived, end: start, fields: { outcome: 'disconnected' } }
          const wait: Span = { name: 'ws.queue_wait', start: arrived, end: start, parent: 0, fields: { queue, blocked_by, queue_depth } }
          state.current = root
          const operation = prior ?? blocker?.fields.operation
          if (operation) wait.fields.blocked_by_operation = operation
          const trace: Trace = { spans: [root, wait], closed: false }
          try {
            await active.run({ trace, index: 0 }, run)
          } catch (error) {
            root.fields.outcome = 'error'
            Object.assign(diagnostic(trace), errorDetails(error))
            throw error
          } finally {
            trace.closed = true
            root.end = performance.now()
            const { kind, operation, outcome } = root.fields
            root.error = outcome === 'error'
            if (kind) wait.fields.kind = kind
            wait.fields.outcome = outcome
            if (root.fields.delivery_failure || noteworthyWrite(root.fields) ||
              sampleCommand(String(operation ?? 'invalid'), outcome as CommandOutcome, root.end - start, start - arrived, Math.random())) {
              if (outcome !== 'ok' || root.fields.delivery_failure) attachDiagnostic(trace)
              offer(trace.spans)
            }
            // Timers scheduled by a command can outlive its request.
            trace.requestedMatch = undefined
            trace.diagnostic = undefined
          }
        } finally {
          state.running = undefined
          state.current = undefined
        }
      }
    },
    command(request: MeasuredCommand, outcome: CommandOutcome, rejection?: Rejection) {
      const ctx = context()
      if (!ctx) return
      const kind = typeof request === 'string' ? request : request.access
      const operation = typeof request === 'string' ? request : request.op
      const fields = ctx.trace.spans[0].fields
      Object.assign(fields, { kind, operation, outcome })
      if (rejection) fields.rejection = rejection
      if (kind === 'write' && outcome === 'rejected') fields.rejection ??= 'validation'
    },
    http(fields: { method: string; route: HttpRoute; status_class: string }, ms: number, status?: number, request?: HttpTrace) {
      const trace = request?.trace
      if (trace?.closed) return
      if (trace) trace.closed = true
      if (!sampleHttp(fields.route, fields.status_class, ms, Math.random())) return
      const end = performance.now()
      const root: Span = trace?.spans[0] ?? { name: 'http.request', start: end - ms, end, fields: {
        operation: fields.route === 'api' ? 'other' : fields.route,
      } }
      root.end = end
      root.error = fields.status_class === '5xx' || fields.status_class === 'aborted'
      if (root.error && trace) attachDiagnostic(trace)
      Object.assign(root.fields, fields)
      if (status && Number.isInteger(status) && status >= 100 && status < 600) root.fields.status_code = status
      offer(trace?.spans ?? [root])
    },
    async shutdown() {
      stopped = true
      clearInterval(timer)
      await Promise.race([Promise.resolve(sending).then(flush), new Promise<void>(resolve => setTimeout(resolve, 350).unref())])
    },
  }
}
