import assert from 'node:assert/strict'
import { reachable, responsive } from './responsive.mjs'

responsive('Repeated session rejection pauses until Retry', async ({ open, choose }) => {
  const page = await open('/')
  const home = page.locator('.homeStart .primary')
  await home.waitFor()
  // Account reads still succeed. Only the WebSocket cannot use that session.
  let attempts = 0
  await page.routeWebSocket('**/*', socket => {
    const attempt = ++attempts
    if (attempt > 2) {
      socket.connectToServer()
      return
    }
    socket.onMessage(raw => {
      assert.equal(JSON.parse(raw).op, 'hello')
      if (attempt === 1) socket.send(JSON.stringify({ auth: 'changed', error: 'Reload the game to start a guest session.' }))
      socket.close({ code: 4001, reason: 'Session changed' })
    })
  })
  await page.reload()
  const retry = page.getByRole('button', { name: 'Retry', exact: true })
  await retry.waitFor()
  // A second tab rotating its claimed guest seat must not restart the loop.
  await page.evaluate(() => {
    window.dispatchEvent(new StorageEvent('storage', { key: 'seatToken', oldValue: 'old', newValue: 'new' }))
  })
  await reachable(retry)
  assert.equal(attempts, 2)
  await choose(retry)
  await home.waitFor()
  assert.equal(attempts, 3)
})
