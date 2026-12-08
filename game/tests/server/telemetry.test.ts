import assert from 'node:assert/strict'
import test from 'node:test'
import { createServer } from 'node:http'
import { once } from 'node:events'
import { OTLPMetricExporter } from '@opentelemetry/exporter-metrics-otlp-proto'
import { AggregationTemporality, DataPointType, type ResourceMetrics } from '@opentelemetry/sdk-metrics'
import { commandPolicy } from '../../server/commands.ts'
import { createTelemetry, type CloseReason, type HttpRoute } from '../../server/telemetry.ts'

test('the OTLP batch uses bounded labels, per-pod identity and cumulative second buckets', async t => {
  const batches: ResourceMetrics[] = []
  t.mock.method(OTLPMetricExporter.prototype, 'export', (...[batch, done]: Parameters<OTLPMetricExporter['export']>) => {
    batches.push(batch)
    done({ code: 0 })
  })
  const pod = '91b6f99f-8fa2-4d9c-aa23-5c834ae93c02'
  const telemetry = createTelemetry({
    OTEL_EXPORTER_OTLP_METRICS_ENDPOINT: 'http://127.0.0.1:4318/v1/metrics',
    POD_UID: pod, GAME_RELEASE_NUMBER: '83',
    OTEL_RESOURCE_ATTRIBUTES: 'private.thing=test-secret,deployment.environment.name=production,service.name=test-secret',
  })
  telemetry.http('GET', 'api', 200, 15)
  telemetry.http('test-secret', '/account?token=test-secret' as HttpRoute, 0, 10)
  telemetry.http('GET', 'health', 200, NaN)
  telemetry.socketUpgrade('origin')
  telemetry.socketUpgrade('accepted')
  telemetry.socketUpgrade('accepted')
  telemetry.socketUpgrade('accepted')
  telemetry.socketClosed('capacity')
  telemetry.socketClosed('test-secret' as CloseReason)
  telemetry.storage!({ bytes: 9000, estimates: true, sizes: { steps: 8123, receipts: 0, accounts: null, 'test-secret': 7 } })
  telemetry.liveStorage!({ game: 4100, steps: 3700, reusable: 2600 })
  telemetry.queueWait(25)
  telemetry.command(commandPolicy('move', true), 'ok', 550)
  telemetry.command(commandPolicy('rewind', true), 'ok', 150)
  telemetry.command(commandPolicy('history', true), 'ok', 1250)
  telemetry.command(commandPolicy('history', true), 'rejected', 5)
  telemetry.command('invalid', 'rejected', 10)
  // A failed maintenance job must propagate to the queue's normal handler.
  // The next job is waiting and has consumed no queue time yet.
  const failed = telemetry.queued('maintenance', async () => { throw Error('test-secret') })
  telemetry.queued('bot', async () => {})
  await assert.rejects(failed(), /test-secret/)
  await telemetry.shutdown()
  await telemetry.shutdown()

  assert.equal(batches.length, 1)
  const batch = batches[0]
  assert.deepEqual(batch.resource.attributes, {
    'service.name': 'trace7', 'service.namespace': 'trace7', 'service.instance.id': pod,
    'service.version': '83', 'deployment.environment.name': 'production',
  })
  const metrics = batch.scopeMetrics.flatMap(scope => scope.metrics)
  // An idle pod reports zero game counters without fabricating latency samples.
  const baseline = metrics.find(metric => metric.descriptor.name === 'trace7_matches_finished_total')
  assert.ok(baseline?.dataPoints.some(point => point.attributes.difficulty === 'adaptive'))
  assert.ok(baseline?.dataPoints.every(point => point.value === 0))
  assert.ok(!metrics.some(metric => metric.descriptor.name === 'trace7_match_duration_seconds'))
  assert.ok(!JSON.stringify(metrics).includes('test-secret'))
  const storage = metrics.find(metric => metric.descriptor.name === 'trace7_postgres_bytes')
  assert.ok(storage?.dataPointType === DataPointType.GAUGE)
  assert.deepEqual(Object.fromEntries(storage.dataPoints.map(p => [String(p.attributes.component), p.value])),
    { database: 9000, steps: 8123, receipts: 0 })
  const live = metrics.find(metric => metric.descriptor.name === 'trace7_postgres_live_bytes')
  assert.deepEqual(live?.dataPoints.map(p => [p.attributes.component, p.value]), [['game', 4100], ['steps', 3700]])
  assert.equal(metrics.find(metric => metric.descriptor.name === 'trace7_postgres_reusable_bytes')?.dataPoints[0].value, 2600)
  const http = metrics.find(metric => metric.descriptor.name === 'trace7_http_request_duration_seconds')
  assert.ok(http?.dataPointType === DataPointType.HISTOGRAM)
  assert.equal(http.dataPoints.length, 2)
  const good = http.dataPoints.find(point => point.attributes.route === 'api')
  assert.deepEqual(good?.attributes, { method: 'GET', route: 'api', status_class: '2xx' })
  assert.equal(good.value.sum, 0.015)
  assert.deepEqual(http.dataPoints.find(point => point.attributes.route === 'other')?.attributes,
    { method: 'other', route: 'other', status_class: 'aborted' })
  const sockets = metrics.find(metric => metric.descriptor.name === 'trace7_websocket_connections')
  assert.equal(sockets?.dataPoints[0].value, 1)
  const upgrades = metrics.find(metric => metric.descriptor.name === 'trace7_websocket_upgrades_total')
  assert.ok(upgrades?.dataPointType === DataPointType.SUM)
  assert.equal(upgrades.dataPoints.find(p => p.attributes.outcome === 'accepted')?.value, 3)
  assert.equal(upgrades.dataPoints.find(p => p.attributes.outcome === 'origin')?.value, 1)
  const closes = metrics.find(metric => metric.descriptor.name === 'trace7_websocket_closes_total')
  assert.ok(closes?.dataPointType === DataPointType.SUM)
  assert.equal(closes.dataPoints.find(p => p.attributes.reason === 'capacity')?.value, 1)
  assert.equal(closes.dataPoints.find(p => p.attributes.reason === 'other')?.value, 1)
  assert.equal(closes.dataPoints.find(p => p.attributes.reason === 'heartbeat_timeout')?.value, 0)
  const queue = metrics.find(metric => metric.descriptor.name === 'trace7_websocket_queue_wait_seconds')
  assert.ok(queue?.dataPointType === DataPointType.HISTOGRAM)
  assert.equal(queue.dataPoints[0].value.sum, 0.025)
  assert.equal(metrics.find(m => m.descriptor.name === 'trace7_queue_waiting')?.dataPoints[0].value, 1)
  const busy = metrics.find(m => m.descriptor.name === 'trace7_queue_busy_seconds_total')
  assert.ok(busy?.dataPointType === DataPointType.SUM)
  assert.equal(busy.dataPoints.find(p => p.attributes.work === 'bot')?.value, 0)
  assert.ok(busy.dataPoints.some(p => p.attributes.work === 'maintenance' && p.value > 0))
  const errors = metrics.find(m => m.descriptor.name === 'trace7_queue_errors_total')
  assert.ok(errors?.dataPointType === DataPointType.SUM)
  assert.deepEqual(errors.dataPoints.filter(p => p.value).map(p => p.attributes.work), ['maintenance'])
  const command = metrics.find(metric => metric.descriptor.name === 'trace7_websocket_command_duration_seconds')
  assert.ok(command?.dataPointType === DataPointType.HISTOGRAM)
  assert.equal(command.aggregationTemporality, AggregationTemporality.CUMULATIVE)
  assert.equal(command.dataPoints[0].value.count, 2)
  assert.ok(Math.abs(command.dataPoints[0].value.sum! - 0.7) < 1e-12)
  const operations = metrics.find(metric => metric.descriptor.name === 'trace7_websocket_operation_duration_seconds')
  assert.ok(operations?.dataPointType === DataPointType.HISTOGRAM)
  assert.deepEqual(operations.dataPoints.map(p => [p.attributes, p.value.count, p.value.sum]), [
    [{ path: 'move' }, 1, 0.55], [{ path: 'rewind' }, 1, 0.15],
    [{ path: 'history' }, 2, 1.255], [{ path: 'invalid' }, 1, 0.01],
  ])
})

test('an unconfigured exporter is inert and a stalled receiver cannot delay shutdown', { timeout: 5000 }, async t => {
  const disabled = createTelemetry({ OTEL_EXPORTER_OTLP_ENDPOINT: 'http://127.0.0.1:4318' })
  assert.equal(disabled, createTelemetry({}))
  await disabled.shutdown()

  let received = false
  const sink = createServer(async (req, res) => {
    const chunks: Buffer[] = []
    for await (const chunk of req) chunks.push(chunk)
    received = req.url === '/v1/metrics' && req.headers['content-type'] === 'application/x-protobuf' &&
      Buffer.concat(chunks).includes(Buffer.from('trace7_websocket_connections'))
    // Deliberately leave the response pending, like an overloaded collector.
    req.on('error', () => {})
    res.on('error', () => {})
  })
  sink.listen(0, '127.0.0.1')
  await once(sink, 'listening')
  t.after(() => {
    sink.closeAllConnections()
    sink.close()
  })
  const addr = sink.address()
  assert.ok(addr && typeof addr === 'object')
  const telemetry = createTelemetry({ OTEL_EXPORTER_OTLP_METRICS_ENDPOINT: `http://127.0.0.1:${addr.port}/v1/metrics` })
  const started = performance.now()
  await telemetry.shutdown()
  assert.ok(received)
  assert.ok(performance.now() - started < 1500)
})
