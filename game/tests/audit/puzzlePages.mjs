import assert from 'node:assert/strict'
import { boardMove } from '../../liveMove.ts'
import { puzzleChoice, puzzleLine } from '../../rust/puzzleLine.mjs'
import { puzzles } from '../../puzzles/index.ts'
import { sample } from '../../puzzles/starters.ts'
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
    for (const item of document.querySelectorAll('.puzzleEntry, .puzzleDaily button, .puzzleTools button, .puzzleFind, .puzzleFilters select, .puzzleTurns, .pagination, .pagination button, .pageJump, .puzzleDesk, .puzzleNotes, .puzzleFact, .puzzleFact .card-mention')) {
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
    assert.deepEqual(await rows.evaluateAll(items => items.map(row => row.querySelector('.puzzleTurns')?.textContent ?? '')),
      expected.map(p => p.turns > 1 ? p.turns + ' turns' : ''))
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
  await follow(player, game, puzzleLine(puzzles[size - 1]))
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

async function follow(player, game, frames) {
  for (const frame of frames) {
    let snap = await game.watch(player)
    for (let i = 0; i < 80 && !snap.view.actions.length && !snap.brief.winner; i++) {
      await new Promise(resolve => setTimeout(resolve, 50))
      snap = await game.watch(player)
    }
    const { action, plan } = puzzleChoice(snap.view, frame, 'Solver')
    await player.send('move', { ...game.stamp(snap), ...boardMove(snap.view, action.key, plan) })
  }
}

responsive('Multi-turn puzzles', async ({ server, open, press, touch, viewport, feature, t }) => {
  const player = await server.peer('Solver')
  t.after(() => player.ws.close())
  const page = await open('/puzzles', player)
  const difficulty = page.getByLabel('Difficulty', { exact: true })
  const objective = page.getByLabel('Goal', { exact: true })
  const progress = page.getByLabel('Progress', { exact: true })
  const rows = page.locator('.puzzleEntry')
  await rows.first().waitFor()
  await difficulty.selectOption('2')
  await objective.selectOption('score')
  const practice = puzzles.filter(p => p.difficulty === 2 && p.target.kind === 'score')
  assert.deepEqual(await rows.locator('strong').allTextContents(), practice.map(p => p.title))
  await fits(page)
  const p = practice.find(p => p.id === 'after-hours')
  const row = rows.filter({ hasText: p.title })
  await row.getByText('2 turns', { exact: true }).waitFor()
  await row.getByText('Score 2 agendas.').waitFor()
  if (touch) await press(row)
  else await row.press('Enter')
  const desk = page.locator('.puzzleDesk')
  const badge = desk.locator('.puzzleTurns')
  await badge.filter({ hasText: 'Turn 1 of 2' }).waitFor()
  const path = new URL(page.url()).pathname
  const game = session(path.split('/')[2])
  await fits(page)
  async function inspect(root, name) {
    const link = button(root, 'Inspect ' + name)
    if (touch) await press(link)
    else {
      await link.hover()
      await link.press('Enter')
    }
    const card = page.getByRole('dialog', { name, exact: true })
    await card.locator('.details').waitFor()
    if (touch) await press(button(card, 'Close'))
    else await page.keyboard.press('Escape')
    await card.waitFor({ state: 'hidden' })
    if (!touch) assert(await link.evaluate(el => document.activeElement === el))
  }
  await press(button(desk, 'Hints'))
  const notes = page.locator('.puzzleNotes')
  await notes.getByText(/Architect plays between/).waitFor()
  assert.equal(await notes.getByText('Starting position').count(), 0)
  await press(button(notes, 'Show hint 1'))
  assert.equal(await notes.locator('section p').innerText(), p.hints[0])
  if (touch && !feature) {
    await page.setViewportSize({ width: viewport.height, height: viewport.width })
    assert.equal(await notes.locator('section p').innerText(), p.hints[0])
    await fits(page)
    await page.setViewportSize(viewport)
  }
  await press(button(notes, 'Watch solution'))
  await press(button(page, 'Browse moves'))
  await page.getByLabel('Show moves by turn').selectOption({ label: 'Turn 2' })
  await press(page.locator('.moveList button').first())
  await press(button(page.locator('.scrub'), 'Match log'))
  await page.getByLabel('Filter by turn').selectOption({ label: 'Turn 2' })
  await page.keyboard.press('Escape')
  await press(button(page, 'Back to puzzle'))
  assert.equal(await desk.locator('.puzzleProgress').textContent(), '0/2')
  const frames = puzzleLine(p)
  await follow(player, game, frames.slice(0, -1))
  await badge.filter({ hasText: 'Final turn' }).waitFor()
  await desk.getByText('1/2', { exact: true }).waitFor()
  await press(button(page, 'Rewind'))
  await page.getByLabel('Jump to the first decision of a turn').selectOption({ label: 'Turn 2' })
  await page.keyboard.press('Escape')
  const recordings = []
  page.on('websocket', ws => ws.on('framesent', ({ payload }) => {
    const request = JSON.parse(payload)
    if (request.op === 'replay') recordings.push(request.stats ? 'stats' : 'playback')
  }))
  await page.reload()
  await badge.filter({ hasText: 'Final turn' }).waitFor()
  await fits(page)
  await follow(player, game, frames.slice(-1))
  await desk.getByText('Puzzle solved').waitFor()
  await desk.getByText('2/2', { exact: true }).waitFor()
  await press(button(desk, 'Your stats'))
  const stats = page.locator('.matchStats')
  assert.equal(await stats.locator('[data-stat=agendas] .corp b').innerText(), '2')
  assert.deepEqual(recordings, [])
  await press(button(stats, 'Economy'))
  const flags = stats.locator('.agendaFlags [data-flag]')
  await flags.first().waitFor()
  assert.equal(await flags.count(), 2)
  const step = await flags.first().getAttribute('data-flag')
  await press(flags.first())
  await press(button(stats, 'Replay this move'))
  assert.equal(await page.getByRole('slider', { name: 'Replay move' }).inputValue(), step)
  await button(page, 'Back to result').waitFor()
  await page.goBack()
  assert.equal(await flags.first().getAttribute('aria-pressed'), 'true')
  assert.deepEqual(recordings, ['stats'])
  await press(button(page, 'Back to puzzle'))
  await press(button(desk, 'Step back'))
  await desk.getByText('1/2', { exact: true }).waitFor()
  await press(button(desk, 'Restart'))
  await badge.filter({ hasText: 'Turn 1 of 2' }).waitFor()
  await page.goBack()
  await row.waitFor()
  assert.equal(await difficulty.inputValue(), '2')
  assert.equal(await objective.inputValue(), 'score')
  assert.match(await row.innerText(), /Solved/)
  await progress.selectOption('solved')
  assert.deepEqual(await rows.locator('strong').allTextContents(), [p.title])
  await press(button(page, 'Clear filters'))
  const goal = 'Steal Bellona from Server 1.'
  await page.getByRole('searchbox').fill(goal)
  await rows.getByText(goal).waitFor()
  await press(rows.filter({ hasText: 'Incubation' }))
  await badge.waitFor()
  await inspect(desk.locator(':scope > strong'), 'Bellona')
  await press(button(desk, 'Hints'))
  await press(button(notes, 'Show hint 1'))
  await press(button(notes, 'Show hint 2'))
  assert.equal(await notes.locator('section p').count(), 2)
  await press(button(notes, 'Back to board'))
  await page.goto(server.url())
  await page.locator('.homeMessage strong').filter({ hasText: '2 turns' }).waitFor()
  await page.locator('.homeMessage').getByText(goal).waitFor()
  await press(button(page, 'Resume puzzle'))
  await badge.waitFor()

  // Inspect a card revealed by the setup and one named in an authored note.
  await page.goto(new URL('/puzzles', server.url()).href)
  await page.getByRole('searchbox').fill('Dead Drop')
  await press(rows.filter({ hasText: 'Dead Drop' }))
  await desk.waitFor()
  const intel = desk.locator('.puzzleIntel')
  const expanded = await intel.isVisible()
  if (expanded) await inspect(intel, 'Stoke the Embers')
  await press(button(desk, expanded ? 'Hints' : 'Intel & Hints'))
  await inspect(notes.locator('.puzzleFact').filter({ hasText: 'R&D' }), 'Stoke the Embers')
  await inspect(notes, 'Hybrid Release')
  await fits(page)
  await press(button(notes, 'Back to board'))
})

responsive('Optional puzzle hints', async ({ server, open, press, touch, viewport, feature, t }) => {
  const author = await server.peer('Designer')
  t.after(() => author.ws.close())
  const page = await open('/puzzles/community')
  const desk = page.locator('.puzzleDesk')
  const notes = page.locator('.puzzleNotes')
  async function watch() {
    await press(button(notes, 'Watch solution'))
    const slider = page.getByRole('slider', { name: 'Replay move' })
    await slider.waitFor()
    assert.equal(await slider.getAttribute('max'), '1')
    await press(button(page, 'Next move'))
    assert.equal(await slider.inputValue(), '1')
    await press(button(page, 'Back to puzzle'))
    await desk.waitFor()
  }
  for (const hint of ['You already have enough.', '']) {
    const puzzle = sample('corp', s => s)
    puzzle.servers[1].root[0].counters.advancement = 4
    puzzle.hints = ['', hint]
    puzzle.insight = ''
    if (!hint) puzzle.intel = ['Only one click left.']
    puzzle.moves = [{ actor: 'corp', kind: 'score', card: { id: puzzle.art } }]
    const { id, revision } = await author.send('savePuzzleDraft', { puzzle })
    const { publication } = await author.send('publishPuzzle', { draft: id, revision, visibility: 'link' })
    await page.goto(new URL('/puzzles/play/' + publication.id + '#key=' + publication.key, server.url()).href)
    await press(button(page, 'Play puzzle'))
    const guidance = desk.getByRole('button', { name: hint ? /Hints$/ : /Solution$/ })
    await press(guidance)
    await notes.waitFor()
    if (hint) {
      await press(button(notes, 'Show hint 1'))
      assert.deepEqual(await notes.locator('section p').allInnerTexts(), [hint])
      if (touch && !feature) {
        await page.setViewportSize({ width: viewport.height, height: viewport.width })
        await fits(page)
        await page.setViewportSize(viewport)
      }
    } else {
      assert.deepEqual(await notes.locator('.puzzleFact').allInnerTexts(), puzzle.intel)
      assert.equal(await notes.locator('section').count(), 0)
    }
    assert.equal(await notes.getByRole('button', { name: /Show hint/ }).count(), 0)
    await fits(page)
    await watch()
    // The editor and the solver have distinct signed capabilities.
    const offer = page.locator('[data-kind="score"][data-action]:visible').first()
    if (!(await offer.isVisible())) await press(page.locator('[data-site=remote1] .roots .face:visible').first())
    await press(offer)
    await desk.getByText('Puzzle solved').waitFor()
    await press(button(desk, 'Solution'))
    await notes.waitFor()
    assert.equal(await notes.locator('section').count(), 0)
    await fits(page)
    await watch()
    await desk.getByText('Puzzle solved').waitFor()
  }
})

responsive('Puzzle opponent plans', async ({ server, open, press, t }) => {
  const player = await server.peer('Solver')
  t.after(() => player.ws.close())
  const page = await open('/puzzles', player)
  const p = puzzles.find(p => p.id === 'match-point')
  await page.getByRole('searchbox').fill(p.title)
  await press(page.locator('.puzzleEntry').filter({ hasText: p.title }))
  const desk = page.locator('.puzzleDesk')
  const notes = page.locator('.puzzleNotes')
  const plans = 'Architect adapts to your opening. If plans tie, restarting can change the reply.'
  await desk.waitFor()
  const game = session(new URL(page.url()).pathname.split('/')[2])
  const faced = []
  for (let attempt = 0; attempt < 2; attempt++) {
    if (attempt) await press(button(desk, 'Restart'))
    await desk.getByText('Turn 1 of 2').waitFor()
    await desk.getByText(plans).waitFor()
    await fits(page)
    await press(desk.getByRole('button', { name: /Hints/ }))
    await notes.getByText(plans).waitFor()
    await press(button(notes, 'Show hint 1'))
    await press(button(notes, 'Show hint 2'))
    assert.deepEqual(await notes.locator('section p').allInnerTexts(), p.hints)
    await fits(page)
    await press(button(notes, 'Watch solution'))
    await press(button(page, 'Browse moves'))
    await page.getByLabel('Show moves by turn').selectOption({ label: 'Turn 1' })
    const defense = page.locator('.moveList button').filter({ hasText: /Rez (Akhet|Flyswatter)/ })
    const ice = (await defense.innerText()).match(/Rez (Akhet|Flyswatter)/)[1].toLowerCase()
    await press(defense)
    await press(button(page, 'Back to puzzle'))
    const branch = [p, ...p.alternatives].findIndex(line => line.moves.some(m => m.kind === 'rez' && m.card.id === ice))
    assert.ok(branch >= 0)
    await follow(player, game, puzzleLine(p, branch))
    await desk.getByText('Puzzle solved').waitFor()
    const breaker = (await game.watch(player)).view.rig[0].id
    assert.equal(breaker, ice === 'akhet' ? 'unity' : 'cleaver')
    faced.push(breaker)
    await fits(page)
    await press(button(desk, 'Solution'))
    await notes.getByText(plans).waitFor()
    assert.equal(await notes.locator('section p').innerText(), p.insight)
    await fits(page)
    await press(button(notes, 'Back to board'))
  }
  assert.deepEqual(faced.sort(), ['cleaver', 'unity'])
})
