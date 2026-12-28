import assert from 'node:assert/strict'
import { optOutOfReplaySharing, session } from '../server/testServer.ts'
import { reachable, responsive } from './responsive.mjs'

responsive('Rematch votes survive delayed replies and a repaired result', async ({
  server, open, press, choose, viewport, feature, t,
}) => {
  const corp = await server.peer('North'), runner = await server.peer('South')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  await optOutOfReplaySharing(server.db, corp, runner)
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  for (const peer of [corp, runner]) await peer.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const { watch, move, stamp } = session(match)
  await move(corp, 'keep')
  await move(runner, 'keep')
  await move(runner, 'concede')
  const result = stamp(await watch(runner))

  // The room, the unchanged-revision result and the receipt are independent
  // deliveries. Only hold the selected command's reply and seat update.
  const writes = []
  let held, repeatResult, rejectNext = false, watches = 0
  function hold() {
    held = { board: Promise.withResolvers(), receipt: Promise.withResolvers() }
    return held
  }
  const page = await open('/match/' + match, corp, undefined, p => p.routeWebSocket('**/*', socket => {
    const upstream = socket.connectToServer()
    socket.onMessage(raw => {
      const frame = JSON.parse(raw)
      if (frame.op === 'watch') watches++
      if (['rematch', 'swapRematch', 'dismissOffer', 'share'].includes(frame.op)) {
        writes.push(frame)
        if (rejectNext) {
          rejectNext = false
          return socket.send(JSON.stringify({ id: frame.id, error: 'Too many requests. Please wait.' }))
        }
        if (held) held.id = frame.id
      }
      upstream.send(raw)
    })
    upstream.onMessage(raw => {
      const frame = JSON.parse(raw)
      if (frame.value?.brief?.id === match)
        repeatResult = () => socket.send(JSON.stringify({ snapshot: frame.value }))
      if (held?.id && frame.id === held.id) return held.receipt.resolve(() => socket.send(raw))
      if (held?.id && frame.snapshot?.brief.id === match) return held.board.resolve(() => socket.send(raw))
      socket.send(raw)
    })
  }))
  const options = page.locator('.resultOffers')
  const busy = page.locator('.resultOffers[aria-busy=true]')
  const button = name => options.getByRole('button', { name, exact: true })
  const accept = button('Accept rematch')
  const share = button('Share my view')
  const decline = button('Decline')
  const settled = () => busy.waitFor({ state: 'hidden' })
  const release = async part => (await part.promise)()

  // A receipt alone cannot enable a second offer or an unrelated share.
  await reachable(button('Rematch'))
  await press(button('Rematch'))
  const swap = page.locator('.offerChoices button.runner')
  await reachable(swap)
  if (!feature && viewport.width === 382) {
    await page.setViewportSize({ width: 669, height: 867 })
    await reachable(swap)
    await page.setViewportSize(viewport)
  }
  const offer = hold()
  await choose(swap)
  await release(offer.receipt)
  // A duplicate of the initial watch changes object identity, not consent.
  // Allow a paint and passive effects before checking the gate.
  repeatResult()
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))))
  await busy.waitFor()
  assert(await button('Rematch').isDisabled())
  assert(await share.isDisabled())
  await release(offer.board)
  held = undefined
  const withdraw = button('Withdraw rematch')
  await reachable(withdraw)
  await press(withdraw)
  await button('Rematch').waitFor()
  await settled()

  // Both players can act while a tab misses the intervening broadcasts.
  // The votes are back where they started. Only a fresh server read can
  // settle the command, without resubmitting it or reopening a dialog.
  const beforeRead = watches
  await press(button('Rematch'))
  const missed = hold()
  await choose(swap)
  await missed.board.promise
  await runner.send('dismissOffer', { ...result, offer: 'swapRematch', by: 'corp' })
  await release(missed.receipt)
  await settled()
  held = undefined
  assert.equal(watches, beforeRead + 1)
  assert(await button('Rematch').isEnabled())

  await runner.send('rematch', { ...result, accept: false })
  await reachable(decline)
  const dismiss = hold()
  await choose(decline)
  await busy.waitFor()
  assert(await accept.isDisabled())
  await accept.evaluate(node => node.click())
  await release(dismiss.board)
  await button('Rematch').waitFor()
  assert(await button('Rematch').isDisabled())
  assert(await share.isDisabled())
  await release(dismiss.receipt)
  held = undefined
  await settled()
  await runner.send('rematch', { ...result, accept: false })
  await reachable(accept)

  // A refused request never produces a new board. It must unlock a retry.
  rejectNext = true
  await choose(accept)
  const notice = page.locator('button.error[role=alert]').filter({ hasText: 'Too many requests. Please wait.' })
  await press(notice)
  await settled()
  assert(await accept.isEnabled())

  // A translated result can lose a node while React is replacing the
  // incoming offer. Let the real DOM throw when the old parent removes it.
  const before = await page.locator('.table').elementHandle()
  await options.locator('.rematchStatus').evaluate(node => {
    const wrapper = document.createElement('font')
    wrapper.style.display = 'contents'
    node.replaceWith(wrapper)
    wrapper.append(node)
  })
  const agreement = hold()
  await press(accept)
  await busy.waitFor()
  for (const control of [accept, decline, share]) assert(await control.isDisabled())
  await accept.evaluate(node => { for (let i = 0; i < 15; i++) node.click() })
  await decline.evaluate(node => node.click())
  await release(agreement.board)
  await options.getByText('Rematch accepted · Rewind closed', { exact: true }).waitFor()
  assert.equal(await before.evaluate(node => node.isConnected), false)
  await busy.waitFor()
  assert(await share.isDisabled())
  await release(agreement.receipt)
  held = undefined
  const roomReady = page.locator('.mpReady.corp > button')
  await roomReady.waitFor()
  assert.equal(new URL(page.url()).hash, '#room=' + room)

  // Reopening the accepted result has no local vote to follow.
  await page.goBack()
  const back = button('Return to room')
  await reachable(back)

  // Sharing is separate consent, even after agreeing to play again.
  // Keep the result open and never grant the other seat's replay view.
  await press(share)
  const grant = hold()
  await choose(page.locator('.offerChoices button.primary'))
  await release(grant.receipt)
  await busy.waitFor()
  assert(await back.isDisabled())
  await release(grant.board)
  held = undefined
  await settled()
  await options.getByText('Your view shared with opponent · Rewind closed', { exact: true }).waitFor()
  const other = await watch(runner)
  assert.equal(other.brief.grantedView, 'corp')
  assert(!other.brief.shared)
  await choose(back)
  await roomReady.waitFor()
  assert.deepEqual(writes.map(w => [w.op, w.accept, w.offer, w.by]), [
    ['swapRematch', false, undefined, undefined],
    ['dismissOffer', undefined, 'swapRematch', 'corp'],
    ['swapRematch', false, undefined, undefined],
    ['dismissOffer', undefined, 'rematch', 'runner'],
    ['rematch', true, undefined, undefined],
    ['rematch', true, undefined, undefined],
    ['share', false, undefined, undefined],
  ])
  assert.equal(writes.at(-1).grant, true)
  assert.notEqual(writes.at(-2).id, writes.at(-3).id)
  for (const { match, branch, revision } of writes) assert.deepEqual({ match, branch, revision }, result)
})
