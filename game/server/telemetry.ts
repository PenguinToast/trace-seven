import { randomUUID } from 'node:crypto'
import { OTLPMetricExporter } from '@opentelemetry/exporter-metrics-otlp-proto'
import { resourceFromAttributes } from '@opentelemetry/resources'
import { AggregationTemporality, MeterProvider, PeriodicExportingMetricReader } from '@opentelemetry/sdk-metrics'
import { commandNames, type commandPolicy, type FrameRoute } from './commands.ts'
import { createTracing, startHttp, type HttpTrace } from './tracing.ts'
import { queueLane, queueWork, type QueueJob, type QueueWork } from './queues.ts'
import { seedHistogram } from './histogram.ts'
import { storageTables, type storageUsage } from './storageUsage.ts'
import { gameplayMetrics, type GameplayTelemetry } from './gameplayTelemetry.ts'
import type { Rejection } from './validation.ts'

const routes = ['health', 'api', 'asset', 'other'] as const
const outcomes = ['ok', 'rejected', 'error', 'disconnected'] as const
type Job = () => Promise<void>
const upgrades = ['accepted', 'unavailable', 'origin', 'capacity', 'rate_limit', 'protocol'] as const
const closeReasons = [
  'normal', 'restart', 'session', 'policy', 'retry', 'abnormal', 'other',
  'hello_timeout', 'heartbeat_timeout', 'rate_limit', 'capacity', 'backpressure', 'protocol',
] as const
export type CloseReason = (typeof closeReasons)[number]
export type HttpRoute = (typeof routes)[number]
export type MeasuredCommand = 'hello' | 'invalid' | ReturnType<typeof commandPolicy>
export type CommandOutcome = (typeof outcomes)[number]

// Both replicas share a 6,000-sample scrape during rollout. Seed a small
// set of useful pairs so even the first rejection after an idle scrape
// counts. Tempo keeps the exact operation and validation details.
const rejectionReasons = {
  move: ['stale_board', 'match_over', 'unavailable_action', 'session', 'missing_receipt', 'rate_limit', 'receipt_conflict'],
  solo: ['open_limit', 'missing_receipt', 'rate_limit', 'session'],
  rewind: ['stale_board', 'open_limit', 'missing_receipt'],
  abandonHeist: ['stale_board', 'heist_changed', 'heist_ended', 'missing_receipt'],
  other: ['open_limit', 'session', 'missing_receipt', 'rate_limit'],
} satisfies Record<string, Rejection[]>

export interface GameTelemetry {
  gameplay?: GameplayTelemetry
  queued(work: QueueJob, run: Job, prior?: FrameRoute['op']): Job
  exported?(outcome: 'sent' | 'failed' | 'dropped', count: number): void
  storage?(sample: Awaited<ReturnType<typeof storageUsage>>): void
  startHttp?: typeof startHttp
  http(method: string | undefined, route: HttpRoute, status: number, durationMs: number, request?: HttpTrace): void
  socketUpgrade(outcome: (typeof upgrades)[number]): void
  socketClosed(reason: CloseReason): void
  queueWait(durationMs: number, work?: FrameRoute['work']): void
  command(request: MeasuredCommand, outcome: CommandOutcome, durationMs: number, rejection?: Rejection): void
  shutdown(): Promise<void>
}

const noop = () => {}
const disabled: GameTelemetry = {
  queued: (_, run) => run,
  http: noop, socketUpgrade: noop, socketClosed: noop, queueWait: noop, command: noop,
  async shutdown() {},
}

// Include in-flight time on both independent connections at collection.
function queueMetrics(meter: ReturnType<MeterProvider['getMeter']>) {
  const waiting = { game: 0, archive: 0 }
  const running = new Map<QueueWork, number>()
  const elapsed = new Map(queueWork.map(work => [work, 0]))
  const errors = meter.createCounter('trace7_queue_errors_total', {
    description: 'Jobs that reached the shared queue error handler.',
  })
  for (const work of queueWork) errors.add(0, { work })
  meter.createObservableGauge('trace7_queue_waiting', {
    description: 'Jobs waiting for each queue, including earlier frames on their socket.',
  }).addCallback(observer => {
    for (const [work, count] of Object.entries(waiting)) observer.observe(count, { work })
  })
  meter.createObservableCounter('trace7_queue_busy_seconds_total', {
    unit: 's', description: 'Wall time occupying the game or archive queue, including I/O.',
  }).addCallback(observer => {
    const now = performance.now()
    for (const [work, ms] of elapsed) {
      const active = now - (running.get(work) ?? now)
      observer.observe((ms + active) / 1000, { work })
    }
  })
  return (job: QueueJob, run: Job): Job => {
    const work = job === 'archiveMaintenance' ? 'archive' : job
    const queue = queueLane(job)
    waiting[queue]++
    return async () => {
      waiting[queue]--
      const start = performance.now()
      running.set(work, start)
      try {
        await run()
      } catch (error) {
        errors.add(1, { work })
        throw error
      } finally {
        elapsed.set(work, elapsed.get(work)! + (performance.now() - start))
        running.delete(work)
      }
    }
  }
}

// Keep every series bounded. Never attach request data here.
function httpLabels(method: string | undefined, route: HttpRoute, status: number) {
  return {
    method: method === 'GET' || method === 'HEAD' || method === 'POST' ? method : 'other',
    route: routes.includes(route) ? route : 'other' as const,
    status_class: Number.isInteger(status) && status >= 100 && status < 600
      ? Math.floor(status / 100) + 'xx' : status === 0 ? 'aborted' : 'other',
  }
}

export function createTelemetry(env: NodeJS.ProcessEnv = process.env): GameTelemetry {
  const metrics = createMetrics(env)
  const traces = createTracing(env, (outcome, count) => metrics.exported?.(outcome, count))
  if (!traces) return metrics
  let stopping: Promise<void> | undefined
  return {
    ...metrics,
    queued(work, run, prior) { return metrics.queued(work, traces.queued(work, run, prior)) },
    startHttp,
    http(method, route, status, ms, request) {
      metrics.http(method, route, status, ms)
      if (Number.isFinite(ms) && ms >= 0) traces.http(httpLabels(method, route, status), ms, status, request)
    },
    command(request, outcome, ms, rejection) {
      metrics.command(request, outcome, ms, rejection)
      traces.command(request, outcome, rejection)
    },
    shutdown() {
      stopping ??= Promise.all([metrics.shutdown(), traces.shutdown()]).then(() => {})
      return stopping
    },
  }
}

function createMetrics(env: NodeJS.ProcessEnv): GameTelemetry {
  if (!env.OTEL_EXPORTER_OTLP_METRICS_ENDPOINT) return disabled
  const url = URL.parse(env.OTEL_EXPORTER_OTLP_METRICS_ENDPOINT)
  if (!url || !['http:', 'https:'].includes(url.protocol) || url.username || url.password || url.search || url.hash) {
    console.warn('Game metrics disabled: invalid OTLP metrics endpoint.')
    return disabled
  }
  const uid = env.POD_UID ?? ''
  const attributes: Record<string, string> = {
    'service.name': 'trace7',
    'service.namespace': 'trace7',
    'service.instance.id': /^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/i.test(uid) ? uid : randomUUID(),
  }
  if (env.GAME_RELEASE_NUMBER && /^\d{1,12}$/.test(env.GAME_RELEASE_NUMBER)) {
    attributes['service.version'] = env.GAME_RELEASE_NUMBER
  }
  // Other resource attributes may contain private host, user or deployment data.
  for (const field of (env.OTEL_RESOURCE_ATTRIBUTES ?? '').split(',')) {
    const match = /^deployment\.environment\.name=(production|staging|development|test)$/.exec(field.trim())
    if (match) attributes['deployment.environment.name'] = match[1]
  }
  const exporter = new OTLPMetricExporter({
    url: url.href,
    timeoutMillis: 2000,
    concurrencyLimit: 1,
    temporalityPreference: AggregationTemporality.CUMULATIVE,
  })
  const reader = new PeriodicExportingMetricReader({
    exporter, exportIntervalMillis: 10000, exportTimeoutMillis: 2500,
  })
  const provider = new MeterProvider({ resource: resourceFromAttributes(attributes), readers: [reader] })
  const meter = provider.getMeter('trace7.game')
  const duration = {
    unit: 's', advice: { explicitBucketBoundaries: [0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1, 2.5, 5, 15] },
  }
  // Keep method detail on counts. Crossing it with every latency bucket
  // would overflow the shared Prometheus scrape during a rolling deploy.
  const requests = meter.createCounter('trace7_http_requests_total')
  const http = meter.createHistogram('trace7_http_request_duration_seconds', {
    ...duration, description: 'Time from request arrival to response completion or disconnect.',
  })
  const wait = meter.createHistogram('trace7_websocket_queue_wait_seconds', {
    ...duration, description: 'Time an incoming frame waits for its socket and queue.',
  })
  const command = meter.createHistogram('trace7_websocket_command_duration_seconds', {
    ...duration, description: 'Time spent handling a dequeued game frame.',
  })
  // Keep the outcome breakdown on the coarse histogram. Crossing every
  // operation with outcomes would exceed the production scrape budget.
  const operation = meter.createHistogram('trace7_websocket_operation_duration_seconds', {
    unit: 's', description: 'Time spent handling a dequeued command by validated operation.',
    advice: { explicitBucketBoundaries: [0.01, 0.025, 0.05, 0.075, 0.1, 0.15, 0.2, 0.25, 0.35, 0.5, 1, 1.5, 2.5, 5] },
  })
  for (const route of routes) for (const status_class of ['1xx', '2xx', '3xx', '4xx', '5xx', 'aborted', 'other']) {
    seedHistogram(http, { route, status_class })
    for (const method of ['GET', 'HEAD', 'POST', 'other']) requests.add(0, { route, status_class, method })
  }
  for (const work of ['game', 'archive']) seedHistogram(wait, { work })
  for (const kind of ['hello', 'invalid', 'read', 'write'])
    for (const outcome of outcomes) seedHistogram(command, { kind, outcome })
  for (const path of ['hello', 'invalid', ...commandNames]) seedHistogram(operation, { path })
  const rejected = meter.createCounter('trace7_websocket_write_rejections_total', {
    description: 'Rejected writes by operation and common reason, independent of trace delivery.',
  })
  for (const [path, reasons] of Object.entries(rejectionReasons))
    for (const reason of [...reasons, 'other']) rejected.add(0, { path, reason })

  const handshakes = meter.createCounter('trace7_websocket_upgrades_total', {
    description: 'HTTP upgrades accepted or refused before the game hello.',
  })
  const closes = meter.createCounter('trace7_websocket_closes_total', {
    description: 'Accepted WebSockets closed by local cause or observed close class.',
  })
  for (const outcome of upgrades) handshakes.add(0, { outcome })
  for (const reason of closeReasons) closes.add(0, { reason })
  let sockets = 0
  meter.createObservableGauge('trace7_websocket_connections', {
    description: 'Currently open game WebSocket connections on this process.',
  }).addCallback(observer => observer.observe(sockets))

  // The maintenance queue samples file sizes every five minutes.
  // Never issue queries from an exporter or report a stale size indefinitely.
  let storage: (Awaited<ReturnType<typeof storageUsage>> & { at: number }) | undefined
  meter.createObservableGauge('trace7_postgres_bytes', {
    unit: 'By', description: 'Database allocation and game table sizes including indexes and TOAST.',
  }).addCallback(observer => {
    if (!storage || performance.now() - storage.at > 10 * 60 * 1000) return
    observer.observe(storage.bytes, { component: 'database' })
    for (const component of storageTables) {
      const bytes = storage.sizes[component]
      if (typeof bytes === 'number') observer.observe(bytes, { component })
    }
  })

  const exports = meter.createCounter('trace7_trace_export_traces_total', {
    description: 'Sampled traces by local OTLP batch result, before delivery to the home puller.',
  })
  for (const outcome of ['sent', 'failed', 'dropped']) exports.add(0, { outcome })
  const gameplay = gameplayMetrics(meter)
  const queued = queueMetrics(meter)
  // Give the collector an idle snapshot before the listener opens. Never
  // block readiness on monitoring. A scrape still has to see this baseline.
  void provider.forceFlush().catch(() => {})
  let stopping: Promise<void> | undefined
  return {
    gameplay, queued,
    exported(outcome, count) { exports.add(count, { outcome }) },
    storage(sample) { storage = { ...sample, at: performance.now() } },
    http(method, route, status, ms) {
      if (!Number.isFinite(ms) || ms < 0) return
      const { method: verb, ...labels } = httpLabels(method, route, status)
      http.record(ms / 1000, labels)
      requests.add(1, { ...labels, method: verb })
    },
    socketUpgrade(outcome) {
      if (outcome === 'accepted') sockets++
      handshakes.add(1, { outcome: upgrades.includes(outcome) ? outcome : 'protocol' })
    },
    socketClosed(reason) {
      sockets = Math.max(0, sockets - 1)
      closes.add(1, { reason: closeReasons.includes(reason) ? reason : 'other' })
    },
    queueWait(ms, work = 'command') {
      if (Number.isFinite(ms) && ms >= 0) wait.record(ms / 1000, { work: queueLane(work) })
    },
    command(request, outcome, ms, rejection) {
      if (!Number.isFinite(ms) || ms < 0) return
      // The dispatcher passes the allowlisted policy, never the raw wire operation.
      const kind = typeof request === 'string' ? request : request.access
      const path = typeof request === 'string' ? request : request.op
      command.record(ms / 1000, { kind, outcome: outcomes.includes(outcome) ? outcome : 'error' })
      operation.record(ms / 1000, { path })
      if (kind === 'write' && outcome === 'rejected') {
        const op = Object.hasOwn(rejectionReasons, path) ? path as keyof typeof rejectionReasons : 'other'
        const reasons: Rejection[] = rejectionReasons[op]
        rejected.add(1, { path: op, reason: rejection && reasons.includes(rejection) ? rejection : 'other' })
      }
    },
    shutdown() {
      // Readiness and graceful socket drain take priority over a final batch.
      stopping ??= provider.shutdown({ timeoutMillis: 400 }).catch(() => {})
      return stopping
    },
  }
}
