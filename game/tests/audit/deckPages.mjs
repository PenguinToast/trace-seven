import assert from 'node:assert/strict'
import { library } from '../../lists.ts'
import { serializeProfile } from '../../server/accounts/profile.ts'
import { responsive } from './responsive.mjs'

const button = (root, name) => root.getByRole('button', { name, exact: true })

async function fits(dialog) {
  const issues = await dialog.evaluate(el => {
    const pager = el.querySelector('.pagination')
    const bounds = el.getBoundingClientRect(), controls = pager.getBoundingClientRect()
    const style = getComputedStyle(document.documentElement)
    const safe = side => parseFloat(style.getPropertyValue('--safe-' + side))
    const panes = window.viewport?.segments ?? [{ left: 0, top: 0, right: innerWidth, bottom: innerHeight }]
    const issues = []
    if (!panes.some(pane => bounds.left >= pane.left + safe('left') - 1 && bounds.right <= pane.right - safe('right') + 1 &&
      bounds.top >= pane.top + safe('top') - 1 && bounds.bottom <= pane.bottom - safe('bottom') + 1))
      issues.push('Dialog outside pane')
    if (controls.bottom > bounds.bottom || controls.top < bounds.top) issues.push('Pager outside dialog')
    if (pager.scrollWidth > pager.clientWidth + 1 || el.scrollWidth > el.clientWidth + 1) issues.push('Horizontal overflow')
    return issues
  })
  assert.deepEqual(issues, [])
}

responsive('Deck library and selection pages', async ({ server, open, press, viewport, touch, feature, t }) => {
  const player = await server.peer('Builder')
  t.after(() => player.ws.close())
  const custom = Object.fromEntries(Array.from({ length: 41 }, (_, i) => [
    (i + 1).toString(16).padStart(64, '0'),
    { ...library['spar-anarch'], name: 'Sampler ' + String(i + 1).padStart(3, '0') },
  ]))
  await server.db.query("UPDATE accounts SET profile=$1 WHERE username='Builder'", [serializeProfile({ custom })])
  const page = await open('/decks', player)
  const dialog = name => page.getByRole('dialog', { name, exact: true })
  const decks = dialog('Deck library'), choose = dialog('Choose deck')
  const results = root => root.locator('.ws-load, .useDeck')
  const query = root => root.getByRole('searchbox', { name: 'Search decks' })
  async function check(root, number, count = 20) {
    await root.locator('.pageSummary').getByText(new RegExp('^Page ' + number + ' of ')).waitFor()
    assert.equal(await results(root).count(), count)
    await fits(root)
  }
  async function jump(root, number) {
    await press(button(root, 'Jump to page'))
    const field = root.getByRole('textbox', { name: 'Page number' })
    await field.fill(String(number))
    await fits(root)
    if (touch) await press(button(root, 'Go'))
    else await field.press('Enter')
  }
  async function atTop(root) {
    assert(await results(root).first().evaluate(b => document.activeElement === b))
    assert.equal(await root.locator('.ws-library-results, .deckResults').evaluate(el => el.scrollTop), 0)
  }

  await press(button(page.locator('.myDeck'), 'Decks'))
  await decks.locator('.ws-load[aria-current]').waitFor()
  await query(decks).fill('Sampler')
  await check(decks, 1)
  await press(button(decks, 'Next page'))
  await check(decks, 2)
  await atTop(decks)
  await jump(decks, 3)
  await check(decks, 3, 1)
  assert(await button(decks, 'Next page').isDisabled())
  await press(button(decks, 'Deck actions for Sampler 041'))
  await press(button(decks, 'Delete'))
  await press(button(dialog('Delete deck'), 'Delete deck'))
  await check(decks, 2)
  await press(button(decks, 'Filters'))
  await dialog('Filters').getByLabel('Deck side').selectOption('corp')
  await press(button(dialog('Filters'), 'Done'))
  await decks.getByText('No matching decks').waitFor()
  assert.equal(await decks.locator('.pagination').count(), 0)
  await press(button(decks, 'Show all decks'))
  await check(decks, 1)
  await press(button(decks, 'Next page'))
  await press(results(decks).first())
  await page.locator('.ws-name').getByText('Sampler 021').waitFor()
  await press(button(page.locator('.myDeck'), 'Decks'))
  await check(decks, 2)
  assert.equal(await results(decks).first().getAttribute('aria-current'), 'true')
  await press(button(decks, 'Close'))

  await press(button(page.locator('.workshop-save'), 'Test'))
  await press(button(page, 'Change deck · Sampler 021'))
  await check(choose, 2)
  assert.equal(await button(choose, 'Use Sampler 021').getAttribute('aria-current'), 'true')
  await press(button(choose, 'My decks'))
  await check(choose, 1)
  await jump(choose, 2)
  await check(choose, 2)
  await atTop(choose)
  if (touch && !feature) {
    await page.setViewportSize({ width: viewport.height, height: viewport.width })
    await check(choose, 2)
    await page.setViewportSize(viewport)
  }
  await press(button(choose, 'Previous page'))
  await check(choose, 1)
  await press(button(choose, 'Next page'))
  await press(button(choose, 'Use Sampler 040'))
  await page.getByRole('heading', { name: 'Sampler 040' }).waitFor()
  await press(button(page, 'All decks'))
  await check(choose, 2)
  assert.equal(await button(choose, 'Use Sampler 040').getAttribute('aria-current'), 'true')
  await query(choose).fill('Sampler 001')
  assert.equal(await choose.locator('.pagination').count(), 0)
  if (touch) await press(button(choose, 'Use Sampler 001'))
  else await query(choose).press('Enter')
  await page.getByRole('heading', { name: 'Sampler 001' }).waitFor()
})
