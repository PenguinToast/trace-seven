import assert from 'node:assert/strict'
import { replayLifetime, sweepReplays } from '../../server/replayRetention.ts'
import { session } from '../server/testServer.ts'
import { responsive } from './responsive.mjs'

async function fits(control) {
  assert(await control.evaluate(el => {
    const css = getComputedStyle(document.documentElement)
    const safe = side => parseFloat(css.getPropertyValue('--safe-' + side))
    const panes = window.viewport?.segments ?? [{ left: 0, top: 0, right: innerWidth, bottom: innerHeight }]
    const box = el.getBoundingClientRect()
    return document.documentElement.scrollWidth <= innerWidth && el.scrollWidth <= el.clientWidth + 1 &&
      panes.some(p => box.left >= p.left + safe('left') - 1 && box.right <= p.right - safe('right') + 1 &&
        box.top >= p.top + safe('top') - 1 && box.bottom <= p.bottom - safe('bottom') + 1)
  }), 'Stats fit in one pane')
}

async function checkTotals(dialog) {
  await dialog.locator('.statTotals').waitFor()
  assert.deepEqual(await dialog.locator('[data-stat=basicCredit] dd b').allTextContents(), ['1', '0'])
  await fits(dialog)
}

responsive('Saved results and on-demand recordings', async ({ server, open, press, touch, viewport, feature, mixedPrimary, t }) => {
  const corp = await server.peer('Owner')
  const runner = await server.peer('Opponent')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  for (const peer of [corp, runner]) await peer.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const { move } = session(match)
  await move(corp, 'keep')
  await move(runner, 'keep')
  await move(corp, 'credit')
  await move(runner, 'concede')

  const page = await open('/history', corp)
  const button = name => page.getByRole('button', { name, exact: true }).first()
  // Delay real replies at the socket, or fail a single delivery to exercise Retry.
  const calls = [], pending = new Map()
  let summary = 'saved'
  function hold(op) {
    const { promise, resolve } = Promise.withResolvers()
    pending.set(op, resolve)
    return promise
  }
  const release = async pending => (await pending)()
  await page.routeWebSocket('**/*', socket => {
    const upstream = socket.connectToServer()
    const reads = new Map()
    socket.onMessage(raw => {
      const { op, stats, id } = JSON.parse(raw)
      if (['watch', 'matchTotals', 'replay', 'log'].includes(op)) {
        calls.push(stats ? 'stats' : op)
        reads.set(id, op)
      }
      upstream.send(raw)
    })
    upstream.onMessage(raw => {
      const { id, value } = JSON.parse(raw)
      const op = reads.get(id)
      reads.delete(id)
      if (summary !== 'saved' && op === 'watch') {
        delete value.brief.totals
        value.brief.totalsPending = summary === 'cold' || undefined
        return socket.send(JSON.stringify({ id, value }))
      }
      const held = pending.get(op)
      if (!held) return socket.send(raw)
      pending.delete(op)
      held(error => socket.send(error ? JSON.stringify({ id, error }) : raw))
    })
  })
  // Finish initial account loading before reloading into the routed socket.
  await button('Result').waitFor()
  await page.reload()
  let watch = hold('watch')
  const result = page.locator('.matchStats')
  await press(button('Result'))
  await watch
  await page.getByText('Restoring the table…', { exact: true }).waitFor()
  await release(watch)
  await checkTotals(result)
  assert.deepEqual(calls.splice(0), ['watch'])

  const replay = hold('replay')
  if (mixedPrimary) {
    const cdp = await page.context().newCDPSession(page)
    await button('Economy').scrollIntoViewIfNeeded()
    const { x, y, width, height } = await button('Economy').boundingBox()
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: x + width / 2, y: y + height / 2 }] })
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  } else await press(button('Economy'))
  const fail = await replay
  await result.getByText('Loading…').waitFor()
  assert.deepEqual(calls.splice(0), ['stats'])
  fail('The recording is unavailable.')
  await button('Retry').waitFor()
  const tabs = await button('Totals').isVisible()
  if (tabs) await press(button('Totals'))
  await checkTotals(result)
  if (tabs) await press(button('Economy'))
  await press(button('Retry'))
  const timeline = result.getByRole('slider', { name: 'Credit pools' })
  await timeline.waitFor()
  assert.deepEqual(calls.splice(0), ['stats'])
  if (touch) await press(result.locator('.creditPlot'))
  else await timeline.press('ArrowLeft')
  const selected = await timeline.getAttribute('aria-valuenow')
  assert(Number(selected) > 0 && Number(selected) < Number(await timeline.getAttribute('aria-valuemax')))
  await press(button('Replay this move'))
  const slider = page.getByRole('slider', { name: 'Replay move' })
  assert.equal(await slider.inputValue(), selected)
  await press(button('Back to result'))
  assert.equal(await timeline.getAttribute('aria-valuenow'), selected)
  assert.deepEqual(calls.splice(0), [], 'The jump reuses the downloaded recording')

  // The cached result stays interactive with both replies pending.
  await press(button('Match history'))
  watch = hold('watch')
  await press(button('Result'))
  await watch
  await checkTotals(result)
  assert.deepEqual(calls.splice(0), ['watch'])
  const economy = hold('replay')
  await press(button('Economy'))
  await economy
  await result.getByText('Loading…').waitFor()
  assert.deepEqual(calls.splice(0), ['stats'])
  const log = hold('log')
  await press(button('Final board'))
  const board = page.getByRole('group', { name: 'Final board' })
  await board.waitFor()
  await release(watch)
  await release(economy)
  await release(log)
  assert.deepEqual(calls.splice(0), ['log'])
  if (touch && !feature) {
    await page.setViewportSize({ width: viewport.height, height: viewport.width })
    await board.waitFor()
    await page.setViewportSize(viewport)
  }
  await press(board.getByRole('button', { name: 'Match log' }))
  await page.getByRole('region', { name: 'Match events in play order' }).waitFor()
  await press(button('Close'))
  await press(button('Result'))
  await timeline.waitFor()
  if (tabs) await press(button('Totals'))
  await checkTotals(result)

  await press(button('Match history'))
  watch = hold('watch')
  const recording = hold('replay')
  await press(button('Replay'))
  await watch
  await recording
  await page.getByText('Loading replay…', { exact: true }).waitFor()
  assert.deepEqual(calls.splice(0), ['watch', 'replay'])
  await release(watch)
  await release(recording)
  if (touch) await press(button('Next move'))
  else await button('Next move').press('Enter')
  await page.waitForURL(url => url.searchParams.get('step') === '1')
  assert.equal(await slider.inputValue(), '1')
  await page.goBack()
  await page.waitForURL(url => url.pathname === '/history')
  await button('Result').waitFor()
  await page.goForward()
  await slider.waitFor()
  assert.equal(await slider.inputValue(), '1')
  assert.deepEqual(calls.splice(0), ['watch', 'replay'])
  await press(button('Result'))
  await checkTotals(result)
  if (await button('Economy').isVisible()) await press(button('Economy'))
  await timeline.waitFor()
  assert.deepEqual(calls, [], 'Playback already loaded the recording for Economy')

  // The board can arrive before an older match's counts have been recovered.
  summary = 'cold'
  const counts = hold('matchTotals')
  await page.reload()
  const failCounts = await counts
  await result.getByText('Loading…').waitFor()
  failCounts('The recording is unavailable.')
  await press(button('Retry'))
  await checkTotals(result)
  assert.deepEqual(calls.splice(0), ['watch', 'matchTotals', 'matchTotals'])

  // Opening Economy before counts arrive must preserve both results.
  const late = hold('matchTotals')
  await page.reload()
  await late
  await press(button('Economy'))
  await timeline.waitFor()
  await release(late)
  if (tabs) await press(button('Totals'))
  await checkTotals(result)
  if (tabs) await press(button('Economy'))
  await timeline.waitFor()
  assert.deepEqual(calls.splice(0), ['watch', 'matchTotals', 'stats'])

  await page.goto(new URL('/match/' + match + '/replay', server.url()).href)
  await slider.waitFor()
  await press(button('Result'))
  await checkTotals(result)
  assert.deepEqual(calls.splice(0), ['watch', 'stats'], 'Playback supplies both seats’ counts on return')

  // An older server still needs the seat's recording to reconstruct Totals.
  summary = 'legacy'
  await page.reload()
  await checkTotals(result)
  assert.deepEqual(calls.splice(0), ['watch', 'stats'])
  summary = 'saved'

  // Expire the same recording with the real retention code and start a fresh session.
  await sweepReplays(server.db, '', Date.now() + replayLifetime + 1000)
  await page.goto(new URL('/history', server.url()).href)
  await page.locator('.matchRecord .expired').filter({ hasText: 'Replay expired' }).waitFor()
  assert.equal(await page.locator('.matchRecord button').count(), 1)
  const opener = button('Result')
  if (touch) await press(opener)
  else await opener.press('Enter')
  const expired = page.getByRole('dialog', { name: 'Match result' })
  await checkTotals(expired)
  if (touch && !feature) {
    await page.setViewportSize({ width: viewport.height, height: viewport.width })
    await checkTotals(expired)
    await page.setViewportSize(viewport)
  }
  assert.equal(await expired.locator('.statTabs, .creditTimeline, .resultActions').count(), 0)
  const spent = button('Credits spent')
  if (touch) await press(spent)
  else await spent.hover()
  const tip = expired.locator('[role=tooltip][style*="top"]')
  await tip.waitFor()
  await fits(tip)
  if (touch) await press(spent)
  else await page.keyboard.press('Escape')
  await tip.waitFor({ state: 'hidden' })
  if (touch) await press(button('Close'))
  else await page.keyboard.press('Escape')
  await expired.waitFor({ state: 'detached' })
  if (!touch) assert(await opener.evaluate(el => el === document.activeElement))
  assert.deepEqual(calls, [], 'Expired results use only the saved match summary')

  const lesson = await corp.send('solo', { side: 'corp', runId: 'lessons', level: 0 })
  await session(lesson).move(corp, 'concede')
  await page.goto(new URL('/match/' + lesson, server.url()).href)
  const totals = button('Totals')
  assert.equal(await totals.getAttribute('aria-expanded'), 'false')
  await press(totals)
  await result.locator('.statTotals').waitFor()
  assert.deepEqual(calls.splice(0), ['watch'])
  await press(totals)
  await result.locator('.statTotals').waitFor({ state: 'hidden' })
  await press(button('Economy'))
  await timeline.waitFor()
  assert.deepEqual(calls, ['stats'])
})
