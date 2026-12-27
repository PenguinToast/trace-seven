import assert from 'node:assert/strict'
import { reachable, responsive } from './responsive.mjs'

responsive('Skirmish deals once after a browser tool edits Start match', async ({ server, open, choose, press, t }) => {
  const peer = await server.peer('Student')
  t.after(() => peer.ws.close())
  const reports = [], deals = []
  const page = await open('/skirmish', peer, undefined, p => p.routeWebSocket('**/*', socket => {
    const upstream = socket.connectToServer()
    socket.onMessage(raw => {
      const frame = JSON.parse(raw)
      if (frame.browserError) return reports.push(frame.browserError.source)
      if (frame.op === 'solo') return deals.push(() => upstream.send(raw))
      upstream.send(raw)
    })
    upstream.onMessage(raw => {
      const frame = JSON.parse(raw)
      if (frame.hello) frame.browserErrors = true
      socket.send(JSON.stringify(frame))
    })
  }))
  const start = page.locator('.practice-start button.primary')
  await page.locator('.practice-start button.primary:enabled').waitFor()
  await press(page.locator('.practice header button[aria-pressed=false]'))
  const selected = page.locator('.practice header button[aria-pressed=true]')
  const side = await selected.textContent()
  await reachable(start)
  const original = await start.elementHandle()
  await start.evaluate(button => {
    const text = document.createTreeWalker(button, NodeFilter.SHOW_TEXT).nextNode()
    const wrapper = document.createElement('font')
    text.replaceWith(wrapper)
    wrapper.append(text)
  })
  await choose(start)
  await start.filter({ hasText: 'Dealing…' }).waitFor()
  assert(await original.evaluate(button => button.isConnected))
  assert(await start.isDisabled())
  assert.equal(await selected.textContent(), side)
  assert.equal(deals.length, 1)
  deals[0]()
  await page.locator('.table').waitFor()
  assert.equal(deals.length, 1)
  assert.deepEqual(reports, [])
})
