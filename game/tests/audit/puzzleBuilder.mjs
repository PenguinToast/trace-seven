import { readFile } from 'node:fs/promises'
import assert from 'node:assert/strict'
import { responsive } from './responsive.mjs'
responsive('Record a Runner solution', async ({ server, open, press, viewport, touch, feature, t, mixedPrimary }) => {
  const u = await server.peer('Author')
  t.after(() => u.ws.close())
  const page = await open('/puzzles', u)
  const b = (name, root = page) => root.getByRole('button', { name, exact: true })
  const q = s => page.locator(s + ':visible').first()
  const by = name => page.getByLabel(name, { exact: true })
  const dialog = page.getByRole('dialog')
  async function check(name) {
    assert(
      await page.evaluate(() => {
        const d = document.querySelector('dialog[open]')
        const panes = window.viewport?.segments ?? [{ left: 0, top: 0, right: innerWidth, bottom: innerHeight }]
        const st = getComputedStyle(document.documentElement)
        const safe = k => parseFloat(st.getPropertyValue('--safe-' + k)) || 0
        const r = d?.getBoundingClientRect()
        return (
          document.documentElement.scrollWidth <= innerWidth + 1 &&
          (!r ||
            (d.scrollWidth <= d.clientWidth + 1 &&
              panes.some(
                p =>
                  r.left >= p.left + safe('left') - 1 &&
                  r.right <= p.right - safe('right') + 1 &&
                  r.top >= p.top + safe('top') - 1 &&
                  r.bottom <= p.bottom - safe('bottom') + 1
              )))
        )
      }),
      name
    )
  }
  await b('New puzzle').waitFor()
  await check('official')
  await press(b('New puzzle'))
  await press(dialog.getByRole('button', { name: /First breach/ }))
  await b('New server').waitFor()
  const id = page.url().split('/').at(-1)
  await check('board')
  const remote = q('[data-site=remote1] .roots [data-uid]')
  if (mixedPrimary) {
    await remote.scrollIntoViewIfNeeded()
    const r = await remote.boundingBox(),
      cdp = await page.context().newCDPSession(page)
    await cdp.send('Input.dispatchTouchEvent', {
      type: 'touchStart',
      touchPoints: [{ x: r.x + r.width / 2, y: r.y + r.height / 2 }],
    })
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  } else if (!touch) await remote.press('Enter')
  else await press(remote)
  assert.equal(await by('Zone').inputValue(), 'root.remote1')
  await press(b('Done'))
  await press(b('New server'))
  await check('new')
  await press(b('Ice', dialog))
  await press(b('Move existing'))
  await press(dialog.getByRole('button', { name: /Maskirovka.*R&D/ }))
  assert.equal(await by('Zone').inputValue(), 'ice.remote2')
  await press(b('Done'))
  await q('[data-site=remote2]').waitFor()
  await press(q('[data-site=remote2] .icebank [data-uid]'))
  await press(b('Remove', dialog))
  await dialog.waitFor({ state: 'hidden' })
  await page.locator('[data-site=remote2]').waitFor({ state: 'detached' })
  await press(b('Undo edit'))
  await q('[data-site=remote2]').waitFor()
  await press(b('Undo edit'))
  await page.locator('[data-site=remote2]').waitFor({ state: 'detached' })
  await press(b('Add cards'))
  await by('Zone').selectOption('grip')
  await by('Find cards').fill('Cleaver')
  await press(b('Add Cleaver'))
  await press(b('Done'))
  await press(q('.pbGoal'))
  await by('Title').fill('Pierce the barrier')
  await press(b('Goal card'))
  await check('goal')
  await press(b('Choose Offworld Office'))
  await press(b('Cover card'))
  await by('Find cards').fill('Cleaver')
  if (touch && !feature) {
    await page.setViewportSize({ width: viewport.height, height: viewport.width })
    assert.equal(await by('Find cards').inputValue(), 'Cleaver')
    await page.setViewportSize(viewport)
  }
  await press(b('Choose Cleaver'))
  await check('setup')
  await press(b('Done'))
  await press(b('Intel & Hints'))
  await press(b('＋ Zone'))
  await by('Show').selectOption('cards')
  await by('Cards').selectOption('some')
  await page
    .getByText(/Hedge Fund/)
    .first()
    .waitFor()
  await page.getByRole('textbox', { name: 'Hint 1' }).fill('Check your breakers.')
  await check('notes')
  await press(b('Done'))
  await press(b('Runner view'))
  await page
    .locator('.pbPreview')
    .getByText(/Hedge Fund/)
    .waitFor()
  assert.equal(await b('New server').count(), 0)
  await page.locator('.draftSave[aria-label=Saved]').waitFor()
  const { puzzle } = await u.send('puzzleDraft', { draft: id })
  assert.equal(puzzle.title, 'Pierce the barrier')
  assert.equal(puzzle.art, 'cleaver')
  await press(b('Record solution'))
  const record = (moves, action) => u.send('puzzleAuthorPlay', { puzzle, mode: 'record', moves, action })
  let r = await record()
  async function move(kind, select) {
    const matches = r.view.actions.filter(select)
    assert.equal(matches.length, 1, kind)
    const [action] = matches
    const target = q('[data-action="' + action.key + '"]')
    if (
      action.card &&
      !(await target
        .waitFor({ timeout: 800 })
        .then(() => true)
        .catch(() => false))
    )
      await press(q('.face[data-uid="' + action.card + '"]'))
    await press(target)
    r = await record(r.moves, { key: action.key })
    assert.ifError(r.error)
    assert.equal(r.moves.at(-1).kind, kind)
  }
  await move('run', a => a.kind === 'run' && a.server === 'remote1')
  await move('break', a => a.dynamic === 'auto-pump-and-break')
  await press(b('Step back'))
  await press(b('Next move'))
  await move('approach', a => a.kind === 'continue')
  await move('steal', a => a.access === 'steal')
  await press(q('.pbFinish').getByRole('button', { name: 'Review moves' }))
  const [d] = await Promise.all([page.waitForEvent('download'), press(b('Download JSON', dialog))])
  const exported = JSON.parse(await readFile(await d.path(), 'utf8'))
  assert.deepEqual(exported.moves, r.moves)
  await press(b('Publish puzzle', dialog))
  await check('publish')
  await press(b('Publish puzzle', dialog))
  await b('Copy link').waitFor()
  await press(b('Close', dialog))
  await page.reload()
  await q('.pbPublish').waitFor()
  await press(q('.pbGoal'))
  await by('Runner · Credits').fill('0')
  await press(b('Done'))
  await q('.pbWarn').waitFor()
  await press(b('Undo edit'))
  await q('.pbPublish').waitFor()
  const saved = await u.send('puzzleDraft', { draft: id })
  assert.equal(saved.publication.visibility, 'link')
  assert.equal(saved.puzzle.moves.length, 4)
})
