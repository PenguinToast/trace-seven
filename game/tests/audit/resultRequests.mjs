import assert from 'node:assert/strict'
import { session } from '../server/testServer.ts'
import { responsive } from './responsive.mjs'

responsive('Load the table before its result and replay', async ({ server, open, press, touch, viewport, feature, t }) => {
  const corp = await server.peer('Owner')
  const runner = await server.peer('Opponent')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  for (const peer of [corp, runner]) await peer.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const { move } = session(match)
  await move(corp, 'keep')
  await move(runner, 'keep')
  await move(corp, 'credit')
  await move(runner, 'concede')

  const page = await open('/history', corp)
  const button = name => page.getByRole('button', { name, exact: true }).first()
  // Use real replies and delay only their delivery to the browser.
  const calls = [], pending = new Map()
  function hold(op) {
    const { promise, resolve } = Promise.withResolvers()
    pending.set(op, resolve)
    return promise
  }
  const release = async pending => (await pending)()
  await page.routeWebSocket('**/*', socket => {
    const upstream = socket.connectToServer()
    const reads = new Map()
    socket.onMessage(raw => {
      const { op, stats, id } = JSON.parse(raw)
      if (['watch', 'replay', 'log'].includes(op)) {
        calls.push(stats ? 'stats' : op)
        reads.set(id, op)
      }
      upstream.send(raw)
    })
    upstream.onMessage(raw => {
      const { id } = JSON.parse(raw)
      const op = reads.get(id)
      reads.delete(id)
      const held = pending.get(op)
      if (!held) return socket.send(raw)
      pending.delete(op)
      held(() => socket.send(raw))
    })
  })
  // Finish initial account loading before reloading into the routed socket.
  await button('Result').waitFor()
  await page.reload()
  let watch = hold('watch'), replay = hold('replay')
  const result = page.locator('.matchStats')
  await press(button('Result'))
  await watch
  await page.getByText('Restoring the table…', { exact: true }).waitFor()
  await release(watch)
  await replay
  await result.getByText('Loading…').waitFor()
  assert.deepEqual(calls.splice(0), ['watch', 'stats'])
  await release(replay)
  await result.locator('.statTotals').waitFor()

  // The cached result should stay interactive while both replies are pending.
  await press(button('Match history'))
  watch = hold('watch')
  replay = hold('replay')
  await press(button('Result'))
  await watch
  await replay
  await result.getByText('Loading…').waitFor()
  assert.deepEqual(calls.splice(0), ['watch', 'stats'])
  const log = hold('log')
  await press(button('Final board'))
  const board = page.getByRole('group', { name: 'Final board' })
  await board.waitFor()
  await release(watch)
  await release(replay)
  await release(log)
  assert.deepEqual(calls.splice(0), ['log'])
  if (touch && !feature) {
    await page.setViewportSize({ width: viewport.height, height: viewport.width })
    await board.waitFor()
    await page.setViewportSize(viewport)
  }
  await press(board.getByRole('button', { name: 'Match log' }))
  await page.getByRole('region', { name: 'Match events in play order' }).waitFor()
  await press(button('Close'))
  await press(button('Result'))
  await result.locator('.statTotals').waitFor()

  await press(button('Match history'))
  watch = hold('watch')
  replay = hold('replay')
  await press(button('Replay'))
  await watch
  await replay
  await page.getByText('Loading replay…', { exact: true }).waitFor()
  assert.deepEqual(calls.splice(0), ['watch', 'replay'])
  await release(watch)
  await release(replay)
  if (touch) await press(button('Next move'))
  else await button('Next move').press('Enter')
  await page.waitForURL(url => url.searchParams.get('step') === '1')
  assert.equal(await page.getByRole('slider', { name: 'Replay move' }).inputValue(), '1')
  await page.goBack()
  await page.waitForURL(url => url.pathname === '/history')
  await button('Result').waitFor()
  await page.goForward()
  await page.getByRole('slider', { name: 'Replay move' }).waitFor()
  assert.equal(await page.getByRole('slider', { name: 'Replay move' }).inputValue(), '1')
  assert.deepEqual(calls, ['watch', 'replay'])
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
})
