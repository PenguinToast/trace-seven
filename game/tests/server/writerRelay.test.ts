import assert from 'node:assert/strict'
import { once } from 'node:events'
import { mkdtemp, rm } from 'node:fs/promises'
import { createServer, get } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { startWriterRelay } from '../../server/writerRelay.ts'

test('a request waits through a writer handoff and is delivered only once', {
  skip: process.platform === 'win32' && 'Requires a Unix domain socket',
}, async t => {
  const dir = await mkdtemp(join(tmpdir(), 'nr-relay-'))
  const path = join(dir, 'writer.sock')
  const relay = await startWriterRelay('127.0.0.1', 0, path)
  const received: string[] = []
  const writer = createServer((req, res) => {
    received.push(req.url!)
    // Simulate a lost reply after the game already accepted the request.
    if (req.url === '/lost-reply') return req.socket.destroy()
    res.end('ok')
  })
  t.after(async () => {
    const drained = relay.close()
    if (writer.listening) await new Promise<void>(done => writer.close(() => done()))
    await drained
    await rm(dir, { recursive: true, force: true })
  })
  const request = (target: string) => new Promise<string>((resolve, reject) => {
    get({ host: '127.0.0.1', port: relay.port, path: target, agent: false }, res => {
      let body = ''
      res.setEncoding('utf8')
      res.on('data', chunk => { body += chunk })
      res.on('end', () => resolve(body))
    }).on('error', reject)
  })

  const pending = request('/during-handoff')
  await delay(100)
  const listening = once(writer, 'listening')
  writer.listen(path)
  await listening
  assert.equal(await pending, 'ok')
  await assert.rejects(request('/lost-reply'))
  assert.deepEqual(received, ['/during-handoff', '/lost-reply'])
})
