import assert from 'node:assert/strict'
import { once } from 'node:events'
import { createServer } from 'node:http'
import test from 'node:test'
import { OTLPMetricExporter } from '@opentelemetry/exporter-metrics-otlp-proto'
import { DataPointType, type ResourceMetrics } from '@opentelemetry/sdk-metrics'
import { decks } from '../../catalog.ts'
import { adaptiveLevel } from '../../protocol.ts'
import { matchStore } from '../../server/matchStore.ts'
import { gameSchema } from '../../server/schema.ts'
import { createTelemetry } from '../../server/telemetry.ts'
import { localServer, nextRevision, session, testDB } from './testServer.ts'
import { proxy, publicOrigin } from './publicServer.ts'

test('public HTTP and guest game commands reach the private OTLP collector without player data', {
  timeout: 20000,
  skip: process.platform === 'win32' && 'Requires POSIX signal delivery for the final telemetry export',
}, async t => {
  const exports: Buffer[] = []
  const traces: Buffer[] = []
  const collector = createServer(async (req, res) => {
    const chunks: Buffer[] = []
    for await (const chunk of req) chunks.push(chunk)
    if (req.method === 'POST' && req.url === '/v1/traces' && req.headers['content-type'] === 'application/json') {
      traces.push(Buffer.concat(chunks))
      res.writeHead(200, { 'Content-Type': 'application/json' }).end('{}')
      return
    }
    if (req.method !== 'POST' || req.url !== '/v1/metrics' || req.headers['content-type'] !== 'application/x-protobuf') {
      res.writeHead(400).end()
      return
    }
    exports.push(Buffer.concat(chunks))
    res.writeHead(200, { 'Content-Type': 'application/x-protobuf' }).end()
  })
  collector.listen(0, '127.0.0.1')
  await once(collector, 'listening')
  t.after(() => new Promise<void>(resolve => collector.close(() => resolve())))
  const address = collector.address()
  assert.ok(address && typeof address !== 'string')
  const pod = '91b6f99f-8fa2-4d9c-aa23-5c834ae93c02'
  const privateInput = 'private-metric-test-input'
  const game = await localServer(t, {
    PUBLIC_ORIGIN: publicOrigin,
    POD_UID: pod, GAME_RELEASE_NUMBER: '83',
    OTEL_RESOURCE_ATTRIBUTES: 'deployment.environment.name=production,private.input=' + privateInput,
    OTEL_EXPORTER_OTLP_METRICS_ENDPOINT: `http://127.0.0.1:${address.port}/v1/metrics`,
    OTEL_EXPORTER_OTLP_TRACES_ENDPOINT: `http://127.0.0.1:${address.port}/v1/traces`,
  })

  const account = await proxy(game.url)('account?probe=' + privateInput)
  assert.equal(account.status, 200)
  assert.ok(account.guestCookie)
  const player = await game.browserGuest(account.guestCookie)
  t.after(() => player.ws.terminate())
  await player.send('playSpeed', { speed: 1 })
  await assert.rejects(player.send('rewind', { match: privateInput }), /unavailable|not found|invalid/i)
  await assert.rejects(player.send(privateInput), /Unknown request/)
  const match = await player.send('solo', {
    side: 'corp', level: adaptiveLevel, deck: decks['starter-corp'], enemy: decks['starter-runner'],
  })
  const botMove = nextRevision(player.ws, match, 2)
  await session(match).move(player, 'keep')
  await botMove
  await session(match).move(player, 'concede')
  await player.send('history', { match }, privateInput)
  await session(match).history(player)
  const closed = once(player.ws, 'close')
  player.ws.close()
  await closed
  await game.stop()

  // OTLP protobuf stores names and string attributes verbatim. The instrument
  // tests cover the numeric values. This checks the full game-to-collector path.
  const exported = Buffer.concat(exports)
  for (const field of ['trace7_http_request_duration_seconds', 'api', '2xx', 'trace7_websocket_connections',
    'trace7_websocket_queue_wait_seconds', 'trace7_websocket_command_duration_seconds',
    'trace7_websocket_operation_duration_seconds', 'playSpeed', 'rewind', 'move',
    'trace7_websocket_upgrades_total', 'trace7_websocket_closes_total',
    'trace7_queue_busy_seconds_total', 'trace7_queue_waiting', 'trace7_restores_total',
    'trace7_ai_think_seconds', 'trace7_ai_attempts_total', 'trace7_match_duration_seconds',
    'hello', 'read', 'write', 'invalid', 'rejected']) {
    assert.ok(exported.includes(field), `Missing OTLP field: ${field}`)
  }
  for (const body of [exported, ...traces]) {
    assert.equal(body.includes(privateInput), false)
    assert.equal(body.includes(match), false)
    assert.equal(body.includes(account.guestCookie.split('=')[1]), false)
    assert.equal(body.includes('WITH RECURSIVE'), false)
  }

  // The same saved branch should produce a cold read and a cache hit in
  // separate traces. Only the first request should expand archived boards.
  type Attributes = { attributes?: { key: string; value: { stringValue?: string } }[] }
  type Span = Attributes & { name: string; traceId: string; spanId: string; parentSpanId?: string }
  type Batch = { resource: Attributes; scopeSpans: { spans: Span[] }[] }
  const labels = (item: Attributes) => Object.fromEntries((item.attributes ?? []).map(a => [a.key, a.value.stringValue]))
  const spans = traces.flatMap(body => {
    const groups: Batch[] = JSON.parse(body.toString()).resourceSpans
    return groups.flatMap(group => {
      assert.deepEqual(labels(group.resource), {
        'service.name': 'trace7', 'service.namespace': 'trace7', 'service.instance.id': pod,
        'service.version': '83', 'deployment.environment.name': 'production',
      })
      return group.scopeSpans.flatMap(scope => scope.spans)
    })
  })
  const roots = spans.filter(s => s.name === 'ws.command')
  const rejected = roots.find(s => labels(s).operation === 'rewind' && labels(s).outcome === 'rejected')!
  assert.equal(labels(rejected).write_result, 'rolled_back')
  assert.ok(spans.some(s => s.traceId === rejected.traceId && s.name === 'db.rollback'))
  const reads = roots.filter(s => labels(s).operation === 'history')
  assert.equal(new Set(reads.map(s => s.traceId)).size, 2)
  const outcomes = reads.map(root => {
    assert.ok(!root.parentSpanId)
    assert.equal(labels(root).kind, 'read')
    assert.equal(labels(root).outcome, 'ok')
    const tree = spans.filter(s => s.traceId === root.traceId)
    assert.equal(tree.find(s => s.name === 'ws.queue_wait')?.parentSpanId, root.spanId)
    for (const name of ['db.transaction', 'ws.dispatch', 'game.reconstruct']) {
      const child = tree.find(s => s.name === name)
      assert.ok(child?.parentSpanId && tree.some(s => s.spanId === child.parentSpanId), name)
    }
    const archive = tree.find(s => s.name === 'game.reconstruct')!
    assert.equal(labels(archive).reader, 'history')
    assert.equal(tree.some(s => s.name === 'db.archive_read'), labels(archive).outcome === 'cold')
    assert.equal(tree.some(s => s.name === 'game.expand'), labels(archive).outcome === 'cold')
    return labels(archive).outcome
  })
  assert.deepEqual(outcomes.sort(), ['cached', 'cold'])
})

test('only committed decisions and the first result count across a rollback and a reopened game', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  let latest: ResourceMetrics
  t.mock.method(OTLPMetricExporter.prototype, 'export', (...[batch, done]: Parameters<OTLPMetricExporter['export']>) => {
    latest = batch
    done({ code: 0 })
  })
  const telemetry = createTelemetry({ OTEL_EXPORTER_OTLP_METRICS_ENDPOINT: 'http://127.0.0.1:4318/v1/metrics' })
  t.after(() => telemetry.shutdown())
  const store = matchStore(db, telemetry.gameplay)
  const start = () => store.create({
    corp: { name: 'AI', owner: 'AI', ready: true, deck: { ...decks['starter-corp'], cards: { offworld_office: 15 } } },
    runner: { name: 'Player', owner: 'player', ready: true, deck: decks['starter-runner'] },
  }, 'Practice', { seed: 'trace7', level: adaptiveLevel })
  await assert.rejects(store.write(async () => {
    const m = await start()
    await store.move(m, 'runner', 'concede')
    throw Error('No receipt')
  }), /No receipt/)
  const m = await store.write(start)
  await store.read(async () => {
    await store.history(m, 'corp')
    await store.matchLog(m, 'corp', m.head)
  })
  const peer = matchStore(db, telemetry.gameplay)
  // A replica that cannot safely continue can still return a successful
  // read of the recording. This must be visible even without a command error.
  const preview = await peer.read(() => peer.head({ ...m, seed: 'wrong-deal' }))
  assert.deepEqual(preview.frame.corp.actions, [])
  const sync = () => peer.read(async () => peer.head(await peer.get('matches', m.id)))
  await sync()
  await store.write(() => store.move(m, 'runner', 'hold'))
  await sync()
  await store.write(async () => {
    // Timing controls change the saved revision but aren't game choices.
    await store.move(m, 'runner', 'hold')
    const attack = ['run', 'continue', 'choice']
    for (const kind of ['keep', 'keep', 'credit', 'credit', 'credit', 'end-turn', 'select', ...attack, ...attack, ...attack]) {
      const v = (await store.head(m)).frame.omni!
      const action = v.actions.find(a => a.kind === kind && (kind !== 'run' || a.server === 'rd'))!
      await store.move(m, v.decision, action.key)
    }
    assert.equal(m.winner, 'runner')
  })
  await store.read(() => store.history(m, 'corp'))
  const newSteps = m.head
  await store.write(() => store.requestRewind(m, 'runner', 0))
  const restarted = matchStore(db, telemetry.gameplay)
  await restarted.write(async () => {
    const saved = await restarted.get('matches', m.id)
    await restarted.move(saved, 'runner', 'concede')
    assert.equal(saved.winner, 'corp')
  })
  await telemetry.shutdown()
  const metrics = latest!.scopeMetrics.flatMap(scope => scope.metrics)
  function recorded(name: string) {
    const metric = metrics.find(metric => metric.descriptor.name === 'trace7_' + name + '_total')
    assert.ok(metric?.dataPointType === DataPointType.SUM)
    return metric.dataPoints.filter(p => p.value).map(p => ({ ...p.attributes, count: p.value }))
  }
  const mode = 'skirmish'
  const restores = metrics.find(metric => metric.descriptor.name === 'trace7_restores_total')
  assert.ok(restores?.dataPointType === DataPointType.SUM)
  const counts = Object.fromEntries(restores.dataPoints.map(p => [String(p.attributes.outcome), p.value]))
  assert.ok(counts.cached > 0 && counts.cold > 0 && counts.invalid > 0)
  assert.equal(counts.incremental, 1)
  assert.equal(counts.error, 0)
  const recovery = metrics.find(metric => metric.descriptor.name === 'trace7_restore_duration_seconds')
  assert.ok(recovery?.dataPointType === DataPointType.HISTOGRAM)
  assert.deepEqual(new Set(recovery.dataPoints.filter(p => p.value.count).map(p => p.attributes.path)), new Set(['cold', 'incremental']))
  assert.deepEqual(recorded('reconstruction_requests'), [
    { path: 'history', outcome: 'incremental', count: 1 },
    { path: 'history', outcome: 'cold', count: 1 },
    { path: 'log', outcome: 'cached', count: 1 },
  ])
  assert.deepEqual(recorded('reconstruction_steps'), [
    { path: 'history', outcome: 'incremental', count: newSteps },
    { path: 'history', outcome: 'cold', count: 1 },
  ])
  assert.deepEqual(recorded('matches_started'), [{ mode, count: 1 }])
  assert.deepEqual(recorded('rewinds'), [{ mode, count: 1 }])
  assert.deepEqual(recorded('matches_finished'), [{
    mode, difficulty: 'adaptive', ai_side: 'corp', winner: 'runner', finish: 'played', count: 1,
  }])
  assert.deepEqual(recorded('match_endings'), [{ mode, reason: 'points', count: 1 }])
  assert.deepEqual(recorded('matchups'), [{
    mode, corp_faction: 'neutral_corp', runner_faction: 'neutral_runner', winner: 'runner', count: 1,
  }])
  assert.deepEqual(recorded('runs'), [{ mode, actor: 'human', server: 'rd', outcome: 'success', count: 3 }])
  assert.deepEqual(new Set(recorded('moves')), new Set([
    { mode, side: 'corp', actor: 'ai', count: 6 },
    { mode, side: 'runner', actor: 'human', count: 10 },
  ]))
})
