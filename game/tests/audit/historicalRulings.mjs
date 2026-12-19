import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { button } from './choiceMatch.mjs'
import { responsive, reachable } from './responsive.mjs'
import { translated } from '../../ui/i18n/messages.ts'
import { language } from '../../ui/i18n/translator.ts'

let next = 0
responsive('Historical rulings in card details', async ({ server, t, open, press }) => {
  const locale = translated[next++ % translated.length]
  const pack = JSON.parse(readFileSync('data/languages/' + locale + '.json'))
  const strings = language(locale, pack)
  const guest = await server.peer('Kai')
  t.after(() => guest.ws.close())
  const page = await open('/decks', guest)
  await press(button(page.locator('.myDeck'), 'Decks'))
  await page.getByRole('searchbox', { name: 'Search decks' }).fill('2012')
  await press(page.locator('.ws-load').filter({ hasText: 'Noise' }))
  if (await button(page, 'Catalog').isVisible()) await press(button(page, 'Catalog'))
  await page.getByRole('searchbox', { name: 'Search cards' }).fill('mi')
  await press(button(page.locator('.collection'), 'Inspect Mirror'))
  const details = page.locator('dialog[open]').last()
  const list = details.locator('.cardRulings')
  const heading = list.locator(':scope > summary')
  await reachable(heading)
  assert.match(await heading.innerText(), /\(2\)/)
  await press(heading)
  const first = list.locator(':scope > div').first()
  await first.waitFor()
  assert.match(await first.innerText(), /Trace Seven explanation/i)
  assert.match(await first.innerText(), /Engine test passed/i)
  const source = first.locator('details')
  await reachable(source.locator('summary'))
  await press(source.locator('summary'))
  assert.match(await source.innerText(), /Pheromones/)
  await press(button(details, 'Next card'))
  assert.ok(!(await details.innerText()).includes('Pheromones'))
  await page.keyboard.press('ArrowLeft')
  await heading.waitFor()
  assert.ok(!(await list.evaluate(node => node.open)))
  await press(heading)
  assert.ok(!(await source.evaluate(node => node.open)))
  // Mirror a change of language in a second tab with the inspector open.
  await page.evaluate(value => {
    localStorage.language = value
    dispatchEvent(new StorageEvent('storage', { key: 'language', newValue: value }))
  }, locale)
  await page.waitForFunction(text => document.querySelector('.cardRulings')?.textContent.includes(text),
    strings.t('Trace Seven explanation'))
  assert.ok(!(await first.innerText()).includes('Any active card qualifies'))
  assert.ok(!(await first.innerText()).includes('ruling/'))
  await reachable(source.locator('summary'))
  await press(source.locator('summary'))
  assert.match(await source.innerText(), /Pheromones/)
  await reachable(list.locator('small').last())
  await press(heading)
  await page.keyboard.press('Escape')
})
