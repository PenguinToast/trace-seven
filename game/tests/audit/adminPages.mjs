import assert from 'node:assert/strict'
import { session } from '../server/testServer.ts'
import { responsive } from './responsive.mjs'

const button = (root, name) => root.getByRole('button', { name, exact: true })

async function fits(page) {
  const errors = await page.evaluate(() => {
    const errors = []
    const css = getComputedStyle(document.documentElement)
    const safe = side => parseFloat(css.getPropertyValue('--safe-' + side))
    const panes = window.viewport?.segments ?? [{ left: 0, right: innerWidth }]
    if (document.documentElement.scrollWidth > innerWidth + 1) errors.push('page too wide')
    for (const item of document.querySelectorAll('.adminDesk, .adminRows, .pagination, .pagination button, .pageJump')) {
      const r = item.getBoundingClientRect()
      if (item.scrollWidth > item.clientWidth + 2) errors.push(item.className + ' overflows')
      if (!panes.some(p => r.left >= p.left + safe('left') - 1 && r.right <= p.right - safe('right') + 1))
        errors.push(item.className + ' outside pane')
    }
    return errors
  })
  assert.deepEqual(errors, [])
}

responsive('Admin directory pages', async ({ server, open, press, touch, t }) => {
  const { db } = server
  const admin = await server.peer('Operator'), corp = await server.peer('NorthStar'), runner = await server.peer('South')
  t.after(() => { for (const p of [admin, corp, runner]) p.ws.close() })
  await db.query("INSERT INTO admin_accounts SELECT owner FROM accounts WHERE username='Operator'")
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true, title: 'Night shift' })
  await runner.send('join', { room, side: 'runner' })
  for (const peer of [corp, runner]) await peer.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const { move } = session(match)
  await move(corp, 'keep')
  await move(runner, 'keep')

  // Tie the bulk rows on each sort key. Only the private game on the
  // last page needs real recording frames and a live subscription.
  await db.query(`INSERT INTO matches(id,c,r,data)
    SELECT 'copy-'||i,c,r,(data::jsonb || jsonb_build_object(
      'id','copy-'||i,'title','Fixture '||i,'at',(data::json->>'at')::bigint + 1))::text
    FROM matches CROSS JOIN generate_series(1,40) i WHERE id=$1`, [match])
  await db.query(`INSERT INTO accounts(owner,username,recovery,profile)
    SELECT 'acct-'||i,'North_'||i,'none','{}' FROM generate_series(1,40) i`)
  await db.query(`INSERT INTO bug_reports(id,reporter,description,context)
    SELECT 'TS-'||lpad(i::text,3,'0'),'old','Issue '||i,'{"page":"home","width":390,"height":844}'
    FROM generate_series(1,41) i`)

  const page = await open('/admin', admin)
  const tap = name => press(button(page, name))
  const pages = page.getByRole('group', { name: 'Admin pages', exact: true })
  const top = pages.first(), bottom = pages.last()
  const rows = page.locator('.adminRows article')
  const query = page.getByRole('searchbox', { name: 'Search dashboard' })
  const ids = () => rows.evaluateAll(rows => rows.map(row => row.id))

  async function at(number, total = 41) {
    const first = 20 * (number - 1) + 1, last = Math.min(total, number * 20)
    const range = first + '–' + last + ' of ' + total
    await top.getByText(range, { exact: true }).waitFor()
    await page.locator('.adminRows[aria-busy=false]').waitFor()
    assert.equal(await pages.count(), 2)
    assert.equal(await rows.count(), last - first + 1)
    assert.equal(await pages.getByText(range, { exact: true }).count(), 2)
    assert.equal(await pages.getByText('Page ' + number + ' of ' + Math.ceil(total / 20), { exact: true }).count(), 2)
    assert.equal(await button(top, 'Previous page').isDisabled(), number === 1)
    assert.equal(await button(bottom, 'Next page').isDisabled(), last === total)
  }

  async function browse() {
    await at(1)
    const first = await ids()
    await press(button(bottom, 'Next page'))
    await at(2)
    const second = await ids()
    await press(button(top, 'Previous page'))
    await at(1)
    assert.deepEqual(await ids(), first)
    await press(button(bottom, 'Jump to page'))
    const input = bottom.getByRole('textbox', { name: 'Page number' })
    await input.fill('4')
    assert(await button(bottom, 'Go').isDisabled())
    await input.fill('3')
    await fits(page)
    if (touch) await press(button(bottom, 'Go'))
    else await input.press('Enter')
    await at(3)
    assert.equal(new Set([...first, ...second, ...await ids()]).size, 41)
  }

  await browse()
  await rows.getByText('TS-001', { exact: true }).waitFor()
  await tap('Close report')
  await press(button(page.getByRole('dialog', { name: 'Close report' }), 'Close report'))
  await at(2, 40)
  await tap('Closed')
  await rows.getByText('TS-001', { exact: true }).waitFor()
  assert.equal(await pages.count(), 0)
  await tap('Open')
  await at(1, 40)
  // Paging preserves the cutoff. Only an explicit refresh should let
  // a newly submitted report shift the results under the reader.
  await corp.send('reportBug', { page: 'home', description: 'New arrival', width: 320, height: 568 })
  await press(button(top, 'Next page'))
  await at(2, 40)
  await press(button(bottom, 'Previous page'))
  await at(1, 40)
  await tap('Refresh results')
  await at(1)
  await rows.first().getByText('New arrival', { exact: true }).waitFor()
  await corp.send('reportBug', { page: 'home', description: 'Second arrival', width: 390, height: 844 })
  await press(button(rows.first(), 'Close report'))
  await press(button(page.getByRole('dialog', { name: 'Close report' }), 'Close report'))
  await at(1, 40)
  await tap('Refresh results')
  await at(1)
  await rows.first().getByText('Second arrival', { exact: true }).waitFor()

  await tap('Replays')
  await page.locator('.adminGame').first().waitFor()
  await browse()
  await rows.getByText(match, { exact: true }).waitFor()
  await tap('Replay')
  await page.getByRole('slider', { name: 'Replay move' }).waitFor()
  await tap('Admin')
  await at(3)
  await page.locator('.adminGame:focus').getByText(match, { exact: true }).waitFor()

  await tap('Live games')
  await browse()
  await tap('Watch live')
  await page.locator('.table[data-viewing=omni]').waitFor()
  await page.getByText('Silent', { exact: true }).waitFor()
  await tap('Leave')
  await at(3)
  await page.locator('.adminGame:focus').getByText(match, { exact: true }).waitFor()

  await tap('Users')
  await at(1, 43)
  await query.fill('North')
  if (touch) await tap('Search')
  else await query.press('Enter')
  await browse()
  await rows.getByText('@NorthStar', { exact: true }).waitFor()
  await tap('History')
  await page.getByText('Match history · @NorthStar').waitFor()
  await browse()
  await rows.getByText(match, { exact: true }).waitFor()
  await tap('All users')
  await page.locator('.adminUser:focus').getByText('@NorthStar', { exact: true }).waitFor()
  await at(3)
  assert.equal(await query.inputValue(), 'North')
  await tap('Clear search')
  await at(1, 43)
  assert.equal(await query.inputValue(), '')
})
