import assert from 'node:assert/strict'
import { sample } from '../../puzzles/starters.ts'
import { puzzleAuthorPlay } from '../../server/puzzleAuthorPlay.ts'
import { responsive } from './responsive.mjs'

responsive('Corp author', async ({ server, open, press, viewport, feature, touch, t }) => {
  const peer = await server.peer('Editor')
  t.after(() => peer.ws.close())
  const page = await open('/puzzles/mine', peer)
  const btn = n => page.getByRole('button', { name: n, exact: true })
  const enter = target => (touch ? press(target) : target.press('Enter'))
  const zone = page.getByLabel('Zone', { exact: true })
  const visible = s => page.locator(s + ':visible').first()
  async function fits() {
    const errors = await page.evaluate(() => {
      const issues = []
      const safe = k => parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--safe-' + k)) || 0
      const panes = window.viewport?.segments ?? [{ left: 0, right: innerWidth, top: 0, bottom: innerHeight }]
      if (document.documentElement.scrollWidth > innerWidth + 1) issues.push('horizontal overflow')
      for (const el of document.querySelectorAll('.pbNav button, .pbBlock button, .pbFinish button, dialog[open]')) {
        const r = el.getBoundingClientRect()
        if (!r.width || !r.height) continue
        if (!panes.some(p => r.x >= p.left + safe('left') - 1 && r.right <= p.right - safe('right') + 1))
          issues.push([el.className, el.textContent.slice(0, 40), r.left, r.right])
      }
      return issues
    })
    assert.deepEqual(errors, [])
  }
  async function expectZone(target, name, detail) {
    await enter(target)
    assert.equal(await zone.inputValue(), name)
    if (detail) await page.locator('.ze-current').getByText(detail, { exact: false }).first().waitFor()
    await fits()
    await press(btn('Done'))
  }
  await press(btn('New puzzle'))
  await press(page.getByRole('button', { name: /Final advance/ }))
  await page.locator('.pbApp.edit').waitFor()
  await btn('Flip board').waitFor()
  await fits()
  await expectZone(visible('.hand .face'), 'hq', 'Hedge Fund')
  await press(btn('Flip board'))
  await expectZone(visible('.hand .face'), 'grip', 'Sure Gamble')
  await expectZone(visible('.rig .face'), 'rig')
  await press(btn('Flip board'))
  await expectZone(visible('.pilot.corp .ident'), 'corpId')
  await expectZone(visible('.pilot.runner .track'), 'runnerScored')
  await enter(visible('.pilot.corp .money'))
  await page.locator('.pSettings').waitFor()
  await press(btn('Done'))
  await expectZone(visible('[data-site=hq] .sitename'), 'hq')
  await expectZone(visible('[data-site=rd] .pbIce'), 'ice.rd')
  await expectZone(visible('[data-site=remote1] .icebank .face'), 'ice.remote1', 'Maskirovka')
  await expectZone(visible('[data-site=remote1] .roots .face'), 'root.remote1', 'Offworld Office')
  await enter(btn('New server'))
  await page.getByText('Create Server 2', { exact: true }).first().waitFor()
  await press(btn('Ice'))
  await press(btn('Move existing'))
  await page.getByLabel('Find cards').fill('Maskirovka')
  if (!feature && touch) {
    await page.setViewportSize({ width: viewport.height, height: viewport.width })
    assert.equal(await page.getByLabel('Find cards').inputValue(), 'Maskirovka')
    await fits()
    await page.setViewportSize(viewport)
  }
  await press(page.locator('.ze-results button').filter({ hasText: 'Server 1' }))
  assert.equal(await zone.inputValue(), 'ice.remote2')
  await press(btn('Done'))
  await page.locator('[data-site=remote2]').waitFor()
  await press(btn('Undo edit'))
  await page.locator('[data-site=remote2]').waitFor({ state: 'detached' })
  await press(btn('Intel & Hints'))
  await page.getByText('Hints and explanation (optional)').waitFor()
  for (const name of ['Hint 1', 'Hint 2', 'Explanation after solving'])
    await page.getByRole('textbox', { name, exact: true }).fill('')
  await fits()
  await press(btn('Done'))
  await press(btn('Corp view'))
  await page.locator('.pbApp.preview').waitFor()
  assert(!(await btn('New server').isVisible()))
  await fits()
  await press(btn('Record solution'))
  await page.locator('.pbApp.record').waitFor()
  await press(btn('Goal'))
  await press(btn('Back to board'))
  await press(btn('Timing'))
  await press(page.getByRole('checkbox', { name: 'Stop at all windows' }))
  await page.getByText('Turn this off to use your saved settings below.').waitFor()
  await press(btn('Return to table'))
  const puzzle = sample('corp', s => s)
  let game = puzzleAuthorPlay({ puzzle, mode: 'record', action: { key: 'windows' } })
  for (const kind of ['continue', 'advance', 'score']) {
    await page.locator('.table[data-revision="' + game.validCount + '"]').waitFor()
    // BoardCard suppresses rapid repeat taps to prevent accidental scoring.
    if (kind === 'score') await page.waitForTimeout(380)
    const action = game.view.actions.find(a => a.kind === kind)
    const key = action.key
    const offer = visible('[data-action="' + key + '"]')
    if (!(await offer.isVisible())) await press(visible('[data-site=remote1] .roots .face'))
    await press(offer)
    game = puzzleAuthorPlay({ puzzle, mode: 'record', moves: game.moves, action: { key } })
  }
  // Share directly from the win with all three text fields empty.
  await press(btn('Publish puzzle'))
  const dialog = page.getByRole('dialog')
  await press(dialog.getByRole('button', { name: 'Publish puzzle' }))
  await btn('Copy link').waitFor()
  const saved = await peer.send('puzzleDraft', { draft: page.url().split('/').at(-1) })
  assert.equal(saved.publication.visibility, 'link')
  assert.deepEqual(saved.puzzle.hints, ['', ''])
  assert.equal(saved.puzzle.insight, '')
  assert.deepEqual(saved.puzzle.moves, game.moves)
  await press(dialog.getByRole('button', { name: 'Close' }))
  await fits()
  await press(btn('Step back'))
  await press(btn('Next move'))
  await btn('Publish puzzle').waitFor()
  await press(btn('Review moves').first())
  await fits()
  await press(btn('Play from start'))
  await btn('Next move').waitFor()
  await press(btn('Edit position').first())
  await btn('Publish puzzle').waitFor()
  await fits()
})
