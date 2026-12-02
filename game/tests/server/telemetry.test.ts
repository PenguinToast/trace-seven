import assert from 'node:assert/strict'
import test from 'node:test'
import { createServer } from 'node:http'
import { once } from 'node:events'
import { OTLPMetricExporter } from '@opentelemetry/exporter-metrics-otlp-proto'
import { AggregationTemporality, DataPointType, type ResourceMetrics } from '@opentelemetry/sdk-metrics'
import { createTelemetry, type HttpRoute } from '../../server/telemetry.ts'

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
  telemetry.socketOpened()
  telemetry.socketOpened()
  telemetry.socketClosed()
  telemetry.storage!({ bytes: 9000, sizes: { steps: 8123, receipts: 0, accounts: null, 'test-secret': 7 } }, 10000)
  telemetry.queueWait(25)
  telemetry.command('write', 'ok', 550)
  telemetry.command('write', 'ok', 150)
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
    { database: 9000, write_limit: 10000, steps: 8123, receipts: 0 })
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
  const queue = metrics.find(metric => metric.descriptor.name === 'trace7_websocket_queue_wait_seconds')
  assert.ok(queue?.dataPointType === DataPointType.HISTOGRAM)
  assert.equal(queue.dataPoints[0].value.sum, 0.025)
  const command = metrics.find(metric => metric.descriptor.name === 'trace7_websocket_command_duration_seconds')
  assert.ok(command?.dataPointType === DataPointType.HISTOGRAM)
  assert.equal(command.aggregationTemporality, AggregationTemporality.CUMULATIVE)
  assert.equal(command.dataPoints[0].value.count, 2)
  assert.ok(Math.abs(command.dataPoints[0].value.sum! - 0.7) < 1e-12)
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
