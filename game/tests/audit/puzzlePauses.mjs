import assert from 'node:assert/strict'
import { sample } from '../../puzzles/starters.ts'
import { responsive } from './responsive.mjs'

const button = (root, name) => root.getByRole('button', { name, exact: true })

async function fits(control) {
  await control.scrollIntoViewIfNeeded()
  assert(await control.evaluate(el => {
    const root = document.documentElement
    const safe = k => parseFloat(getComputedStyle(root).getPropertyValue('--safe-' + k)) || 0
    const panes = window.viewport?.segments ?? [{ left: 0, right: innerWidth, top: 0, bottom: innerHeight }]
    const r = el.getBoundingClientRect()
    return root.scrollWidth <= innerWidth + 1 && el.scrollWidth <= el.clientWidth + 1 &&
      panes.some(p => r.left >= p.left + safe('left') - 1 && r.right <= p.right - safe('right') + 1 &&
        r.top >= p.top + safe('top') - 1 && r.bottom <= p.bottom - safe('bottom') + 1)
  }))
}

responsive('Record puzzle pauses', async ({ server, open, press, touch, viewport, feature, mixedPrimary, t }) => {
  const author = await server.peer('Designer')
  t.after(() => author.ws.close())
  const puzzle = sample('runner', s => s)
  const { id } = await author.send('savePuzzleDraft', { puzzle })
  const page = await open('/puzzles/edit/' + id, author)
  const pauses = page.getByRole('group', { name: 'Pauses' })
  const timing = button(pauses, 'Timing')
  const hold = pressed => pauses.getByRole('button', { name: 'Pause next', pressed })
  const dialog = page.getByRole('dialog')
  const stop = dialog.getByLabel('Run begins', { exact: true })
  const manual = dialog.getByRole('checkbox', { name: 'Stop at all windows' })

  await button(page, 'Record solution').waitFor()
  assert.equal(await pauses.count(), 0)
  await press(button(page, 'Record solution'))
  await fits(pauses)
  if (mixedPrimary) {
    const { x, y, width, height } = await timing.boundingBox()
    const cdp = await page.context().newCDPSession(page)
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: x + width / 2, y: y + height / 2 }] })
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  } else if (touch) await press(timing)
  else await timing.press('t')
  await fits(dialog)
  for (const mode of ['pass', 'smart', 'able', 'always']) {
    await stop.selectOption(mode)
    await dialog.locator('[data-mode=' + mode + '] [aria-label="Run begins"]').waitFor()
  }
  await press(manual)
  await dialog.locator('.timingGroup select:disabled').first().waitFor()
  assert(await stop.isDisabled())
  if (touch && !feature) {
    await page.setViewportSize({ width: viewport.height, height: viewport.width })
    await fits(dialog)
    assert(await manual.isChecked())
    await page.setViewportSize(viewport)
  }
  await press(manual)
  await dialog.locator('select:enabled[aria-label="Run begins"]').waitFor()
  assert.equal(await stop.inputValue(), 'always')
  await press(button(dialog, 'Return to table'))
  if (touch) await press(hold(false))
  else await hold(false).press('e')
  await press(hold(true))
  await hold(false).waitFor()
  await press(button(page, 'Step back'))
  await hold(true).waitFor()
  await press(button(page, 'Next move'))
  await hold(false).waitFor()
  await page.locator('.draftSave[aria-label=Saved]').waitFor()
  await page.reload()
  await press(button(page, 'Resume recording'))
  await press(timing)
  assert.equal(await stop.inputValue(), 'always')
  await page.keyboard.press('Escape')

  // Manual timing opened a paid window before the click. Always adds one at run initiation.
  const saved = await author.send('puzzleDraft', { draft: id })
  const record = (moves, action) => author.send('puzzleAuthorPlay', { mode: 'record', puzzle: saved.puzzle, moves, action })
  let state = await record()
  const proceed = a => a.kind === 'continue'
  for (const [kind, select] of [
    ['pass', proceed],
    ['run', a => a.kind === 'run' && a.server === 'remote1'],
    ['pass', proceed],
    ['break', a => a.dynamic === 'auto-pump-and-break'],
    ['approach', proceed],
    ['steal', a => a.access === 'steal'],
  ]) {
    const matches = state.view.actions.filter(select)
    assert.equal(matches.length, 1, kind)
    const [action] = matches
    await press(page.locator('[data-action="' + action.key + '"]:visible').first())
    state = await record(state.moves, { key: action.key })
    assert.ifError(state.error)
    assert.equal(state.moves.at(-1).kind, kind)
    if (kind === 'run') assert.equal(state.view.phase, 'initiation')
  }
  assert(state.verified)
  await press(button(page, 'Publish puzzle'))
  await press(button(dialog, 'Publish puzzle'))
  await button(dialog, 'Copy link').waitFor()
  const { puzzle: published, publication } = await author.send('puzzleDraft', { draft: id })
  assert.deepEqual(published.moves, state.moves)

  const guest = await open('/puzzles/play/' + publication.id + '#key=' + publication.key)
  await guest.addLocatorHandler(guest.locator('[data-dismiss-tip]'), press)
  await press(button(guest, 'Play puzzle'))
  await press(button(guest, 'Hints'))
  await press(button(guest, 'Watch solution'))
  const slider = guest.getByRole('slider', { name: 'Replay move' })
  const last = await slider.getAttribute('max')
  await press(button(guest, 'Browse moves'))
  await guest.locator('.moveList').getByText(/Run begins.*Always/).waitFor()
  await press(button(guest, 'End'))
  assert.equal(await slider.inputValue(), last)
  await press(button(guest, 'Back to puzzle'))
  await press(button(guest, 'Timing'))
  assert.equal(await guest.getByLabel('Run begins', { exact: true }).inputValue(), 'smart')
})
