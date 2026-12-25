import assert from 'node:assert/strict'
import { session } from '../server/testServer.ts'
import { responsive } from './responsive.mjs'

const button = (root, name) => root.getByRole('button', { name, exact: true })
const pager = page => page.getByRole('group', { name: 'Match history pages' })

async function at(page, number, total) {
  const start = (number - 1) * 30 + 1, end = Math.min(number * 30, total)
  const controls = pager(page)
  const range = start + '–' + end + ' of ' + total
  await controls.first().getByText(range, { exact: true }).waitFor()
  await page.locator('.archiveResults[aria-busy=false]').waitFor()
  assert.equal(await page.locator('.matchRecord').count(), end - start + 1)
  assert.equal(await controls.getByText(range, { exact: true }).count(), 2)
  assert.equal(await button(controls.first(), 'Previous page').isDisabled(), number === 1)
  assert.equal(await button(controls.last(), 'Next page').isDisabled(), end === total)
}

async function fits(page) {
  const issues = await page.evaluate(() => {
    const css = getComputedStyle(document.documentElement)
    const safe = side => parseFloat(css.getPropertyValue('--safe-' + side))
    const panes = window.viewport?.segments ?? [{ left: 0, right: innerWidth }]
    const errors = []
    if (document.documentElement.scrollWidth > innerWidth + 1) errors.push('page too wide')
    for (const item of document.querySelectorAll('.matchArchive, .pagination, .pagination button, .pageJump, .matchRecord')) {
      const r = item.getBoundingClientRect()
      if (item.scrollWidth > item.clientWidth + 2) errors.push(item.className + ' overflows')
      if (!panes.some(p => r.left >= p.left + safe('left') - 1 && r.right <= p.right - safe('right') + 1))
        errors.push(item.className + ' outside pane')
    }
    return errors
  })
  assert.deepEqual(issues, [])
}

responsive('Player history pages', async ({ server, open, press, touch, viewport, feature, t }) => {
  const corp = await server.peer('North'), runner = await server.peer('South'), guest = await server.browserGuest('', 'b')
  t.after(() => { for (const p of [corp, runner, guest]) p.ws.close() })
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true, title: 'Original table' })
  await runner.send('join', { room, side: 'runner' })
  for (const p of [corp, runner]) await p.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  await session(match).move(runner, 'concede')
  // Tied start times cross both page boundaries. Keep the game with a
  // complete recording on the last page and open it from there.
  const copies = (id, count, prefix) => server.db.query(`INSERT INTO native_matches(id,owners,updated,data)
    SELECT $3::text||i,owners,updated,data || jsonb_build_object(
      'id',$3::text||i,'title','Other table '||i,'at',(data->>'at')::bigint+1)
    FROM native_matches CROSS JOIN generate_series(1,$2::int) i WHERE id=$1`, [id, count, prefix])
  await copies(match, 60, 'game-')
  const lesson = { side: 'corp', runId: 'lessons', level: 0 }
  await corp.send('solo', lesson)
  const page = await open('/history', corp)
  const search = page.getByRole('searchbox', { name: 'Find matches' })
  const top = pager(page).first(), bottom = pager(page).last()
  const field = top.getByRole('textbox', { name: 'Page number' })
  await at(page, 1, 62)
  await fits(page)
  await press(button(bottom, 'Next page'))
  await at(page, 2, 62)
  assert(await button(top, 'Jump to page').evaluate(node => node === document.activeElement))
  await page.goBack()
  await at(page, 1, 62)
  await page.goForward()
  await at(page, 2, 62)
  await press(button(top, 'Jump to page'))
  await field.fill('4')
  assert(await button(top, 'Go').isDisabled())
  if (touch) await press(button(top, 'Cancel page jump'))
  else await field.press('Escape')
  await at(page, 2, 62)
  await press(button(top, 'Jump to page'))
  await field.fill('3')
  if (touch && !feature) {
    await page.setViewportSize({ width: viewport.height, height: viewport.width })
    assert.equal(await field.inputValue(), '3')
    await fits(page)
    await page.setViewportSize(viewport)
  }
  await fits(page)
  if (touch) await press(button(top, 'Go'))
  else await field.press('Enter')
  await at(page, 3, 62)
  await search.fill('Original table')
  await page.locator('.archiveResults[aria-busy=false]').waitFor()
  assert.equal(await page.locator('.matchRecord').count(), 1)
  assert.equal(await pager(page).count(), 0)
  await search.fill('missing')
  await page.getByText('No matching games.').waitFor()
  await press(button(page, 'Show all matches'))
  await at(page, 1, 62)
  await press(page.getByRole('button', { name: /^Finished/ }))
  await at(page, 1, 61)
  await search.fill('South')
  await page.locator('.archiveResults[aria-busy=false]').waitFor()
  await press(button(top, 'Next page'))
  await at(page, 2, 61)
  await press(button(bottom, 'Next page'))
  await at(page, 3, 61)
  await page.reload()
  await at(page, 3, 61)
  assert.equal(await search.inputValue(), 'South')
  assert.equal(await page.getByRole('button', { name: /^Finished/ }).getAttribute('aria-pressed'), 'true')
  await press(button(page, 'Replay'))
  await page.getByRole('slider', { name: 'Replay move' }).waitFor()
  await press(button(page, 'Result'))
  await press(button(page, 'Match history'))
  await at(page, 3, 61)
  assert.equal(await search.inputValue(), 'South')
  await press(button(bottom, 'Previous page'))
  await at(page, 2, 61)
  await press(button(page, 'Clear search'))
  await at(page, 1, 61)
  await press(page.getByRole('button', { name: /^In progress/ }))
  await page.locator('.archiveResults[aria-busy=false]').waitFor()
  assert.equal(await pager(page).count(), 0)
  await button(page, 'Resume').waitFor()

  const solo = await guest.send('solo', lesson)
  await copies(solo, 30, 'guest-')
  const anonymous = await open('/history')
  await anonymous.getByText('No matches saved yet.').waitFor()
  await anonymous.evaluate(() => { localStorage.seatToken = 'b'.repeat(64) })
  await anonymous.reload()
  await at(anonymous, 1, 31)
  await press(button(pager(anonymous).first(), 'Next page'))
  await at(anonymous, 2, 31)
  await press(button(anonymous, 'Resume'))
  await anonymous.locator('.table').waitFor()
  await anonymous.goBack()
  await at(anonymous, 2, 31)
})
