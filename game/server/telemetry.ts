import { randomUUID } from 'node:crypto'
import { OTLPMetricExporter } from '@opentelemetry/exporter-metrics-otlp-proto'
import { resourceFromAttributes } from '@opentelemetry/resources'
import { AggregationTemporality, MeterProvider, PeriodicExportingMetricReader } from '@opentelemetry/sdk-metrics'
import { storageTables, type storageUsage } from './storageUsage.ts'
import { gameplayMetrics, type GameplayTelemetry } from './gameplayTelemetry.ts'

const routes = ['health', 'api', 'asset', 'other'] as const
const kinds = ['hello', 'read', 'write', 'invalid'] as const
const outcomes = ['ok', 'rejected', 'error', 'disconnected'] as const
export type HttpRoute = (typeof routes)[number]
export type CommandKind = (typeof kinds)[number]
export type CommandOutcome = (typeof outcomes)[number]

export interface GameTelemetry {
  gameplay?: GameplayTelemetry
  storage?(sample: Awaited<ReturnType<typeof storageUsage>>, limit: number): void
  http(method: string | undefined, route: HttpRoute, status: number, durationMs: number): void
  socketOpened(): void
  socketClosed(): void
  queueWait(durationMs: number): void
  command(kind: CommandKind, outcome: CommandOutcome, durationMs: number): void
  shutdown(): Promise<void>
}

const noop = () => {}
const disabled: GameTelemetry = {
  http: noop, socketOpened: noop, socketClosed: noop, queueWait: noop, command: noop,
  async shutdown() {},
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
  let sockets = 0
  meter.createObservableGauge('trace7_websocket_connections', {
    description: 'Currently open game WebSocket connections on this process.',
  }).addCallback(observer => observer.observe(sockets))

  // The maintenance queue samples the shared database every five minutes.
  // Never issue queries from an exporter or report a stale size indefinitely.
  let storage: { bytes: number; sizes: Record<string, number | null>; limit: number; at: number } | undefined
  meter.createObservableGauge('trace7_postgres_bytes', {
    unit: 'By', description: 'Database allocation, write threshold and game table sizes including indexes and TOAST.',
  }).addCallback(observer => {
    if (!storage || performance.now() - storage.at > 10 * 60 * 1000) return
    observer.observe(storage.bytes, { component: 'database' })
    observer.observe(storage.limit, { component: 'write_limit' })
    for (const component of storageTables) {
      const bytes = storage.sizes[component]
      if (typeof bytes === 'number') observer.observe(bytes, { component })
    }
  })

  let stopping: Promise<void> | undefined
  return {
    gameplay: gameplayMetrics(meter),
    storage(sample, limit) { storage = { ...sample, limit, at: performance.now() } },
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
    socketOpened() { sockets++ },
    socketClosed() { sockets = Math.max(0, sockets - 1) },
    queueWait(ms) {
      if (Number.isFinite(ms) && ms >= 0) wait.record(ms / 1000)
    },
    command(kind, outcome, ms) {
      if (Number.isFinite(ms) && ms >= 0) command.record(ms / 1000, {
        kind: kinds.includes(kind) ? kind : 'invalid',
        outcome: outcomes.includes(outcome) ? outcome : 'error',
      })
    },
    shutdown() {
      // Readiness and graceful socket drain take priority over a final batch.
      stopping ??= provider.shutdown({ timeoutMillis: 400 }).catch(() => {})
      return stopping
    },
  }
}
