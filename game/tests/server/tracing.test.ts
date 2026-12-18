import assert from 'node:assert/strict'
import test from 'node:test'
import { OTLPMetricExporter } from '@opentelemetry/exporter-metrics-otlp-proto'
import { DataPointType, type ResourceMetrics } from '@opentelemetry/sdk-metrics'
import { createTelemetry, type HttpRoute } from '../../server/telemetry.ts'
import { commandNames, commandPolicy } from '../../server/commands.ts'
import {
  annotateCommand, annotateStep, archiveYield, attachWorkerTrace, captureWorkerTrace,
  createTracing, sampleCommand, sampleHttp, traceDisconnected, traceException, traceMatch, traceOwner, traceRequest,
  traceStep, tracingActive,
} from '../../server/tracing.ts'

const env = {
  OTEL_EXPORTER_OTLP_TRACES_ENDPOINT: 'http://127.0.0.1:4318/custom/traces',
  OTEL_RESOURCE_ATTRIBUTES: 'deployment.environment.name=production',
  POD_UID: '09bb04d5-b13e-421d-bfd3-a4ff778c753f', GAME_RELEASE_NUMBER: '122',
}

test('tail sampling separates slow work, queue delays, rare failures and routine traffic', () => {
  assert.equal(sampleCommand('move', 'ok', 250, 100, 0.005), false)
  assert.equal(sampleCommand('move', 'ok', 250.01, 0, 0.99), true)
  assert.equal(sampleCommand('move', 'ok', 0, 100.01, 0.99), true)
  assert.equal(sampleCommand('move', 'ok', 0, 0, 0.0049), true)
  assert.equal(sampleCommand('invalid', 'rejected', 0, 0, 0.01), false)
  assert.equal(sampleCommand('invalid', 'rejected', 0, 0, 0.0099), true)
  assert.equal(sampleCommand('move', 'error', 0, 0, 0.99), true)
  for (const op of commandNames) {
    assert.ok(sampleCommand(op, 'rejected', 1, 1, 0.99))
    assert.ok(sampleCommand(op, 'disconnected', 1, 1, 0.99))
    assert.equal(sampleCommand(op, 'ok', 1, 1, 0.99), ['history', 'log', 'rewind'].includes(op))
  }
  assert.equal(sampleHttp('health', '2xx', 1000, 0), false)
  assert.equal(sampleHttp('health', '5xx', 1, 0.99), true)
  assert.equal(sampleHttp('api', 'aborted', 1, 0.99), true)
  assert.equal(sampleHttp('api', '2xx', 250, 0.005), false)
  assert.equal(sampleHttp('api', '2xx', 250.01, 0.99), true)
  assert.equal(sampleHttp('api', '4xx', 1, 0.01), false)
  assert.equal(sampleHttp('api', '4xx', 1, 0.0099), true)
})

test('rejected writes and successful recoveries survive a full queue of ordinary samples', async t => {
  let body = ''
  t.mock.method(globalThis, 'fetch', async (_url: string, init: RequestInit) => {
    body = String(init.body)
    return Response.json({})
  })
  const tracing = createTelemetry(env)
  for (let i = 0; i < 256; i++) tracing.http('GET', 'asset', 200, 300)
  await tracing.queued('command', async () => {
    traceRequest({ op: 'solo', puzzle: 'private-puzzle', puzzleKey: 'private-link' })
    annotateCommand({ write_result: 'rolled_back' })
    tracing.command(commandPolicy('solo', true), 'rejected', 1, 'open_limit')
  })()
  await tracing.queued('command', async () => {
    traceException(Error('Comment too long'))
    tracing.command(commandPolicy('postPuzzleComment', false), 'rejected', 1)
  })()
  for (const write_result of ['replayed', 'committed'] as const) {
    await tracing.queued('command', async () => {
      traceOwner('b'.repeat(64))
      traceRequest({ op: 'move', key: '1.8', revision: 29 })
      if (write_result === 'committed') annotateCommand({ reconnect: 'retry' })
      annotateCommand({ write_result })
      tracing.command(commandPolicy('move', true), 'ok', 1)
    })()
  }
  await tracing.shutdown()
  assert.doesNotMatch(body, /private-puzzle|private-link|user_id|move_action|requested_revision/)
  type Span = { name: string; attributes: { key: string; value: { stringValue?: string } }[] }
  const spans: Span[] = JSON.parse(body).resourceSpans[0].scopeSpans[0].spans
  const roots = spans.filter(s => s.name === 'ws.command').map(s =>
    Object.fromEntries(s.attributes.map(a => [a.key, a.value.stringValue])))
  assert.deepEqual(roots.map(s => s.operation), ['solo', 'postPuzzleComment', 'move', 'move'])
  assert.equal(roots[0].solo_mode, 'puzzle')
  assert.equal(roots[0].rejection, 'open_limit')
  assert.equal(roots[1].rejection, 'validation')
  assert.equal(roots[1]['exception.message'], 'Comment too long')
  assert.equal(roots[2].write_result, 'replayed')
  assert.equal(roots[3].write_result, 'committed')
  assert.equal(roots[3].reconnect, 'retry')
})

test('rejected write counts keep a fixed label set without a trace exporter', async t => {
  const metrics: ResourceMetrics[] = []
  t.mock.method(OTLPMetricExporter.prototype, 'export', (...[batch, done]: Parameters<OTLPMetricExporter['export']>) => {
    metrics.push(batch)
    done({ code: 0 })
  })
  const telemetry = createTelemetry({ OTEL_EXPORTER_OTLP_METRICS_ENDPOINT: 'http://127.0.0.1:4318/v1/metrics' })
  await new Promise<void>(done => setImmediate(done))
  telemetry.command(commandPolicy('move', true), 'rejected', 1, 'stale_board')
  telemetry.command(commandPolicy('solo', true), 'rejected', 1, 'open_limit')
  telemetry.command(commandPolicy('solo', true), 'rejected', 1, 'session')
  telemetry.command(commandPolicy('abandonHeist', true), 'rejected', 1, 'heist_changed')
  telemetry.command(commandPolicy('postPuzzleComment', false), 'rejected', 1)
  telemetry.command(commandPolicy('move', true), 'ok', 1)
  telemetry.command(commandPolicy('watch', true), 'rejected', 1, 'session')
  await telemetry.shutdown()
  const counts = (batch: ResourceMetrics) => {
    const metric = batch.scopeMetrics.flatMap(s => s.metrics)
      .find(m => m.descriptor.name === 'trace7_websocket_write_rejections_total')
    assert.ok(metric?.dataPointType === DataPointType.SUM)
    return metric.dataPoints.map(p => [p.attributes.path, p.attributes.reason, p.value].join('/')).sort()
  }
  const final = counts(metrics.at(-1)!)
  assert.deepEqual(counts(metrics[0]), final.map(row => row.replace(/\d+$/, '0')))
  assert.deepEqual(final.filter(row => !row.endsWith('/0')), [
    'abandonHeist/heist_changed/1', 'move/stale_board/1', 'other/other/1', 'solo/open_limit/1', 'solo/session/1',
  ])
})

test('post-commit delivery, pre-dispatch disconnects and bot failures retain independent context', async t => {
  let body = ''
  t.mock.method(globalThis, 'fetch', async (_url: string, init: RequestInit) => {
    body = String(init.body)
    return Response.json({})
  })
  const tracing = createTracing(env, () => {})!
  const match = { id: 'test_board_1'.repeat(2), head: 17, revision: 20, branch: 1 }
  const owner = 'a'.repeat(64)
  await tracing.queued('command', async () => {
    traceMatch(match)
    traceOwner(owner)
    traceRequest({ op: 'move', key: 'run/2.3', match: match.id })
    annotateCommand({ write_result: 'committed' })
    for (let i = 0; i < 35; i++) await traceStep('db.get', async () => {})
    await traceStep('ws.publish', async () => {
      traceMatch({ ...match, revision: 21 })
      traceException(new TypeError('Unexpected publish state for seat 2, token=hidden-value'))
      annotateCommand({ delivery_failure: 1 })
    })
    tracing.command(commandPolicy('move', true), 'ok')
  })()
  await tracing.queued('command', async () => {
    traceDisconnected('move', owner, { match: match.id, key: 'next/1.' + 'S'.repeat(43) })
  })()
  await tracing.queued('bot', async () => { traceOwner(owner) })()
  await tracing.queued('bot', async () => {
    traceMatch(match)
    traceOwner('b'.repeat(64))
    traceException(Error('Missing playable state'))
  })()
  await tracing.shutdown()
  assert.doesNotMatch(body, /hidden-value|SSSSSSSS/)
  type Span = { name: string; parentSpanId?: string; attributes: { key: string; value: { stringValue?: string; intValue?: string } }[] }
  const spans: Span[] = JSON.parse(body).resourceSpans[0].scopeSpans[0].spans
  const roots = spans.filter(s => !s.parentSpanId)
  assert.deepEqual(roots.map(s => s.name), ['ws.command', 'ws.command', 'game.job'])
  const [delivery, dropped, bot] = roots.map(s =>
    Object.fromEntries(s.attributes.map(a => [a.key, a.value.stringValue ?? a.value.intValue])))
  assert.equal(delivery.outcome, 'ok')
  assert.equal(delivery.write_result, 'committed')
  assert.equal(delivery.delivery_failure, '1')
  assert.equal(delivery['exception.type'], 'TypeError')
  assert.equal(delivery['exception.message'], 'Unexpected publish state for seat 2, token=[REDACTED]')
  assert.equal(delivery.move_action, '2.3')
  assert.equal(delivery.match_revision, '20')
  assert.equal(dropped.outcome, 'disconnected')
  assert.equal(dropped.operation, 'move')
  assert.equal(dropped.user_id, owner)
  assert.equal(dropped.match_id, match.id)
  assert.equal(dropped.move_action, undefined)
  assert.equal(bot.operation, 'bot')
  assert.equal(bot.user_id, 'b'.repeat(64))
  assert.equal(bot['exception.message'], 'Missing playable state')
})

test('a burst of deep exceptions preserves failure records and marks omitted stacks', async t => {
  let body = ''
  t.mock.method(globalThis, 'fetch', async (_url: string, init: RequestInit) => {
    body = String(init.body)
    return Response.json({})
  })
  const tracing = createTracing(env, () => {})!
  const error = Error('Unexpected decision 42')
  error.stack = 'Error: ' + error.message + '\n    at dispatch (/srv/netrunner/game/server.ts:123:45)'.repeat(110)
  for (let i = 0; i < 140; i++) await tracing.queued('bot', async () => traceException(error))()
  await tracing.shutdown()
  assert.ok(Buffer.byteLength(body) < 524288)
  assert.equal(JSON.parse(body).resourceSpans[0].scopeSpans[0].spans.length, 140)
  assert.equal(body.match(/Unexpected decision 42/g)?.length, 140)
  assert.match(body, /exception\.stacktrace/)
  assert.match(body, /stack_incomplete/)
})

test('a burst of multi-byte messages retains a contiguous prefix per error within the wire budget', async t => {
  let body = ''
  t.mock.method(globalThis, 'fetch', async (_url: string, init: RequestInit) => {
    body = String(init.body)
    return Response.json({})
  })
  const tracing = createTracing(env, () => {})!
  const message = 'Unexpected archive result: ' + '位置 🎲 '.repeat(540)
  for (let i = 0; i < 72; i++) await tracing.queued('bot', async () => traceException(Error(message)))()
  await tracing.shutdown()
  assert.ok(Buffer.byteLength(body) < 524288)
  type Span = { attributes: { key: string; value: { stringValue?: string; intValue?: string } }[] }
  const spans: Span[] = JSON.parse(body).resourceSpans[0].scopeSpans[0].spans
  assert.equal(spans.length, 72)
  for (const { attributes } of spans) {
    const fields = Object.fromEntries(attributes.map(a => [a.key, a.value.stringValue ?? a.value.intValue]))
    const kept = ['exception.message', 'exception.message.2', 'exception.message.3', 'exception.message.4']
      .map(key => fields[key]).join('')
    assert.ok(kept && message.startsWith(kept))
    assert.equal(fields.message_incomplete, '1')
    assert.ok(!fields['exception.message.3'] && !fields['exception.message.4'])
  }
})

test('queue attribution and parentage survive long reads, backlog and overflow without metrics', async t => {
  let body = ''
  t.mock.method(globalThis, 'fetch', async (url: string, init: RequestInit) => {
    assert.equal(url, env.OTEL_EXPORTER_OTLP_TRACES_ENDPOINT)
    assert.equal(init.redirect, 'error')
    body = String(init.body)
    return Response.json({})
  })
  const telemetry = createTelemetry(env)
  let next!: () => Promise<void>
  await telemetry.queued('archive', async () => {
    // A concurrent game command must neither inherit nor clear the archive blocker.
    await telemetry.queued('command', async () => telemetry.command(commandPolicy('rewind', true), 'ok', 1))()
    next = telemetry.queued('archive', async () => telemetry.command(commandPolicy('history', true), 'ok', 1))
    await traceStep('game.reconstruct', async () => {
      archiveYield(1.25)
      archiveYield(0.5)
      for (let i = 0; i < 80; i++) await traceStep('db.archive_read', async () => annotateStep({ rows: 100 }))
      annotateStep({ reader: 'history', outcome: 'cold', steps: 8000 })
    })
    await traceStep('db.commit', async () => {})
    telemetry.command(commandPolicy('history', true), 'ok', 1)
  })()
  await next()
  await telemetry.queued('command', async () => telemetry.command(commandPolicy('rewind', true), 'ok', 1), 'log')()
  telemetry.http('private-trace-value', 'private-trace-value' as HttpRoute, 500, 12)
  for (let i = 0; i < 300; i++) telemetry.http('GET', 'asset', 200, 300)
  await assert.rejects(telemetry.queued('command', async () => {
    throw Error('Exception during dispatch password=private-trace-value')
  })(), /private-trace-value/)
  assert.equal(body, '')
  await telemetry.shutdown()
  assert.ok(body.length < 524288 && !body.includes('private-trace-value'))
  type Span = { name: string; traceId: string; spanId: string; parentSpanId?: string; status?: { code: number }
    flags: number; startTimeUnixNano: string; endTimeUnixNano: string
    attributes: { key: string; value: { stringValue?: string; intValue?: string } }[] }
  const spans: Span[] = JSON.parse(body).resourceSpans[0].scopeSpans[0].spans
  const attrs = (s: Span) => Object.fromEntries(s.attributes.map(a => [a.key, a.value.stringValue ?? a.value.intValue]))
  assert.ok(spans.length <= 256)
  assert.equal(new Set(spans.map(s => s.spanId)).size, spans.length)
  const roots = spans.filter(s => s.name === 'ws.command')
  const http = spans.find(s => s.name === 'http.request' && s.status?.code === 2)!
  assert.deepEqual(attrs(http), { method: 'other', route: 'other', operation: 'other', status_class: '5xx', status_code: '500' })
  assert.equal(roots.length, 5)
  assert.equal(roots[4].status?.code, 2)
  assert.equal(attrs(roots[1]).truncated, '1')
  assert.equal(attrs(roots[1]).archive_yield_us, '1750')
  assert.equal(attrs(roots[0]).archive_yield_us, undefined)
  assert.equal(attrs(spans.find(s => s.name === 'game.reconstruct')!).steps, '8000')
  assert.ok(spans.some(s => s.name === 'db.commit'))
  const wait = (index: number) => attrs(spans.find(s => s.name === 'ws.queue_wait' && s.traceId === roots[index].traceId)!)
  assert.equal(wait(0).queue, 'game')
  assert.equal(wait(0).blocked_by, 'idle')
  assert.equal(wait(2).queue, 'archive')
  assert.equal(wait(2).blocked_by_operation, 'history')
  assert.equal(wait(3).blocked_by, 'socket')
  assert.equal(wait(3).blocked_by_operation, 'log')
  for (const span of spans) {
    assert.match(span.traceId, /^[0-9a-f]{32}$/)
    assert.match(span.spanId, /^[0-9a-f]{16}$/)
    assert.equal(span.flags, 1)
    assert.ok(BigInt(span.endTimeUnixNano) >= BigInt(span.startTimeUnixNano))
    if (span.parentSpanId) {
      const parent = spans.find(s => s.spanId === span.parentSpanId && s.traceId === span.traceId)
      assert.ok(parent && BigInt(parent.startTimeUnixNano) <= BigInt(span.startTimeUnixNano) &&
        BigInt(parent.endTimeUnixNano) >= BigInt(span.endTimeUnixNano))
    }
  }
})

test('worker spans retain their clock, parentage and failure without copying the reply into the trace', async t => {
  let body = ''
  t.mock.method(globalThis, 'fetch', async (_url: string, init: RequestInit) => {
    body = String(init.body)
    return Response.json({})
  })
  assert.deepEqual(await captureWorkerTrace(false, async () => tracingActive()), { result: false })
  const tracing = createTracing(env, () => {})!
  let elapsed = 0
  await tracing.queued('archive', async () => {
    await traceStep('ws.authorize', async () => {})
    const { result, trace } = structuredClone(await captureWorkerTrace(tracingActive(), async () => {
      try {
        await traceStep('db.transaction', () => traceStep('ws.dispatch', async () => {
          await traceStep('db.archive_read', async () => annotateStep({ rows: 47 }))
          throw Error('private error')
        }))
      } catch {
        annotateCommand({ error_type: 'database' })
      }
      return 'private reply'
    }))
    assert.equal(result, 'private reply')
    assert.ok(trace)
    // Simulate a worker with a different time origin while keeping the same
    // absolute timestamps. Ignoring the offset would collapse all durations.
    elapsed = trace.spans[0].end - trace.spans[0].start
    trace.origin -= 5000
    for (const span of trace.spans) {
      span.start += 5000
      span.end += 5000
    }
    attachWorkerTrace(trace)
    tracing.command(commandPolicy('log', true), 'error')
  })()
  await tracing.shutdown()
  assert.doesNotMatch(body, /private/)
  type Span = { name: string; traceId: string; spanId: string; parentSpanId?: string; status?: { code: number }
    startTimeUnixNano: string; endTimeUnixNano: string
    attributes: { key: string; value: { stringValue?: string; intValue?: string } }[] }
  const spans: Span[] = JSON.parse(body).resourceSpans[0].scopeSpans[0].spans
  const [root, , , transaction, dispatch, read] = spans
  assert.deepEqual(spans.map(s => s.name), [
    'ws.command', 'ws.queue_wait', 'ws.authorize', 'db.transaction', 'ws.dispatch', 'db.archive_read',
  ])
  assert.ok(spans.every(s => s.traceId === root.traceId))
  assert.equal(transaction.parentSpanId, root.spanId)
  assert.equal(dispatch.parentSpanId, transaction.spanId)
  assert.equal(read.parentSpanId, dispatch.spanId)
  assert.equal(dispatch.status?.code, 2)
  assert.equal(root.attributes.find(a => a.key === 'error_type')?.value.stringValue, 'database')
  assert.equal(read.attributes.find(a => a.key === 'rows')?.value.intValue, '47')
  const ns = BigInt(transaction.endTimeUnixNano) - BigInt(transaction.startTimeUnixNano)
  assert.ok(Math.abs(Number(ns) - elapsed * 1e6) <= 1)
})

test('an aborted HTTP request freezes its own work while another account request completes', async t => {
  let body = ''
  t.mock.method(globalThis, 'fetch', async (_url: string, init: RequestInit) => {
    body = String(init.body)
    return Response.json({})
  })
  const telemetry = createTelemetry(env)
  let release!: () => void
  const gate = new Promise<void>(resolve => { release = resolve })
  const aborted = telemetry.startHttp!('POST', '/api/login', performance.now())
  const work = aborted.run(() => traceStep('db.transaction', () => traceStep('db.lock', async () => {
    await gate
    await traceStep('db.save', async () => {})
    throw Error('private failure')
  })))
  const other = telemetry.startHttp!('GET', '/api/private-path', performance.now())
  await other.run(() => traceStep('auth.google', async () => {}))
  telemetry.http('POST', 'api', 0, 10, aborted)
  telemetry.http('GET', 'api', 503, 8, other)
  release()
  await assert.rejects(work, /private failure/)
  await telemetry.shutdown()
  assert.doesNotMatch(body, /private|db.save/)
  type Span = { name: string; traceId: string; spanId: string; parentSpanId?: string; endTimeUnixNano: string
    attributes: { key: string; value: { stringValue?: string; intValue?: string } }[] }
  const spans: Span[] = JSON.parse(body).resourceSpans[0].scopeSpans[0].spans
  const [login, transaction, lock, unknown, google] = spans
  const fields = (s: Span) => Object.fromEntries(s.attributes.map(a => [a.key, a.value.stringValue ?? a.value.intValue]))
  assert.deepEqual(spans.map(s => s.name), ['http.request', 'db.transaction', 'db.lock', 'http.request', 'auth.google'])
  assert.deepEqual(fields(login), { method: 'POST', route: 'api', operation: 'login', status_class: 'aborted' })
  assert.equal(fields(unknown).operation, 'other')
  assert.notEqual(login.traceId, unknown.traceId)
  assert.equal(google.parentSpanId, unknown.spanId)
  assert.equal(transaction.parentSpanId, login.spanId)
  assert.equal(lock.parentSpanId, transaction.spanId)
  for (const step of [transaction, lock]) {
    assert.equal(step.endTimeUnixNano, login.endTimeUnixNano)
    assert.equal(fields(step).incomplete, '1')
  }
})

test('a stalled trace export does not block a command, metrics or bounded shutdown', { timeout: 5000 }, async t => {
  let resolve!: (response: Response) => void
  const stalled = new Promise<Response>(done => { resolve = done })
  const fetch = t.mock.method(globalThis, 'fetch', () => stalled)
  const metrics: ResourceMetrics[] = []
  t.mock.method(OTLPMetricExporter.prototype, 'export', (...[batch, done]: Parameters<OTLPMetricExporter['export']>) => {
    metrics.push(batch)
    done({ code: 0 })
  })
  t.mock.timers.enable({ apis: ['setInterval'] })
  const telemetry = createTelemetry({ ...env, OTEL_EXPORTER_OTLP_METRICS_ENDPOINT: 'http://127.0.0.1:4318/v1/metrics' })
  await new Promise<void>(done => setImmediate(done))
  telemetry.http('GET', 'api', 500, 15)
  t.mock.timers.tick(5000)
  assert.equal(fetch.mock.callCount(), 1)
  // Unlike a real socket, the mocked fetch holds no event-loop reference.
  // Keep Node alive through the exporter's unref'ed shutdown timer.
  const socketTimeout = setTimeout(() => resolve(Response.error()), 3000)
  t.after(() => clearTimeout(socketTimeout))
  const start = performance.now()
  await telemetry.queued('command', async () => telemetry.command(commandPolicy('log', true), 'ok', 4))()
  t.mock.timers.tick(5000)
  assert.equal(fetch.mock.callCount(), 1)
  await telemetry.shutdown()
  assert.ok(performance.now() - start < 1500)
  const command = metrics.at(-1)?.scopeMetrics.flatMap(s => s.metrics)
    .find(m => m.descriptor.name === 'trace7_websocket_command_duration_seconds')
  assert.ok(command?.dataPointType === DataPointType.HISTOGRAM && command.dataPoints.some(p => p.value.count === 1))
  resolve(Response.json({}))
})

test('a refused, oversized, partial or unavailable OTLP response fails only its own batch', async t => {
  const fetch = t.mock.method(globalThis, 'fetch', async () => { throw Error('offline') })
  const success = Response.json({})
  for (const response of [undefined, new Response('', { status: 503 }), new Response(' '.repeat(5000) + '{}'),
    Response.json({ partialSuccess: { rejectedSpans: '1' } }), success]) {
    if (response) fetch.mock.mockImplementation(async () => response)
    const reports: string[] = []
    const tracing = createTracing(env, (result, count) => reports.push(result + count))!
    tracing.http({ route: 'api', method: 'GET', status_class: '5xx' }, 2)
    await tracing.shutdown()
    assert.deepEqual(reports, [response === success ? 'sent1' : 'failed1'])
  }
})
