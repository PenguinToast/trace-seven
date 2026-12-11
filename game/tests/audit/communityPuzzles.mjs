import assert from 'node:assert/strict'
import { findPuzzle } from '../../puzzles/index.ts'
import { responsive } from './responsive.mjs'

const button = (page, name) => page.getByRole('button', { name, exact: true })
async function fits(page) {
  const issues = await page.evaluate(() => {
    const issues = []
    const root = document.documentElement
    const safe = side => parseFloat(getComputedStyle(root).getPropertyValue('--safe-' + side))
    const panes = window.viewport?.segments ?? [{ left: 0, right: innerWidth }]
    if (root.scrollWidth > innerWidth + 1) issues.push('page overflow')
    for (const item of document.querySelectorAll(
      '.puzzleLibrary button, .puzzlePublish button, .puzzleStarters button, .puzzleInvitation, .puzzleDraft, .puzzleByline',
    )) {
      const r = item.getBoundingClientRect()
      if (!r.width) continue
      if (item.scrollWidth > item.clientWidth + 2) issues.push(item.className + ' overflow')
      if (!panes.some(p => r.left >= p.left + safe('left') - 1 && r.right <= p.right - safe('right') + 1))
        issues.push(item.className + ' outside pane')
    }
    return issues
  })
  assert.deepEqual(issues, [])
}

responsive('Sharing player puzzles', async ({ server, open, press, touch, viewport, feature, t }) => {
  const author = await server.peer('Designer')
  t.after(() => author.ws.close())
  const position = { ...findPuzzle('pocket-change'), title: 'After dark' }
  const created = await author.send('savePuzzleDraft', { puzzle: position })
  const { publication } = await author.send('publishPuzzle', {
    draft: created.id,
    revision: created.revision,
    visibility: 'link',
  })
  const path = '/puzzles/play/' + publication.id
  const link = path + '#key=' + publication.key
  const page = await open('/puzzles', author)
  await press(button(page, 'My puzzles'))
  await page.getByText('Private link', { exact: true }).waitFor()
  await fits(page)
  const guest = await open('/puzzles/community')
  await guest.getByText('No public puzzles yet.').waitFor()
  await press(button(guest, 'New puzzle'))
  await guest.getByText('Sign in to save drafts and share puzzles.').waitFor()
  await fits(guest)
  await guest.goto(new URL(link, guest.url()).href)
  await button(guest, 'Play puzzle').waitFor()
  await guest.reload()
  await guest.getByText('After dark', { exact: true }).waitFor()
  await fits(guest)
  await press(button(guest, 'Play puzzle'))
  await guest.locator('.puzzleDesk').waitFor()
  const match = guest.url()
  assert(!match.includes(publication.key))
  assert(!(await guest.evaluate(key => JSON.stringify(history.state).includes(key), publication.key)))
  await guest.goBack()
  await button(guest, 'Resume puzzle').waitFor()
  await guest.goForward()
  await guest.locator('.puzzleDesk').waitFor()
  await press(button(page, 'Share puzzle'))
  const modal = page.locator('dialog')
  await fits(page)
  // Exercise manual copying on browsers that decline clipboard access.
  await page.evaluate(() => Object.defineProperty(navigator, 'clipboard', { value: undefined }))
  await press(button(modal, 'Copy link'))
  assert.equal(await modal.getByRole('textbox').inputValue(), new URL(link, page.url()).href)
  await press(modal.getByRole('button', { name: /Public.*Listed/ }))
  if (touch && !feature) {
    await page.setViewportSize({ width: viewport.height, height: viewport.width })
    await fits(page)
    await page.setViewportSize(viewport)
  }
  await press(button(modal, 'Update publication'))
  await modal.getByText('Published · Public').waitFor()
  assert.equal(await modal.getByRole('textbox').inputValue(), new URL(path, page.url()).href)
  await press(button(modal, 'Close'))
  await press(button(page, 'Community'))
  const row = page.locator('.puzzleEntry').first()
  await row.getByText('Designer').waitFor()
  const query = page.getByRole('searchbox')
  await query.fill('Designer')
  await fits(page)
  await press(row)
  await page.locator('.puzzleDesk').waitFor()
  await page.goBack()
  await page.locator('.puzzleEntry:focus').waitFor()
  assert.equal(await query.inputValue(), 'Designer')
  await press(button(page, 'My puzzles'))
  await press(button(page, 'Share puzzle'))
  await press(button(modal, 'Unpublish'))
  await press(button(modal, 'Unpublish'))
  await modal.waitFor({ state: 'hidden' })
  await press(button(page, 'Delete'))
  await press(button(modal, 'Delete'))
  await press(button(page, 'Create your first puzzle'))
  await modal.getByText('Empty board').waitFor()
  await fits(page)
  await press(button(modal, 'Close'))
  await press(button(page, 'Community'))
  await page.getByText('No public puzzles yet.').waitFor()
  await press(button(page, 'Official'))
  await page.locator('.puzzleDaily button').last().waitFor()
  await guest.reload()
  await guest.locator('.puzzleDesk').waitFor()
  assert.equal(guest.url(), match)
})
