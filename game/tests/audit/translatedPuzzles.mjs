import assert from 'node:assert/strict'
import { translated } from '../../ui/i18n/messages.ts'
import { reachable, responsive } from './responsive.mjs'

// A button can fit its box but put the last letter alone on another line.
// Measure individual words in the loaded font. CJK has different break rules.
function splitWords(buttons) {
  const broken = []
  for (const button of buttons) {
    const text = document.createTreeWalker(button, NodeFilter.SHOW_TEXT)
    for (let node = text.nextNode(); node; node = text.nextNode()) {
      for (const word of node.data.matchAll(/[\p{Script=Latin}\p{Script=Cyrillic}\p{M}’']+/gu)) {
        const range = document.createRange()
        range.setStart(node, word.index)
        range.setEnd(node, word.index + word[0].length)
        const lines = Array.from(range.getClientRects()).filter(rect => rect.width > 0)
        if (lines.some(rect => rect.top > lines[0].top + lines[0].height / 2)) broken.push(word[0])
      }
    }
  }
  return broken
}

responsive('Puzzle controls and both identity reminders follow the language of a live decision', async ({
  server, open, press, choose, viewport, t,
}) => {
  const solver = await server.peer('Solver')
  t.after(() => solver.ws.close())
  const id = await solver.send('solo', { side: 'corp', level: 2, puzzle: 'third-strike' })
  const page = await open('/match/' + id, solver, 'fr')
  await page.addLocatorHandler(page.locator('dialog.tipLayer[open]'), dialog => dialog.press('Escape'))
  const buttons = page.locator('.puzzleDesk > .puzzleActions > button')
  await buttons.nth(2).waitFor()
  const board = await page.locator('.table').elementHandle()
  const other = viewport.width === 1366 ? translated.filter(l => l !== 'fr') : ['de']
  for (const locale of [...other, 'fr']) {
    await page.evaluate(language => {
      localStorage.language = language
      dispatchEvent(new StorageEvent('storage', { key: 'language' }))
    }, locale)
    await page.locator('html[lang="' + locale + '"]').waitFor()
    await page.evaluate(() => document.fonts.ready)
    for (const button of await buttons.all()) await reachable(button)
    assert.deepEqual(await buttons.evaluateAll(splitWords), [], locale)
    assert(await board.evaluate(node => node.isConnected && node.dataset.revision === '0'))
  }
  const runner = page.locator('.pilot.runner .ident'), corp = page.locator('.pilot.corp .ident')
  assert.equal(await runner.locator('.seatByline bdi').textContent(), 'Architecte')
  assert.match(await runner.getAttribute('aria-description'), /QG ou R&D/)
  assert.match(await corp.getAttribute('aria-description'), /face cachée aux Archives/)
  for (const label of await page.locator('.identityReminder:visible').allInnerTexts())
    assert.match(label, /QG|Archives.*face cachée|face cachée.*Archives/)

  await press(buttons.first())
  await choose(page.locator('.puzzleNotes .puzzleActions button').first())
  await press(page.locator('.puzzleWatch button').last())
  await press(page.locator('.desk [data-kind=credit]'))
  await page.locator('.table[data-revision="1"]').waitFor()
  await choose(buttons.nth(1))
  await page.locator('.table[data-revision="2"]').waitFor()
  assert(await buttons.nth(2).isDisabled())
})
