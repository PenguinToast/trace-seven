import assert from 'node:assert/strict'
import { decisionLabel } from '../../decisionLabels.ts'
import { puzzles } from '../../puzzles/index.ts'
import { solutionMoves } from '../../puzzles/solutionMoves.ts'
import { puzzlePageSize as size } from '../../ui/puzzleLibrary.ts'
import { session } from '../server/testServer.ts'
import { responsive } from './responsive.mjs'

const button = (root, name) => root.getByRole('button', { name, exact: true })

async function fits(page) {
  const issues = await page.evaluate(() => {
    const issues = []
    const root = document.documentElement
    const safe = side => parseFloat(getComputedStyle(root).getPropertyValue('--safe-' + side))
    const panes = window.viewport?.segments ?? [{ left: 0, right: innerWidth }]
    if (root.scrollWidth > innerWidth + 1) issues.push('page overflow')
    for (const item of document.querySelectorAll('.puzzleEntry, .pagination, .pagination button, .pageJump')) {
      const r = item.getBoundingClientRect()
      if (item.scrollWidth > item.clientWidth + 2) issues.push(item.className + ' overflow')
      if (!panes.some(p => r.left >= p.left + safe('left') - 1 && r.right <= p.right - safe('right') + 1))
        issues.push(item.className + ' outside pane')
    }
    return issues
  })
  assert.deepEqual(issues, [])
}

responsive('Puzzle library pages', async ({ server, open, press, touch, viewport, feature, t }) => {
  const player = await server.peer('Solver')
  t.after(() => player.ws.close())
  const page = await open('/puzzles', player)
  const rows = page.locator('.puzzleEntry')
  const pages = page.getByRole('group', { name: 'Puzzle pages' })
  const top = pages.first(), bottom = pages.last()
  const query = page.getByRole('searchbox', { name: 'Find a puzzle or card' })
  async function check(index, entries = puzzles) {
    const expected = entries.slice(index * size, (index + 1) * size)
    await rows.first().getByText(expected[0].title, { exact: true }).waitFor()
    assert.deepEqual(await rows.locator('strong').allTextContents(), expected.map(p => p.title))
    assert.equal(await pages.count(), entries.length > size ? 2 : 0)
    if (entries.length > size) {
      for (const bar of [top, bottom]) {
        const summary = button(bar, 'Jump to page')
        assert.match(await summary.innerText(), new RegExp('Page ' + (index + 1) + ' of ' + Math.ceil(entries.length / size)))
        assert.equal(await button(bar, 'Previous page').isDisabled(), index === 0)
        assert.equal(await button(bar, 'Next page').isDisabled(), (index + 1) * size >= entries.length)
      }
    }
    await fits(page)
  }
  async function turn(bar, direction) {
    await press(button(bar, direction + ' page'))
    await top.locator('.pageSummary:focus').waitFor()
  }
  async function openPuzzle(target) {
    await press(target)
    await page.waitForURL(url => url.pathname.startsWith('/match/'))
    await page.locator('.puzzleDesk').waitFor()
    return new URL(page.url()).pathname.split('/')[2]
  }
  await page.locator('.puzzleEntry:enabled').first().waitFor()
  await check(0)
  await turn(bottom, 'Next')
  await check(1)
  const opened = await openPuzzle(rows.nth(5))
  assert.equal((await session(opened).watch(player)).brief.puzzle, puzzles[size + 5].id)
  await page.goBack()
  await page.locator('.puzzleEntry:focus').waitFor()
  await check(1)
  assert(await rows.nth(5).evaluate(el => document.activeElement === el))
  await turn(top, 'Next')
  await check(2)
  await turn(bottom, 'Previous')
  await check(1)

  await press(button(top, 'Jump to page'))
  const field = top.getByRole('textbox', { name: 'Page number' })
  await field.fill('99')
  assert(await button(top, 'Go').isDisabled())
  if (touch) await press(button(top, 'Cancel page jump'))
  else await field.press('Escape')
  await top.locator('.pageSummary:focus').waitFor()
  await press(button(bottom, 'Jump to page'))
  const target = bottom.getByRole('textbox', { name: 'Page number' })
  await target.fill('3')
  if (touch && !feature) {
    await page.setViewportSize({ width: viewport.height, height: viewport.width })
    assert.equal(await target.inputValue(), '3')
    await fits(page)
    await page.setViewportSize(viewport)
  }
  await fits(page)
  if (touch) await press(button(bottom, 'Go'))
  else await target.press('Enter')
  await top.locator('.pageSummary:focus').waitFor()
  await check(2)

  const runners = puzzles.filter(p => p.side === 'runner')
  await press(page.locator('.puzzleTools button.runner'))
  await check(0, runners)
  await turn(top, 'Next')
  await check(1, runners)
  const surprise = await openPuzzle(button(page, 'Surprise me'))
  const picked = (await session(surprise).watch(player)).brief.puzzle
  assert(runners.some(p => p.id === picked))
  await page.goBack()
  await page.locator('.puzzleShuffle:focus').waitFor()
  await check(1, runners)
  await query.fill('no such puzzle')
  await page.locator('.puzzleEmpty').waitFor()
  assert.equal(await pages.count(), 0)
  await press(button(page, 'Clear filters'))
  await check(0)
  await query.fill('Geometric Series')
  await check(0, puzzles.filter(p => p.title === 'Geometric Series'))
  await press(button(page, 'Clear filters'))
  await check(0)

  // Solve the final entry of page one through the second connection.
  // Next puzzle must advance past the page break in the same filtered list.
  const last = await openPuzzle(rows.last())
  const game = session(last)
  for (const label of solutionMoves['coverage-map']) {
    const snap = await game.watch(player)
    const action = snap.view.actions.find(a => decisionLabel(snap.view, a) === label)
    assert(action, label)
    await player.send('move', { ...game.stamp(snap), key: action.key })
  }
  await press(button(page, 'Next puzzle'))
  await page.waitForURL(url => url.pathname.startsWith('/match/') && !url.pathname.endsWith(last))
  const next = new URL(page.url()).pathname.split('/')[2]
  assert.equal((await session(next).watch(player)).brief.puzzle, puzzles[size].id)
  await page.goBack()
  await press(button(page, 'All puzzles'))
  await page.locator('.puzzleEntry:focus').waitFor()
  await check(0)
  assert(await rows.last().evaluate(el => document.activeElement === el))
  assert.match(await page.locator('.puzzleTotal').innerText(), /1\s*\//)
})
