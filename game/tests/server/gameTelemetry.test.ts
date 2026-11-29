import assert from 'node:assert/strict'
import { once } from 'node:events'
import { createServer } from 'node:http'
import test from 'node:test'
import { localServer } from './testServer.ts'
import { proxy, publicOrigin } from './publicServer.ts'

test('public HTTP and guest game commands reach the private OTLP collector without player data', {
  timeout: 20000,
  skip: process.platform === 'win32' && 'Requires POSIX signal delivery for the final metrics export',
}, async t => {
  const exports: Buffer[] = []
  const collector = createServer(async (req, res) => {
    const chunks: Buffer[] = []
    for await (const chunk of req) chunks.push(chunk)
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
  const game = await localServer(t, {
    PUBLIC_ORIGIN: publicOrigin,
    OTEL_EXPORTER_OTLP_METRICS_ENDPOINT: `http://127.0.0.1:${address.port}/v1/metrics`,
  })

  const privateInput = 'private-metric-test-input'
  const account = await proxy(game.url)('account?probe=' + privateInput)
  assert.equal(account.status, 200)
  assert.ok(account.guestCookie)
  const player = await game.browserGuest(account.guestCookie)
  t.after(() => player.ws.terminate())
  await player.send('playSpeed', { speed: 1 })
  await assert.rejects(player.send('rewind', { match: privateInput }), /unavailable|not found|invalid/i)
  await assert.rejects(player.send(privateInput), /Unknown request/)
  const closed = once(player.ws, 'close')
  player.ws.close()
  await closed
  await game.stop()

  // OTLP protobuf stores names and string attributes verbatim. The instrument
  // tests cover the numeric values. This checks the full game-to-collector path.
  const exported = Buffer.concat(exports)
  for (const field of ['trace7_http_request_duration_seconds', 'api', '2xx', 'trace7_websocket_connections',
    'trace7_websocket_queue_wait_seconds', 'trace7_websocket_command_duration_seconds',
    'hello', 'read', 'write', 'invalid', 'rejected']) {
    assert.ok(exported.includes(field), `Missing OTLP field: ${field}`)
  }
  assert.equal(exported.includes(privateInput), false)
  assert.equal(exported.includes(account.guestCookie.split('=')[1]), false)
})
