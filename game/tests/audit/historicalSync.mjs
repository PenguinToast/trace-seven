import assert from 'node:assert/strict'
import { library } from '../../lists.ts'
import { choiceMatch, card, button } from './choiceMatch.mjs'
import { responsive, reachable } from './responsive.mjs'

// Both sides must see the flip. The two prices for the same target
// must stay distinct through the quick menu and the server's replay keys.
responsive('SYNC resource payments', async ({ server, t, open, press, choose }) => {
  const { id, corp, runner, move, view } = await choiceMatch(server, t, 'flip', {
    corp: { credits: 6, hand: ['palisade'] },
    runner: { hand: ['scrubbed', 'easy_mark', 'sure_gamble', 'deja_vu', 'stimhack'] },
    servers: [], rig: ['daily_casts', 'wireless_net_pavilion', 'paparazzi'],
  }, library['original-anarch'], { ...library.built, identity: 'sync_everything_everywhere' }, 'unlimited')
  const page = await open('/match/' + id, corp)
  const changed = async go => {
    const rev = await page.locator('.table').getAttribute('data-revision')
    await go()
    await page.waitForFunction(n => +document.querySelector('.table').dataset.revision > +n, rev)
  }
  await page.addLocatorHandler(page.locator('[data-dismiss-tip]'), press)
  if ((await view(corp)).actions.some(a => a.kind === 'continue')) await move(corp, 'continue')
  await changed(() => press(page.getByRole('button', { name: /Flip identity/ }).first()))
  assert.equal((await view(runner)).corp.identity.face, 1)
  const prior = await view(corp)
  await card(page, 'Daily Casts').press('Shift+F10')
  const payments = page.locator('dialog.cardQuickMenu[open] [data-kind="trash-resource"]')
  await payments.first().waitFor()
  assert.deepEqual((await payments.allInnerTexts()).map(s => s.match(/\d+₡/)?.[0]), ['2₡', '4₡'])
  await reachable(payments.last())
  await changed(() => choose(payments.first()))
  assert.equal((await view(corp)).corp.credits, prior.corp.credits - 2)
  assert.ok(!(await view(runner)).rig.some(x => x.id === 'daily_casts'))
  await page.close()

  const workshop = await open('/decks', runner)
  await press(button(workshop.locator('.myDeck'), 'Decks'))
  await workshop.getByRole('searchbox', { name: 'Search decks' }).fill('2012')
  await press(workshop.locator('.ws-load').filter({ hasText: 'Noise' }))
  if (await button(workshop, 'Catalog').isVisible()) await press(button(workshop, 'Catalog'))
  const search = workshop.getByRole('searchbox', { name: 'Search cards' })
  await search.fill('Infiltration')
  await press(workshop.locator('.collection .ws-inspect').filter({ hasText: 'Infiltration' }))
  const details = workshop.locator('dialog[open]').last()
  const source = details.getByRole('link', { name: /NetrunnerDB/ })
  await reachable(source)
  assert.match(await source.getAttribute('href'), /netrunnerdb.com\/en\/card\/01049$/)
  await workshop.keyboard.press('Escape')
  await press(button(workshop, 'Filters'))
  await press(workshop.getByRole('checkbox', { name: /Entire catalog/ }).locator('..'))
  await press(workshop.locator('.ws-refine .primary'))
  await search.fill('Machicolation')
  await press(workshop.locator('.collection .ws-inspect').first())
  assert.match(await details.innerText(), /Catalog only/i)
})
