import assert from 'node:assert/strict'
import { session } from '../server/testServer.ts'
import { reachable, responsive } from './responsive.mjs'

// Let the browser enforce parentage when React removes the old node.
// Leave native DOM methods, the game socket and its signed offers intact.
function wrap(node) {
  const wrapper = node.ownerSVGElement
    ? document.createElementNS(node.namespaceURI, 'g')
    : document.createElement('font')
  wrapper.style.display = 'contents'
  node.replaceWith(wrapper)
  wrapper.append(node)
}

responsive('Translated Rewind help switches to Undo without rebuilding the board', async ({ server, open, choose, t }) => {
  const peer = await server.peer('Student')
  t.after(() => peer.ws.close())
  const match = await peer.send('solo', {
    runId: 'lessons', lesson: 'corpIntro', side: 'corp', level: 0, opponentSteps: true,
  })
  // The test server takes the opponent's turn after just 20 ms. Inspect
  // the first decision before that later board replaces Undo with Rewind.
  const page = await open('/match/' + match, peer, undefined, p => p.routeWebSocket('**/*', socket => {
    const upstream = socket.connectToServer()
    upstream.onMessage(raw => {
      if (JSON.parse(raw).snapshot?.brief.revision > 1) return
      socket.send(raw)
    })
  }))
  const table = await page.locator('.table').elementHandle()
  const tool = page.locator('.historyTools button').first()
  const help = page.locator('.historyTools .statTip').first().locator(':scope > span')
  assert.equal(await tool.getAttribute('aria-label'), 'Rewind')
  const id = await help.getAttribute('id')
  // Translation can replace text in a popover that has never opened.
  const text = await help.evaluateHandle(el => el.firstChild)
  await text.evaluate(wrap)
  await choose(page.locator('button[data-kind=keep]'))
  await page.locator('.historyTools button[aria-label=Undo]').waitFor()
  assert(await table.evaluate(el => el.isConnected))
  assert.equal(await help.getAttribute('id'), id)
  assert.equal(await help.textContent(), 'Undo your last decision immediately')
})

responsive('Board repairs keep the latest decision and pending moves', async ({ server, open, choose, press, t }) => {
  const corp = await server.peer('North'), runner = await server.peer('South')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  for (const peer of [corp, runner]) await peer.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const { watch, move } = session(match)
  await move(corp, 'stop/start-window/always')
  await move(corp, 'keep')
  await move(runner, 'keep')
  const start = await watch(corp)
  const rev = start.brief.revision

  // Deliver live boards immediately but hold the first two receipts. Let
  // both credit presses land before the server receives the first one.
  const reports = [], moves = []
  const receipts = [Promise.withResolvers(), Promise.withResolvers()]
  const creditSent = Promise.withResolvers()
  let connections = 0
  const page = await open('/match/' + match, corp, undefined, p => p.routeWebSocket('**/*', socket => {
    connections++
    const upstream = socket.connectToServer()
    socket.onMessage(raw => {
      const frame = JSON.parse(raw)
      if (frame.browserError) return reports.push(frame.browserError.source)
      if (frame.op === 'move' && moves.push(frame) === 2)
        return creditSent.resolve(() => upstream.send(raw))
      upstream.send(raw)
    })
    upstream.onMessage(raw => {
      const frame = JSON.parse(raw)
      const held = receipts[moves.findIndex(m => m.id === frame.id)]
      if (held) return held.resolve(() => socket.send(raw))
      if (frame.hello) frame.browserErrors = true
      socket.send(JSON.stringify(frame))
    })
  }))
  await page.addLocatorHandler(page.locator('dialog.tipLayer[open]'), dialog => dialog.press('Escape'))
  const at = n => page.locator('.table[data-phase=action][data-revision="' + (rev + n) + '"]')
  const pass = page.locator('button[data-kind=continue]')
  await reachable(pass)
  await page.locator('.decisionSlot > .task').evaluate(wrap)
  const before = performance.now()
  await choose(pass)
  const credit = at(1).locator('.basicCell[data-kind=credit]')
  await reachable(credit)
  assert.deepEqual(reports, ['react'])
  assert.equal(moves.length, 1)
  assert.equal(moves[0].key, start.view.actions.find(a => a.kind === 'continue').key)
  const releasePass = await receipts[0].promise
  releasePass()

  // The third click loses its clock hands when spent. A second repair in
  // five seconds needs a manual retry. Neither repair may clear the queue.
  await at(1).locator('.task .clickCount .clickSlot:nth-child(3) svg > path:nth-child(2)').evaluate(wrap)
  await press(credit)
  await press(credit)
  const sendCredit = await creditSent.promise
  sendCredit()
  const retry = page.locator('main.onlineGate button')
  await retry.or(at(2)).waitFor()
  if (await retry.isVisible()) {
    await reachable(retry)
    await press(retry)
  } else assert(performance.now() - before >= 5000, 'Repeated damage bypassed Retry')
  await at(2).waitFor()
  const releaseCredit = await receipts[1].promise
  assert(await at(2).locator('.basicCell[data-kind=draw]').isDisabled())
  assert.equal(moves.length, 2)
  const next = await watch(corp)
  releaseCredit()
  await at(3).locator('.basicCell[data-kind=draw]:enabled').waitFor()
  assert.deepEqual(moves.map(m => m.revision), [rev, rev + 1, rev + 2])
  assert.equal(moves[2].key, next.view.actions.find(a => a.kind === 'credit').key)
  const end = await watch(corp)
  assert.equal(end.brief.revision, rev + 3)
  assert.equal(end.view.corp.credits, start.view.corp.credits + 2)
  assert.equal(connections, 1)
})
