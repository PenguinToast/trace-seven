// Run with TRACE7_SERVER pointing at the native binary and the browser built.
import assert from 'node:assert/strict'
import { validEventId } from '../../engine/effectCause.ts'
import { eventByRef, eventStream } from '../../engine/eventWindow.ts'
import { sample } from '../../puzzles/starters.ts'
import { nextRevision, session } from '../server/testServer.ts'
import { reachable, responsive } from './responsive.mjs'

responsive('Signed opening prompt and live log', async ({ server, open, press, choose, viewport, feature, touch, t }) => {
  const corp = await server.peer('North'), runner = await server.peer('South')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  const room = await corp.send('room', { format: 'starter', private: true, side: 'corp' })
  await runner.send('join', { room, side: 'runner' })
  for (const p of [corp, runner]) await p.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const game = session(match)
  const start = await game.watch(corp)
  const page = await open('/match/' + match, corp)
  const keep = page.locator('button[data-kind=keep]')
  const redraw = page.locator('button[data-kind=mulligan]')
  async function checkOpening(left) {
    await reachable(keep)
    await reachable(redraw)
    assert.equal(await page.locator('html').getAttribute('data-action-hand'), left ? 'left' : 'right')
    assert.equal(await keep.textContent(), left ? 'Hand behalten' : 'Keep hand')
    assert.equal(await redraw.textContent(), left ? 'Neu ziehen' : 'Redraw hand')
    const prompt = left ? 'Diese fünf Karten behalten oder einmal neu ziehen?' : 'Keep these five cards or redraw once?'
    assert((await page.locator('.task').innerText()).includes(prompt))
    if (viewport.width === 660) {
      const { x, width } = await keep.boundingBox()
      assert.equal(x + width / 2 < viewport.width / 2, left)
    }
    if (!touch) {
      await redraw.focus()
      assert(await redraw.evaluate(el => document.activeElement === el))
    }
  }
  async function fullLog(opening) {
    await page.keyboard.press('l')
    const log = page.locator('dialog[open] .matchEvents')
    await reachable(log.locator('input[type=search]'))
    if (opening) assert.match(await log.innerText(), /draws 5 cards/i)
    await page.keyboard.press('Escape')
    await log.waitFor({ state: 'hidden' })
  }
  await checkOpening(false)
  if (!feature && [382, 385].includes(viewport.width)) {
    await page.setViewportSize({ width: 669, height: 867 })
    await reachable(redraw)
    await page.setViewportSize(viewport)
    await reachable(keep)
  }
  await fullLog(true)

  // Exercise the actual socket reader on reconnect. The test peer normally
  // expands the same captions, so checking the peer alone cannot prove this.
  let opening
  page.on('websocket', ws => ws.on('framereceived', ({ payload }) => {
    const frame = JSON.parse(payload)
    opening ??= (frame.snapshot ?? frame.value)?.view
  }))
  await page.evaluate(() => {
    localStorage.language = 'de'
    localStorage.actionHand = JSON.stringify('left')
  })
  await page.reload()
  await checkOpening(true)
  assert(opening.promptMessage && !('prompt' in opening))
  assert(opening.actions.every(a => a.labelMessage && !('label' in a)))
  assert(!('log' in opening) && opening.logMessages.length && opening.logMessages.every(r => r.message && !('raw' in r)))
  const stream = eventStream()
  assert(stream.accept(start.view) && stream.accept(opening))
  assert.deepEqual(opening.events.map(e => e.eventId), start.view.events.map(e => e.eventId))

  const kept = nextRevision(corp.ws, match, start.brief.revision + 1)
  await choose(keep)
  await keep.waitFor({ state: 'hidden' })
  await kept
  await game.move(runner, 'keep')
  const credit = page.locator('button[data-kind=credit]')
  await reachable(credit)
  const before = await game.watch(corp)
  const earned = nextRevision(corp.ws, match, before.brief.revision + 1)
  await press(credit)
  const after = (await earned).view
  assert.equal(after.corp.credits, before.view.corp.credits + 1)
  assert(stream.accept(before.view) && stream.accept(after))
  assert(after.events.length && after.events.every(e => validEventId(e.eventId)))
  const income = after.resources.find(r => r.side === 'corp' && r.kind === 'credits' && r.amount === 1)
  assert.equal(income.cause.kind, 'event')
  assert.equal(eventByRef(after, income.cause.event)?.at, income.owner)
  await fullLog(false)
})

responsive('Editor picker hints and group confirmation', async ({ server, open, press, choose, t }) => {
  const player = await server.peer('Designer')
  t.after(() => player.ws.close())
  const puzzle = sample('runner', s => s)
  puzzle.runner.hand = ['sure_gamble', 'creative_commission', 'mayfly', 'fermenter', 'unity', 'moshing']
  const { id } = await player.send('savePuzzleDraft', { puzzle })
  const input = { puzzle, mode: 'record' }
  const setup = await player.send('puzzleAuthorPlay', input)
  const play = setup.view.actions.find(a => a.kind === 'play' && a.id === 'moshing')
  let wire
  player.ws.on('message', data => {
    const { value } = JSON.parse(data.toString())
    if (value?.view?.pickHintMessage) wire = value.view
  })
  const preview = await player.send('puzzleAuthorPlay', { ...input, action: { key: play.key } })
  assert.equal(preview.view.pickHint, 'Then gain 3₡ and draw 3 cards.')
  assert(wire.pickHintMessage && !('pickHint' in wire))
  const page = await open('/puzzles/edit/' + id, player)
  const record = page.getByRole('button', { name: 'Record solution', exact: true })
  await reachable(record)
  await press(record)
  await page.getByRole('group', { name: 'Pauses' }).waitFor()
  await press(page.locator('.face[data-uid="' + play.card + '"]:visible').first())
  const sheet = page.locator('dialog[open] .pickSheet')
  const hint = sheet.locator('.pickHint')
  await reachable(hint)
  assert.match(await hint.innerText(), /Then gain.*3.*draw 3 cards/)
  assert.match(await sheet.innerText(), /Trash 3 cards from your grip/)
  const choices = sheet.locator('.pickCard[data-action]')
  assert.equal(await choices.count(), 5)
  const commit = sheet.locator('[data-commit-picks]')
  assert(await commit.isDisabled())
  for (const i of [0, 4, 2]) {
    const card = choices.nth(i)
    // The art deliberately overfills its crop. Check the visible caption's
    // fit, the button's bounds and the hit target independently.
    await card.scrollIntoViewIfNeeded()
    await reachable(card.locator('.choiceCaption'))
    assert(await card.evaluate(el => {
      const r = el.getBoundingClientRect()
      const hit = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)
      const panes = window.viewport?.segments ?? [{ left: 0, top: 0, right: innerWidth, bottom: innerHeight }]
      const safe = k => parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--safe-' + k)) || 0
      return el.contains(hit) && panes.some(p => r.left >= p.left + safe('left') - 1 && r.right <= p.right - safe('right') + 1 &&
        r.top >= p.top + safe('top') - 1 && r.bottom <= p.bottom - safe('bottom') + 1)
    }))
    await press(card)
  }
  await reachable(commit)
  assert(await commit.isEnabled())
  await choose(commit)
  await sheet.waitFor({ state: 'hidden' })
  await page.locator('button[data-kind=credit]').filter({ hasText: '8₡' }).waitFor()
})
