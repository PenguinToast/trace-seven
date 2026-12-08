import { randomUUID } from 'node:crypto'
import { OTLPMetricExporter } from '@opentelemetry/exporter-metrics-otlp-proto'
import { resourceFromAttributes } from '@opentelemetry/resources'
import { AggregationTemporality, MeterProvider, PeriodicExportingMetricReader } from '@opentelemetry/sdk-metrics'
import type { commandPolicy } from './commands.ts'
import { storageTables, type liveStorageUsage, type storageUsage } from './storageUsage.ts'
import { gameplayMetrics, type GameplayTelemetry } from './gameplayTelemetry.ts'

const routes = ['health', 'api', 'asset', 'other'] as const
const outcomes = ['ok', 'rejected', 'error', 'disconnected'] as const
const jobs = ['command', 'bot', 'cluster', 'presence', 'maintenance'] as const
export type QueueWork = (typeof jobs)[number]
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

export interface GameTelemetry {
  gameplay?: GameplayTelemetry
  queued(work: QueueWork, run: Job): Job
  storage?(sample: Awaited<ReturnType<typeof storageUsage>>): void
  liveStorage?(sample: Awaited<ReturnType<typeof liveStorageUsage>>): void
  http(method: string | undefined, route: HttpRoute, status: number, durationMs: number): void
  socketUpgrade(outcome: (typeof upgrades)[number]): void
  socketClosed(reason: CloseReason): void
  queueWait(durationMs: number): void
  command(request: MeasuredCommand, outcome: CommandOutcome, durationMs: number): void
  shutdown(): Promise<void>
}

const noop = () => {}
const disabled: GameTelemetry = {
  queued: (_, run) => run,
  http: noop, socketUpgrade: noop, socketClosed: noop, queueWait: noop, command: noop,
  async shutdown() {},
}

// All these jobs share one promise chain per process. Include the in-flight
// portion at collection time so a stalled job is visible before it finishes.
function queueMetrics(meter: ReturnType<MeterProvider['getMeter']>) {
  let waiting = 0
  let running: { work: QueueWork; start: number } | undefined
  const elapsed = new Map(jobs.map(work => [work, 0]))
  const errors = meter.createCounter('trace7_queue_errors_total', {
    description: 'Jobs that reached the shared queue error handler.',
  })
  for (const work of jobs) errors.add(0, { work })
  meter.createObservableGauge('trace7_queue_waiting', {
    description: 'Queued game jobs excluding the one in progress.',
  }).addCallback(observer => observer.observe(waiting))
  meter.createObservableCounter('trace7_queue_busy_seconds_total', {
    unit: 's', description: 'Wall time occupying the serialized game queue, including I/O.',
  }).addCallback(observer => {
    const now = performance.now()
    for (const [work, ms] of elapsed) {
      const active = running?.work === work ? now - running.start : 0
      observer.observe((ms + active) / 1000, { work })
    }
  })
  return (work: QueueWork, run: Job): Job => {
    waiting++
    return async () => {
      waiting--
      const start = performance.now()
      running = { work, start }
      try {
        await run()
      } catch (error) {
        errors.add(1, { work })
        throw error
      } finally {
        elapsed.set(work, elapsed.get(work)! + (performance.now() - start))
        running = undefined
      }
    }
  }
}

// The socket count is observable even on an idle pod. Latency instruments only
// produce series for categories actually seen. Never attach request data here.
export function createTelemetry(env: NodeJS.ProcessEnv = process.env): GameTelemetry {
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
  const http = meter.createHistogram('trace7_http_request_duration_seconds', {
    ...duration, description: 'Time from request arrival to response completion or disconnect.',
  })
  const wait = meter.createHistogram('trace7_websocket_queue_wait_seconds', {
    ...duration, description: 'Time an incoming game frame waits in the serialized game queue.',
  })
  const command = meter.createHistogram('trace7_websocket_command_duration_seconds', {
    ...duration, description: 'Time spent handling a dequeued game frame.',
  })
  // Keep the outcome breakdown on the coarse histogram. Crossing every
  // operation with outcomes would exceed the production scrape budget.
  const operation = meter.createHistogram('trace7_websocket_operation_duration_seconds', {
    unit: 's', description: 'Time spent handling a dequeued command by validated operation.',
    advice: { explicitBucketBoundaries: [0.01, 0.05, 0.1, 0.25, 0.5, 1, 1.5, 2.5, 5] },
  })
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

  // File allocation and live values are sampled independently every five minutes.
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
  let live: (Awaited<ReturnType<typeof liveStorageUsage>> & { at: number }) | undefined
  meter.createObservableGauge('trace7_postgres_live_bytes', {
    unit: 'By', description: 'Estimated live tuple bytes in game heaps and TOAST, including the replay steps subset.',
  }).addCallback(observer => {
    if (!live || performance.now() - live.at > 10 * 60 * 1000) return
    observer.observe(live.game, { component: 'game' })
    observer.observe(live.steps, { component: 'steps' })
  })
  meter.createObservableGauge('trace7_postgres_reusable_bytes', {
    unit: 'By', description: 'Estimated free space inside game heaps and TOAST available for reuse.',
  }).addCallback(observer => {
    if (!live || performance.now() - live.at > 10 * 60 * 1000) return
    observer.observe(live.reusable, { component: 'game' })
  })

  let stopping: Promise<void> | undefined
  return {
    gameplay: gameplayMetrics(meter),
    queued: queueMetrics(meter),
    storage(sample) { storage = { ...sample, at: performance.now() } },
    liveStorage(sample) { live = { ...sample, at: performance.now() } },
    http(method, route, status, ms) {
      if (!Number.isFinite(ms) || ms < 0) return
      const statusClass = Number.isInteger(status) && status >= 100 && status < 600
        ? Math.floor(status / 100) + 'xx' : status === 0 ? 'aborted' : 'other'
      http.record(ms / 1000, {
        method: method === 'GET' || method === 'HEAD' || method === 'POST' ? method : 'other',
        route: routes.includes(route) ? route : 'other',
        status_class: statusClass,
      })
    },
    socketUpgrade(outcome) {
      if (outcome === 'accepted') sockets++
      handshakes.add(1, { outcome: upgrades.includes(outcome) ? outcome : 'protocol' })
    },
    socketClosed(reason) {
      sockets = Math.max(0, sockets - 1)
      closes.add(1, { reason: closeReasons.includes(reason) ? reason : 'other' })
    },
    queueWait(ms) {
      if (Number.isFinite(ms) && ms >= 0) wait.record(ms / 1000)
    },
    command(request, outcome, ms) {
      if (!Number.isFinite(ms) || ms < 0) return
      // The dispatcher passes the allowlisted policy, never the raw wire operation.
      const kind = typeof request === 'string' ? request : request.access
      const path = typeof request === 'string' ? request : request.op
      command.record(ms / 1000, { kind, outcome: outcomes.includes(outcome) ? outcome : 'error' })
      operation.record(ms / 1000, { path })
    },
    shutdown() {
      // Readiness and graceful socket drain take priority over a final batch.
      stopping ??= provider.shutdown({ timeoutMillis: 400 }).catch(() => {})
      return stopping
    },
  }
}
