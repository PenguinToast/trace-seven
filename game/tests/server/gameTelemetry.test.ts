import assert from 'node:assert/strict'
import { once } from 'node:events'
import { createServer } from 'node:http'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { OTLPMetricExporter } from '@opentelemetry/exporter-metrics-otlp-proto'
import { DataPointType, type ResourceMetrics } from '@opentelemetry/sdk-metrics'
import { decks } from '../../catalog.ts'
import { matchStore } from '../../server/matchStore.ts'
import { gameSchema } from '../../server/schema.ts'
import { createTelemetry } from '../../server/telemetry.ts'
import { localServer, nextRevision, session, testDB, verifiedSignup } from './testServer.ts'
import { proxy, publicOrigin } from './publicServer.ts'

test('public HTTP and guest commands export reproduction keys only on failures and exclude credentials', {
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
  // Hold a real proof lookup past the sampling threshold. Wait until the
  // request reaches PostgreSQL so connection startup cannot absorb the delay.
  const proof = await verifiedSignup(game.db, 'PrivateTraceProbe')
  await game.db.query('BEGIN; LOCK TABLE email_verifications IN ACCESS EXCLUSIVE MODE')
  const lookup = proxy(game.url)('verification-details?probe=' + privateInput,
    { purpose: 'verify', emailToken: proof.emailToken }, account.guestCookie)
  try {
    const until = Date.now() + 4000
    // Startup cleanup and storage metrics can also wait on this table.
    // Refresh the activity snapshot inside BEGIN so we see the proof read arrive.
    for (;;) {
      await game.db.query('SELECT pg_stat_clear_snapshot()')
      const lookupWaiting = await game.db.query(`SELECT 1 FROM pg_locks l JOIN pg_stat_activity a USING (pid)
        WHERE l.relation='email_verifications'::regclass AND NOT l.granted
          AND pg_backend_pid() = ANY(pg_blocking_pids(l.pid))
          AND starts_with(a.query, 'SELECT * FROM email_verifications ')`)
      if (lookupWaiting.rowCount) break
      assert.ok(Date.now() < until, 'Verification request did not reach its lookup')
      await delay(10)
    }
    await delay(300)
  } finally {
    await game.db.query('ROLLBACK')
  }
  const details = await lookup
  assert.equal(details.status, 200)
  assert.equal(details.value.email, proof.email)

  const player = await game.browserGuest(account.guestCookie)
  t.after(() => player.ws.terminate())
  await player.send('playSpeed', { speed: 1 })
  await assert.rejects(player.send('rewind', { match: privateInput }), /unavailable|not found|invalid/i)
  await assert.rejects(player.send(privateInput), /Unknown request/)
  // Only COMMIT runs this deferred trigger. The game must still acknowledge
  // the write while an independent observer identifies the backend wait.
  await game.db.query(`CREATE FUNCTION delay_commit() RETURNS trigger LANGUAGE plpgsql AS $$
    BEGIN PERFORM pg_sleep(0.6); RETURN NEW; END $$;
    CREATE CONSTRAINT TRIGGER delay_commit AFTER INSERT ON matches
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION delay_commit()`)
  const match = await player.send('solo', {
    side: 'corp', level: 1, deck: decks['starter-corp'], enemy: decks['starter-runner'],
  })
  await game.db.query('DROP TRIGGER delay_commit ON matches')
  const owner = (await game.db.query('SELECT c FROM matches WHERE id=$1', [match])).rows[0].c
  const botMove = nextRevision(player.ws, match, 2)
  const opening = await session(match).watch(player)
  await assert.rejects(player.send('move', { ...session(match).stamp(opening), key: 'keep', connectionId: privateInput }),
    /Could not confirm/)
  await assert.rejects(player.send('abandonHeist', { match }), /no longer your current heist/)
  await assert.rejects(player.send('watch', { match: 'unknown_match_0123456789' }), /unavailable/)
  await session(match).move(player, 'keep')
  await botMove
  await assert.rejects(player.send('move', { ...session(match).stamp(opening), key: privateInput }), /board changed/)
  // Fail after dispatch with a diagnostic the game has never seen. Only
  // the trace gets the message, without the password or PostgreSQL detail.
  await game.db.query(`CREATE FUNCTION fail_receipt() RETURNS trigger LANGUAGE plpgsql AS $$
    BEGIN RAISE EXCEPTION 'Receipt diverged at revision 37 password=private-metric-test-input'
      USING DETAIL = 'unrelated-row-data'; END $$;
    CREATE TRIGGER fail_receipt BEFORE INSERT ON receipts FOR EACH ROW EXECUTE FUNCTION fail_receipt()`)
  await assert.rejects(session(match).move(player, 'concede'), /Could not apply this decision/)
  await game.db.query('DROP TRIGGER fail_receipt ON receipts')
  await session(match).move(player, 'concede')
  await assert.rejects(session(match).move(player, 'windows'), /match is over/)
  await assert.rejects(player.send('log', { match, branch: 999, revision: 1 }), /rewound/)
  await player.send('history', { match }, privateInput)
  await session(match).history(player)
  const closed = once(player.ws, 'close')
  player.ws.close()
  await closed
  await game.stop()

  // OTLP protobuf stores names and string attributes verbatim. The instrument
  // tests cover the numeric values. This checks the full game-to-collector path.
  const exported = Buffer.concat(exports)
  assert.ok(!exported.includes(owner) && !exported.includes(match))
  assert.ok(!exported.includes('Receipt diverged'))
  for (const field of ['trace7_http_request_duration_seconds', 'api', '2xx', 'trace7_websocket_connections',
    'trace7_websocket_queue_wait_seconds', 'trace7_websocket_command_duration_seconds',
    'trace7_websocket_operation_duration_seconds', 'playSpeed', 'rewind', 'move',
    'trace7_websocket_upgrades_total', 'trace7_websocket_closes_total',
    'trace7_queue_busy_seconds_total', 'trace7_queue_waiting', 'trace7_restores_total', 'trace7_postgres_commit_duration_seconds',
    'trace7_ai_think_seconds', 'trace7_ai_attempts_total', 'trace7_match_duration_seconds',
    'hello', 'read', 'write', 'invalid', 'rejected']) {
    assert.ok(exported.includes(field), `Missing OTLP field: ${field}`)
  }
  for (const body of [exported, ...traces]) {
    assert.equal(body.includes(privateInput), false)
    assert.equal(body.includes('unrelated-row-data'), false)
    assert.equal(body.includes('/api/verification-details'), false)
    assert.equal(body.includes(proof.emailToken), false)
    assert.equal(body.includes(proof.email), false)
    assert.equal(body.includes('192.0.2.1'), false)
    assert.equal(body.includes(account.guestCookie.split('=')[1]), false)
    assert.equal(body.includes('WITH RECURSIVE'), false)
    assert.equal(body.includes('pg_stat_activity'), false)
  }

  type Attributes = { attributes?: { key: string; value: { stringValue?: string; intValue?: string } }[] }
  type Span = Attributes & { name: string; traceId: string; spanId: string; parentSpanId?: string
    startTimeUnixNano: string; endTimeUnixNano: string }
  type Batch = { resource: Attributes; scopeSpans: { spans: Span[] }[] }
  const labels = (item: Attributes) => Object.fromEntries((item.attributes ?? []).map(a => [a.key, a.value.stringValue ?? a.value.intValue]))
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
  const requests = spans.filter(s => s.name === 'http.request' && labels(s).operation === 'verification-details')
  assert.equal(requests.length, 1)
  const [http] = requests
  assert.ok(!http.parentSpanId)
  assert.deepEqual(labels(http), {
    route: 'api', method: 'POST', operation: 'verification-details', status_class: '2xx', status_code: '200',
  })
  function child(parent: Span, name: string) {
    const span = spans.find(s => s.traceId === parent.traceId && s.parentSpanId === parent.spanId && s.name === name)
    assert.ok(span, `${name} should be a child of ${parent.name}`)
    assert.ok(BigInt(span.startTimeUnixNano) >= BigInt(parent.startTimeUnixNano))
    assert.ok(BigInt(span.endTimeUnixNano) <= BigInt(parent.endTimeUnixNano))
    return span
  }
  for (const name of ['http.read_body', 'auth.queue_wait', 'http.encode']) child(http, name)
  const transaction = child(child(http, 'auth.rate_limit'), 'db.transaction')
  child(transaction, 'db.commit')
  const read = child(http, 'db.email_proof')
  assert.ok(BigInt(read.endTimeUnixNano) - BigInt(read.startTimeUnixNano) > 250_000_000n)

  // The same saved branch should produce a cold read and a cache hit in
  // separate traces. Only the first request should expand archived boards.
  const roots = spans.filter(s => s.name === 'ws.command')
  const solo = roots.find(s => labels(s).operation === 'solo')!
  assert.equal(labels(solo).slow_commit, '1')
  assert.equal(labels(solo).write_result, 'committed')
  const commit = labels(child(child(solo, 'db.transaction'), 'db.commit'))
  assert.equal(commit.commit_probe, 'active')
  assert.equal(commit.wait_event_type, 'Timeout')
  assert.equal(commit.wait_event, 'PgSleep')
  assert.ok(Number(commit.server_us) > 0 && Number(commit.probe_lag_us) >= 0 && Number(commit.probe_elapsed_us) > 0)
  for (const span of spans) {
    const data = labels(span)
    if (span.name !== 'ws.command' || data.outcome === 'ok') {
      assert.ok(!data.user_id && !data.match_id && !data['exception.stacktrace'])
    }
  }
  const failure = roots.map(labels).find(s => s.operation === 'move' && s.outcome === 'error')!
  assert.equal(failure.error_type, 'database')
  assert.equal(failure.write_result, 'rolled_back')
  assert.equal(failure['exception.code'], 'P0001')
  assert.equal(failure['exception.message'], 'Receipt diverged at revision 37 password=[REDACTED]')
  assert.equal(failure.user_id, owner)
  assert.equal(failure.match_id, match)
  assert.equal(failure.match_revision, failure.requested_revision)
  assert.equal(failure.match_branch, failure.requested_branch)
  assert.equal(failure.move_action, 'concede')
  const staleLog = roots.map(labels).find(s => s.rejection === 'stale_log')!
  assert.equal(staleLog.user_id, owner)
  assert.equal(staleLog.match_id, match)
  assert.match(staleLog['exception.stacktrace']!, /archiveCommands\.ts:\d+:\d+/)
  const rejectedMoves = roots.map(labels).filter(s => s.operation === 'move' && s.outcome === 'rejected')
  assert.deepEqual(rejectedMoves.map(s => s.rejection).sort(), ['match_over', 'missing_receipt', 'stale_board'])
  const heist = roots.map(labels).find(s => s.rejection === 'heist_changed')!
  assert.equal(heist.match_id, match)
  assert.equal(heist.user_id, owner)
  const absent = roots.map(labels).find(s => s.operation === 'watch' && s.rejection === 'table_unavailable')!
  assert.match(absent.match_lookup!, /^[a-f0-9]{20}$/)
  assert.equal(absent.match_id, undefined)
  assert.ok(!Buffer.concat(traces).includes('unknown_match_0123456789'))
  assert.ok(rejectedMoves.every(s => s.error_type === 'validation' && s.write_result === 'rolled_back'))
  assert.ok(rejectedMoves.every(s => s.user_id === owner && s.match_id === match && s['exception.type'] === 'Invalid'))
  const stale = rejectedMoves.find(s => s.rejection === 'stale_board')!
  assert.equal(stale.requested_revision, String(opening.brief.revision))
  assert.ok(Number(stale.match_revision) > Number(stale.requested_revision))
  assert.equal(stale['exception.message'], 'The board changed. Select the action again.')
  assert.match(stale['exception.stacktrace']!, /commands\.ts:\d+:\d+/)
  const rejected = roots.find(s => labels(s).operation === 'rewind' && labels(s).outcome === 'rejected')!
  assert.equal(labels(rejected).write_result, 'rolled_back')
  assert.ok(spans.some(s => s.traceId === rejected.traceId && s.name === 'db.rollback'))
  const reads = roots.filter(s => labels(s).operation === 'history')
  assert.equal(new Set(reads.map(s => s.traceId)).size, 2)
  const outcomes = reads.map(root => {
    assert.ok(!root.parentSpanId)
    assert.equal(labels(root).kind, 'read')
    assert.equal(labels(root).outcome, 'ok')
    assert.equal(labels(root).archive_executor, process.env.GAME_ARCHIVE_WORKER === '0' ? 'inline' : 'worker')
    if (process.env.GAME_ARCHIVE_WORKER !== '0') assert.ok(Number(labels(root).archive_cpu_us) >= 0)
    assert.ok(Number(labels(child(root, 'ws.encode')).thread_cpu_us) >= 0)
    const tree = spans.filter(s => s.traceId === root.traceId)
    assert.equal(tree.find(s => s.name === 'ws.queue_wait')?.parentSpanId, root.spanId)
    for (const name of ['db.transaction', 'ws.dispatch', 'game.reconstruct']) {
      const child = tree.find(s => s.name === name)
      assert.ok(child?.parentSpanId && tree.some(s => s.spanId === child.parentSpanId), name)
    }
    const archive = tree.find(s => s.name === 'game.reconstruct')!
    assert.equal(labels(archive).reader, 'history')
    assert.equal(tree.some(s => s.name === 'db.archive_read'), labels(archive).outcome === 'cold')
    const cold = labels(archive).outcome === 'cold'
    assert.equal(tree.some(s => s.name === 'db.timeline'), cold)
    assert.equal(tree.some(s => s.name === 'game.expand'), cold)
    if (cold) {
      assert.ok(Number(labels(child(archive, 'db.timeline')).rows) > 0)
      const batch = labels(child(archive, 'game.expand'))
      assert.equal(batch.verified_steps, labels(archive).steps)
      assert.ok(Number(batch.verified_steps) > 1)
      assert.ok(Number(batch.verify_us) >= Number(batch.digest_us) && Number(batch.digest_us) > 0)
      assert.ok(tree.every(s => s.name === 'game.expand' || labels(s).verify_us === undefined))
      if (labels(root).archive_executor === 'worker') assert.ok(Number(batch.thread_cpu_us) >= 0)
    }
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
  }, 'Practice', { seed: 'trace7', level: 1 })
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
  const commits = metrics.find(metric => metric.descriptor.name === 'trace7_postgres_commit_duration_seconds')
  assert.ok(commits?.dataPointType === DataPointType.HISTOGRAM)
  // Five game write commits. Read transactions and the rollback stay out.
  assert.deepEqual(commits.dataPoints.map(p => p.value.count), [5])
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
    mode, difficulty: 'medium', ai_side: 'corp', winner: 'runner', finish: 'played', count: 1,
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
