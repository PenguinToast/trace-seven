import assert from 'node:assert/strict'
import { wrapText } from './browserEdits.mjs'
import { reachable, responsive } from './responsive.mjs'

responsive('Skirmish keeps the setup and deals once after browser translation', async ({ server, open, choose, press, t }) => {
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
      // Exercise the optional skill label, then deal with an ordinary opponent.
      if (frame.hello) Object.assign(frame, { browserErrors: true, role: 'admin', neural: true })
      socket.send(JSON.stringify(frame))
    })
  }))
  const start = page.locator('.practice-start button.primary')
  await page.locator('.practice-start button.primary:enabled').waitFor()
  await press(page.locator('.practice header button[aria-pressed=false]'))
  const selected = page.locator('.practice header button[aria-pressed=true]')
  const side = await selected.textContent()
  const original = await start.elementHandle()
  const details = page.locator('.deckSeat .seatDetails').first()
  for (const next of ['Hide details', 'Deck details']) {
    await details.evaluate(wrapText)
    await press(details)
    assert.equal(await details.textContent(), next)
  }
  const headings = page.locator('.deckSeat .seatHeading')
  const format = page.locator('.practice .formatTrigger')
  for (const family of ['reboot', 'standard']) {
    for (const heading of await headings.all()) await heading.evaluate(wrapText)
    await press(format)
    await choose(page.locator(`.formatMenu [data-family=${family}]`))
    await page.locator('.formatMenu').waitFor({ state: 'hidden' })
    assert.equal(await headings.locator('.ws-faction').count(), family === 'reboot' ? 2 : 0)
  }

  const skill = page.locator('.skillHeading [role=status]')
  for (const name of ['Neural', 'Medium']) {
    await skill.evaluate(wrapText)
    await press(page.locator('.skillOptions label').filter({ hasText: name }))
    assert.equal((await skill.innerText()).includes('Experimental'), name === 'Neural')
  }

  await press(page.locator('.deckSeat .changeDeck').first())
  const filters = page.locator('.deckBrowse .orgTrigger')
  await press(filters)
  const sheet = page.locator('.orgSheet')
  await sheet.getByLabel('Faction', { exact: true }).selectOption({ index: 1 })
  await sheet.getByLabel('Sort decks', { exact: true }).selectOption({ index: 1 })
  assert.match(await filters.evaluate(wrapText), /\+1/)
  await press(sheet.getByRole('button', { name: 'Clear filters' }))
  assert.equal(await filters.textContent(), 'Filters')
  await press(sheet.getByRole('button', { name: 'Done' }))
  await choose(page.locator('.deckBrowse .useDeck[aria-current=true]'))
  await page.locator('.deckBrowse').waitFor({ state: 'hidden' })
  await reachable(start)
  await start.evaluate(wrapText)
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
