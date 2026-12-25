import assert from 'node:assert/strict'
import { responsive } from './responsive.mjs'

const button = (root, name) => root.getByRole('button', { name, exact: true })

async function fits(page) {
  const issues = await page.evaluate(() => {
    const issues = []
    const safe = side => parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--safe-' + side))
    const panes = window.viewport?.segments ?? [{ left: 0, right: innerWidth }]
    if (document.documentElement.scrollWidth > innerWidth + 1) issues.push('page too wide')
    for (const item of document.querySelectorAll('.mpFilters, .mpPages, .pagination, .pagination button, .mpRow')) {
      const rect = item.getBoundingClientRect()
      if (item.scrollWidth > item.clientWidth + 2) issues.push(item.className + ' overflow')
      if (!panes.some(p => rect.left >= p.left + safe('left') - 1 && rect.right <= p.right - safe('right') + 1))
        issues.push(item.className + ' outside pane')
    }
    return issues
  })
  assert.deepEqual(issues, [])
}

responsive('Multiplayer lobby pages', async ({ server, open, press, touch, t }) => {
  const me = await server.peer('Player'), host = await server.peer('Host'), rival = await server.peer('Rival')
  t.after(() => { for (const peer of [me, host, rival]) peer.ws.close() })
  const setup = { format: 'starter', side: 'corp', private: false }
  async function deal(corp, title) {
    const room = await corp.send('room', { ...setup, title })
    await rival.send('join', { room, side: 'runner' })
    for (const peer of [corp, rival]) await peer.send('ready', { room, ready: true, spectators: true })
    return (await corp.send('inspect', { room })).match
  }
  const active = await deal(me, 'My game')
  await me.send('room', { ...setup, title: 'My waiting room' })
  await deal(host, 'Public game')
  await host.send('room', { ...setup, private: true, title: 'Reserved' })
  const newRoom = () => host.send('room', { ...setup, title: 'Open 21' })
  const last = await newRoom()
  // The directory rounds activity to the minute. Give these rooms the
  // same older timestamp so only the replacement moves to the first page.
  await server.db.query(`UPDATE native_rooms SET data=data || jsonb_build_object('lastActiveAt', $2::bigint)
    WHERE id=$1`, [last, Date.now() - 60_000])
  // Seed only the bulk listings. Open, close and re-create the last
  // room through its real seat so the directory must handle live pushes.
  await server.db.query(`INSERT INTO native_rooms(id,data)
    SELECT 'room'||i, data || jsonb_build_object('id','room'||i,'title','Open '||i)
    FROM native_rooms CROSS JOIN generate_series(1,20) i WHERE id=$1`, [last])
  await server.db.query(`INSERT INTO native_matches(id,owners,updated,data)
    SELECT 'offer'||i,owners,updated,data || jsonb_build_object(
      'id','offer'||i,'title','Offer '||i,'winner','corp','votes',jsonb_build_array('runner'))
    FROM native_matches CROSS JOIN generate_series(1,19) i WHERE id=$1`, [active])

  const page = await open('/multiplayer', me)
  const group = name => page.getByRole('group', { name, exact: true })
  const mine = group('Your table pages'), rooms = group('Room pages')
  const filters = group('Browse rooms')
  const publicRows = page.locator('.mpListings .mpRow')
  const personalRows = page.locator('.mpContent > section .mpRow')
  const turn = async (controls, direction) => {
    await press(button(controls.last(), direction + ' page'))
    await controls.first().locator('.pageSummary:focus').waitFor()
  }
  await button(filters, 'All 23').waitFor()
  assert.equal(await personalRows.count(), 20)
  assert.equal(await publicRows.count(), 20)
  assert.deepEqual((await personalRows.locator('strong').allTextContents()).slice(0, 2), ['My game', 'My waiting room'])
  await fits(page)
  await turn(mine, 'Next')
  assert.equal(await personalRows.count(), 1)
  assert.match(await personalRows.first().innerText(), /Rematch offered/)
  await turn(rooms, 'Next')
  assert.equal(await publicRows.count(), 3)
  assert.deepEqual(await page.locator('.mpListings h2').allTextContents(), ['Waiting rooms', 'In progress'])
  assert.deepEqual(await publicRows.locator('strong').allTextContents(), ['Open 21', 'Reserved', 'Public game'])
  await turn(rooms, 'Previous')
  await press(button(rooms.first(), 'Jump to page'))
  const number = rooms.first().getByRole('textbox', { name: 'Page number' })
  await number.fill('2')
  await fits(page)
  if (touch) await press(button(rooms.first(), 'Go'))
  else await number.press('Enter')
  await publicRows.getByText('Reserved', { exact: true }).waitFor()
  await press(button(filters, 'Open seats 21'))
  assert.equal(await publicRows.count(), 20)
  await turn(rooms, 'Next')
  assert.equal(await publicRows.count(), 1)
  await press(button(filters, 'Watch live 1'))
  assert.equal(await rooms.count(), 0)
  assert.deepEqual(await publicRows.locator('strong').allTextContents(), ['Public game'])
  assert.equal(await personalRows.count(), 1)
  await press(button(filters, 'Open seats 21'))
  await turn(rooms, 'Next')
  await host.send('leave', { room: last })
  await button(filters, 'Open seats 20').waitFor()
  assert.equal(await rooms.count(), 0)
  assert.equal(await publicRows.count(), 20)
  const replacement = await newRoom()
  await button(filters, 'Open seats 21').waitFor()
  assert.equal(await publicRows.count(), 20)
  assert.equal(await publicRows.first().locator('strong').innerText(), 'Open 21')
  await press(publicRows.first())
  await page.waitForURL(url => url.pathname === '/multiplayer/' + replacement)
  await page.getByRole('heading', { name: 'Open 21', exact: true }).waitFor()
})
