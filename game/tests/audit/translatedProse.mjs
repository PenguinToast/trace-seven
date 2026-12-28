import assert from 'node:assert/strict'
import { session } from '../server/testServer.ts'
import { wrapText } from './browserEdits.mjs'
import { responsive } from './responsive.mjs'

responsive('Translated glossary text follows a lesson started in another tab', async ({ server, open, t }) => {
  const peer = await server.peer('Student')
  t.after(() => peer.ws.close())
  const page = await open('/', peer)
  const description = page.locator('.homeMessage > p')
  await description.filter({ hasText: 'as the Runner' }).waitFor()
  const home = await page.locator('main.home').elementHandle()
  await description.evaluate(wrapText)
  await peer.send('solo', { runId: 'lessons', lesson: 'firstRun', side: 'runner', level: 0 })
  await page.getByRole('button', { name: 'Resume lesson' }).waitFor()
  await description.filter({ hasText: 'to finish this lesson' }).waitFor()
  assert(await home.evaluate(node => node.isConnected))
  assert.match(await description.innerText(), /Run\s*HQ,/)
  assert.doesNotMatch(await description.innerText(), /as the Runner/)
  await description.locator('button.lessonTerm').filter({ hasText: 'HQ' }).first().waitFor()
})

responsive('Translated decisions and opponent updates keep the same live board', async ({ server, open, choose, viewport, t }) => {
  const corp = await server.peer('North'), runner = await server.peer('South')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  for (const peer of [corp, runner]) await peer.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const { watch, move } = session(match)
  const page = await open('/match/' + match, corp)
  const table = await page.locator('.table').elementHandle()
  const prompt = page.locator('.task h3').filter({ hasText: 'Keep these five cards' })
  const heading = await prompt.evaluate(wrapText)
  // Another tab can change the glossary links under the current prompt.
  for (const locale of ['fr', 'en']) {
    await page.evaluate(language => {
      localStorage.language = language
      dispatchEvent(new StorageEvent('storage', { key: 'language' }))
    }, locale)
    await page.locator('html[lang=' + locale + ']').waitFor()
    if (locale === 'fr') await page.locator('.task h3').filter({ hasText: 'Garder' }).evaluate(wrapText)
  }
  assert.equal(await prompt.textContent(), heading)
  assert(await table.evaluate(node => node.isConnected))
  await choose(page.locator('button[data-kind=keep]'))
  await page.locator('.table[data-revision="1"]').waitFor()
  await move(runner, 'keep')
  for (let i = 0; i < 3; i++) await move(corp, 'credit')
  await move(corp, 'end-turn')
  await move(corp, 'select')
  // The turn recap is for live transitions. A client catching up over
  // several revisions intentionally omits it.
  await page.locator('.table[data-revision="7"]').waitFor()
  await page.locator('.opponentStatus').waitFor()
  await move(runner, 'run')
  await page.locator('.table[data-revision="8"]').waitFor()
  // Phones put the click count and run status in the same recap line.
  const status = page.locator('.opponentStatus')
  await status.waitFor()
  const compact = viewport.width <= 540 && viewport.width < viewport.height
  if (compact) await status.locator('.turnLine').waitFor()
  await status.evaluate(wrapText)
  await move(runner, 'jack-out')
  const state = await watch(corp)
  await page.locator('.table[data-revision="' + state.brief.revision + '"]').waitFor()
  if (compact) await status.locator('.turnLine .turnActivity').waitFor({ state: 'attached' })
  assert(await table.evaluate(node => node.isConnected))
  assert.match(await status.textContent(), /3 clicks left/)
})
