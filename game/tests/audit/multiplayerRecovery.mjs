import assert from 'node:assert/strict'
import { wrapText } from './browserEdits.mjs'
import { responsive } from './responsive.mjs'

responsive('Edited multiplayer labels survive ready changes and reconnects', async ({ server, open, choose, press, t }) => {
  const runner = await server.peer('South'), corp = await server.peer('North')
  t.after(() => { runner.ws.close(); corp.ws.close() })
  const room = await runner.send('room', { format: 'starter', side: 'runner', private: true })
  await corp.send('join', { room, side: 'corp' })
  const votes = [], reports = []
  let disconnect, connections = 0
  const resume = Promise.withResolvers()
  const page = await open('/multiplayer#room=' + room, runner, undefined, p => {
    // A failure during a disconnect can also arrive over HTTP.
    p.on('request', request => {
      if (new URL(request.url()).pathname === '/browser-error') reports.push('http')
    })
    return p.routeWebSocket('**/*', socket => {
      const upstream = socket.connectToServer()
      const reconnect = ++connections > 1
      disconnect = async () => {
        upstream.onClose(() => {})
        await socket.close({ code: 1001 })
        await upstream.close()
      }
      socket.onMessage(raw => {
        const frame = JSON.parse(raw)
        if (frame.browserError) return reports.push(frame.browserError.source)
        if (frame.op === 'ready') votes.push(frame.ready)
        upstream.send(raw)
      })
      upstream.onMessage(async raw => {
        const frame = JSON.parse(raw)
        if (frame.hello) frame.browserErrors = true
        if (reconnect) await resume.promise
        socket.send(JSON.stringify(frame))
      })
    })
  })
  const ready = page.locator('.mpReady > button')
  const original = await ready.elementHandle()
  for (const active of [true, false, true]) {
    await ready.evaluate(wrapText)
    if (active) await choose(ready)
    else await press(ready)
    await ready.filter({ hasText: active ? /^Cancel ready$/ : /^Ready$/ }).waitFor()
    assert(await original.evaluate(el => el.isConnected))
  }
  await corp.send('ready', { room, ready: true })
  const status = page.locator('.opponentStatus > div > span')
  const detail = await status.evaluate(wrapText)
  const board = await page.locator('.table').elementHandle()
  await disconnect()
  await status.filter({ hasText: 'Reconnecting' }).waitFor()
  await status.evaluate(wrapText)
  resume.resolve()
  await status.filter({ hasText: detail }).waitFor()
  assert(await board.evaluate(el => el.isConnected))
  assert.equal(connections, 2)
  assert.deepEqual(votes, [true, false, true])
  assert.deepEqual(reports, [])
})
