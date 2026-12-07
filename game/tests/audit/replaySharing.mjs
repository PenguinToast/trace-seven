import assert from 'node:assert/strict'
import { session } from '../server/testServer.ts'
import { responsive } from './responsive.mjs'

const button = (root, name) => root.getByRole('button', { name, exact: true })
const position = page => page.getByRole('slider', { name: 'Replay move' }).inputValue()

async function checkDialog(dialog) {
  const fits = await dialog.evaluate(el => {
    const box = el.getBoundingClientRect()
    const style = getComputedStyle(document.documentElement)
    const safe = side => parseFloat(style.getPropertyValue('--safe-' + side))
    const panes = window.viewport?.segments ?? [{ left: 0, top: 0, right: innerWidth, bottom: innerHeight }]
    return document.documentElement.scrollWidth <= innerWidth && el.scrollWidth <= el.clientWidth + 1 &&
      panes.some(pane => box.left >= pane.left + safe('left') - 1 && box.right <= pane.right - safe('right') + 1 &&
        box.top >= pane.top + safe('top') - 1 && box.bottom <= pane.bottom - safe('bottom') + 1)
  })
  assert(fits, 'Sharing dialog must fit inside one pane and its safe area')
}

responsive('Replay access and move links', async ({ server, open, press, viewport, touch, feature, t }) => {
  const corp = await server.peer('Owner')
  const runner = await server.peer('Opponent')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  for (const peer of [corp, runner]) await peer.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const { move } = session(match)
  await move(corp, 'funding')
  await move(corp, 'keep')
  await move(runner, 'keep')
  await move(corp, 'credit')
  await move(runner, 'concede')

  const page = await open('/history', corp)
  await press(button(page, 'Replay').first())
  await press(button(page, 'Next move'))
  await press(button(page, 'Next move'))
  await page.waitForURL(url => url.searchParams.get('step') === '2')
  await press(button(page, 'Share replay'))
  const dialog = page.getByRole('dialog', { name: 'Share replay' })
  const guests = dialog.getByLabel('Allow guests to watch')
  const link = dialog.getByRole('textbox', { name: 'Replay link' })
  assert(await dialog.getByLabel('Start at move 2').isChecked())
  assert.equal(await guests.isChecked(), false)
  await press(button(dialog, 'Create link'))
  const original = await link.inputValue()
  await checkDialog(dialog)
  assert.equal(new URL(original).pathname, '/replay/' + match)
  assert.equal(new URL(original).search, '?step=2')
  if (touch && !feature) {
    await page.setViewportSize({ width: viewport.height, height: viewport.width })
    assert.equal(await link.inputValue(), original)
    await checkDialog(dialog)
    await page.setViewportSize(viewport)
  }
  const guest = await open(original)
  await guest.getByText('Watch this replay').first().waitFor()
  await press(guests)
  await press(button(dialog, 'Replace link'))
  const replacement = await link.inputValue()
  assert.notEqual(replacement, original)
  await guest.goto(replacement.replace('?step=2', '?move=3'))
  assert.equal(await position(guest), '2')
  await guest.waitForURL(url => url.searchParams.get('step') === '2')
  assert.equal(guest.url(), replacement)
  await press(button(guest, 'Next move'))
  await guest.waitForURL(url => url.searchParams.get('step') === '3')
  await guest.reload()
  assert.equal(await position(guest), '3')
  await press(button(dialog, 'Revoke link'))
  await page.getByText('Link revoked').first().waitFor()
  await guest.reload()
  await guest.getByText('Can’t open this replay').first().waitFor()
})
