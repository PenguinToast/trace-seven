import assert from 'node:assert/strict'
import { session } from '../server/testServer.ts'
import { reachable, responsive } from './responsive.mjs'

function signal(name) {
  const { promise, resolve, reject } = Promise.withResolvers()
  return {
    resolve,
    wait() {
      const timer = setTimeout(() => reject(Error('Missing ' + name + ' during restart')), 8000)
      return promise.finally(() => clearTimeout(timer))
    },
  }
}

// Keep the real account, command processing and saved receipts. Only the
// restart notice, close and timing of deliveries come from the test.
async function handoffs(page, t) {
  const arrivals = []
  let unexpected = 0
  t.after(() => assert.equal(unexpected, 0, 'Unexpected reconnect or page reload'))
  await page.routeWebSocket('**/*', socket => {
    const client = arrivals.shift()
    if (!client) {
      unexpected++
      return socket.close({ code: 1008 })
    }
    const server = socket.connectToServer()
    const requests = new Map()
    const held = []
    client.release = pause => {
      client.pause = pause
      for (const send of held.splice(0)) send()
    }
    client.notice = async () => {
      socket.send(JSON.stringify({ restart: true }))
      assert.deepEqual(await client.ack.wait(), { restartAck: true })
    }
    client.stop = async () => {
      server.onClose(() => {})
      await socket.close({ code: client.acks ? 1001 : 1012, reason: 'Server restarting' })
      await server.close()
    }
    socket.onMessage(raw => {
      const frame = JSON.parse(raw)
      if (frame.restartAck) {
        client.acks++
        client.ack.resolve(frame)
        return
      }
      if (frame.id) requests.set(frame.id, frame.op)
      if (frame.op === 'move') {
        client.moves.push(raw)
        if (!client.watched) client.early = true
      }
      if (frame.watch && (frame.op === 'followLobby' || frame.op === 'followSpectators')) client.follow.resolve(frame)
      if (frame.op === 'lobbyChat' || frame.op === 'spectatorChat') {
        client.messages.push(frame.text)
        client.message = frame
      }
      server.send(raw)
    })
    server.onMessage(raw => {
      const frame = JSON.parse(raw)
      const op = requests.get(frame.id)
      requests.delete(frame.id)
      if (frame.hello) {
        frame.handoff = client.handoff || undefined
        raw = JSON.stringify(frame)
        client.hello.resolve(frame.connectionId)
      }
      if (op === 'watch') client.watch.resolve(frame.value?.brief?.revision)
      if (op === 'move') client.receipt.resolve(frame)
      if (op === 'lobbyChat' || op === 'spectatorChat') client.sent.resolve(frame)
      if (op === 'followLobby' || op === 'followSpectators') client.followed.resolve(frame)
      if (frame.lobbyChat) client.chat.resolve()
      if (frame.spectatorRoom?.lines) client.spectators.resolve(frame.spectatorRoom.id)
      const send = () => {
        if (op === 'watch') client.watched = true
        socket.send(raw)
      }
      if (held.length || client.pause === 'hello' && frame.hello ||
          client.pause === 'watch' && op === 'watch' ||
          client.pause === 'follow' && (op === 'followLobby' || op === 'followSpectators') ||
          client.pause === 'move' && (op === 'move' || frame.snapshot)) held.push(send)
      else send()
    })
  })
  return (pause, handoff = true) => {
    const client = {
      pause, handoff, moves: [], messages: [], acks: 0,
      ack: signal('restartAck'), hello: signal('hello'), watch: signal('watch reply'),
      receipt: signal('move receipt'), chat: signal('lobby chat'),
      follow: signal('chat subscription'), followed: signal('chat subscription reply'),
      sent: signal('chat receipt'), spectators: signal('spectator feed'),
    }
    arrivals.push(client)
    return client
  }
}

// Exercise Send while the replacement socket is still unauthenticated.
// The server permits chatting only after following on that very socket.
async function queuedChat(page, next, current, choose, text, room) {
  const draft = page.getByRole('textbox', { name: room ? 'Room message' : 'Lobby message' })
  const send = page.getByRole('button', { name: 'Send message', disabled: false })
  const previous = [...current.messages]
  await draft.fill(text)
  await current.notice()
  const resumed = next('hello')
  await current.stop()
  const connection = await resumed.hello.wait()
  await reachable(send)
  await choose(send)
  assert.deepEqual(current.messages, previous)
  assert.deepEqual(resumed.messages, [])
  resumed.release('follow')
  const follow = await resumed.follow.wait()
  assert.equal(follow.op, room ? 'followSpectators' : 'followLobby')
  assert.equal(follow.room, room)
  const reply = await resumed.followed.wait()
  assert.equal(reply.id, follow.id)
  assert(!reply.error, reply.error)
  assert.deepEqual(resumed.messages, [])
  resumed.release()
  if (room) assert.equal(await resumed.spectators.wait(), room)
  else await resumed.chat.wait()
  const sent = await resumed.sent.wait()
  assert(!sent.error, sent.error)
  assert.equal(sent.id, resumed.message.id)
  assert.equal(resumed.message.op, room ? 'spectatorChat' : 'lobbyChat')
  assert.equal(resumed.message.room, room)
  assert(connection && resumed.message.connectionId === connection)
  await page.locator('.mpMessage[data-mine=true] p').filter({ hasText: text }).waitFor()
  await page.locator('.mpChat input:placeholder-shown:visible').waitFor()
  assert.deepEqual(resumed.messages, [text])
  assert.equal(await page.locator('.error[role=alert], .sessionRetry, .mpChat [role=alert]').count(), 0)
}

responsive('An open table and lobby survive a rolling restart', async ({ server, open, press, choose, viewport, feature, t }) => {
  const corp = await server.peer('North'), runner = await server.peer('South')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  for (const peer of [corp, runner]) await peer.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const { watch, move, stamp } = session(match)
  await move(corp, 'keep')
  await move(runner, 'keep')
  const start = await watch(corp)
  const path = '/match/' + match
  const page = await open(path, corp)
  const credit = page.locator('button[data-kind=credit]:enabled')
  const at = n => page.locator('.table[data-revision="' + (start.brief.revision + n) + '"]').first().waitFor()
  await credit.waitFor()
  await page.addInitScript(hand => { if (location.protocol === 'http:') localStorage.actionHand = JSON.stringify(hand) },
    process.env.TEST_HAND ?? (viewport.width % 2 ? 'left' : 'right'))
  await page.addLocatorHandler(page.locator('dialog.tipLayer[open]'), dialog => dialog.press('Escape'))
  const next = await handoffs(page, t)
  const first = next()
  await page.reload()
  await at(0)
  await page.evaluate(() => {
    const table = document.querySelector('.table')
    window.interrupted = false
    new MutationObserver(() => {
      if (!table.isConnected || document.querySelector('.error[role=alert], .sessionRetry, .homeStart'))
        window.interrupted = true
    }).observe(document.body, { childList: true, subtree: true })
  })

  // The new transport is open but its greeting is delayed. The player
  // can still choose the action on the retained board.
  await first.notice()
  const second = next('hello')
  await first.stop()
  const connection = await second.hello.wait()
  await at(0)
  await reachable(credit)
  assert(await credit.isEnabled())
  await choose(credit)
  second.release('watch')
  assert.equal(await second.watch.wait(), start.brief.revision)
  assert.equal(first.moves.length + second.moves.length, 0)
  second.release()
  await at(1)
  const played = JSON.parse(second.moves[0])
  assert(played.id && connection && played.connectionId === connection)
  assert.equal(played.key, start.view.actions.find(a => a.kind === 'credit').key)
  for (const [field, value] of Object.entries(stamp(start))) assert.equal(played[field], value)
  assert.equal((await second.receipt.wait()).id, played.id)

  // The next move has reached the writer. Let the old socket finish
  // sending its board and receipt after the client acknowledges the drain.
  second.pause = 'move'
  second.receipt = signal('draining move receipt')
  await press(credit)
  const drained = await second.receipt.wait()
  assert.equal(drained.value, start.brief.revision + 2)
  assert.notEqual(drained.id, played.id)
  await second.notice()
  second.release()
  await at(2)
  const third = next(undefined, false)
  await second.stop()
  assert.equal(await third.watch.wait(), start.brief.revision + 2)
  await reachable(credit)

  // A pre-handoff server can close without a notice after committing but
  // before either frame arrives. Recover the same receipt, byte for byte.
  third.pause = 'move'
  await choose(credit)
  const saved = await third.receipt.wait()
  assert.notEqual(saved.id, drained.id)
  assert.equal(saved.value, start.brief.revision + 3)
  const fourth = next('watch')
  await third.stop()
  assert.equal(await fourth.watch.wait(), saved.value)
  assert.equal(fourth.moves.length, 0)
  fourth.release()
  await at(3)
  assert.deepEqual(await fourth.receipt.wait(), saved)
  assert.deepEqual(fourth.moves, third.moves)
  assert.deepEqual([first, second, third, fourth].map(c => c.moves.length), [0, 2, 1, 1])
  assert.deepEqual([first, second, third, fourth].map(c => c.acks), [1, 1, 0, 0])
  assert(![second, third, fourth].some(c => c.early))
  const after = await watch(corp)
  assert.equal(after.brief.revision, saved.value)
  assert.equal(after.view.corp.credits, start.view.corp.credits + 3)
  assert.equal(new URL(page.url()).pathname, path)
  assert.equal(await page.evaluate(() => window.interrupted), false)

  // A renewed lobby subscription must neither send nor discard a draft.
  const lobby = next()
  await page.goto(new URL('/multiplayer', server.url()).href)
  await lobby.chat.wait()
  const toggle = page.locator('.mpChatToggle')
  if (await toggle.isVisible()) await press(toggle)
  const draft = page.getByRole('textbox', { name: 'Lobby message' })
  const message = 'Ready?'
  await draft.fill(message)
  if (!feature && viewport.width === 382 && viewport.height === 580) {
    await page.setViewportSize({ width: 580, height: 382 })
    await reachable(draft)
    await page.setViewportSize(viewport)
  }
  // A different tab may have saved while this socket was away. The
  // replacement must reread the account even though online stayed true.
  const sync = signal('passive profile refresh')
  let refreshes = 0
  await page.route(/\/api\/account\?passive$/, async route => {
    if (++refreshes === 1) return route.fulfill({ status: 503, body: 'restarting' })
    await route.continue()
    sync.resolve()
  })
  await lobby.notice()
  const resumed = next()
  await lobby.stop()
  await resumed.chat.wait()
  await sync.wait()
  assert.equal(refreshes, 2)
  await reachable(draft)
  assert.equal(await draft.inputValue(), message)
  assert.deepEqual([...lobby.messages, ...resumed.messages], [])
  const send = page.getByRole('button', { name: 'Send message', disabled: false })
  await reachable(send)
  await choose(send)
  await page.locator('.mpMessage p').filter({ hasText: message }).waitFor()
  await page.locator('.mpChat input:placeholder-shown:visible').waitFor()
  assert.deepEqual(resumed.messages, [message])
  assert.equal(await page.locator('.error[role=alert], .sessionRetry').count(), 0)
  await queuedChat(page, next, resumed, choose, 'Next?')
  await page.close()
})

responsive('A waiting-room spectator can send during a rolling restart', async ({ server, open, press, choose, feature, t }) => {
  const host = await server.peer('Host'), viewer = await server.peer('Viewer')
  t.after(() => { host.ws.close(); viewer.ws.close() })
  const room = await host.send('room', { format: 'starter', side: 'corp', private: false, spectators: true })
  const page = await open('/multiplayer', viewer)
  const listing = page.locator('.mpRow.runner')
  await listing.waitFor()
  const next = await handoffs(page, t)
  const first = next()
  await page.reload()
  await first.chat.wait()
  await press(listing)
  const watch = page.getByRole('button', { name: 'Watch room' })
  // Playwright considers the home indicator strip part of the viewport.
  if (feature === 'safe') await watch.evaluate(node => node.scrollIntoView({ block: 'center' }))
  await reachable(watch)
  await press(watch)
  assert.equal(await first.spectators.wait(), room)
  await queuedChat(page, next, first, choose, 'Hello!', room)
  const result = await host.send('inspect', { room })
  assert(!result.seats.runner)
  assert.deepEqual(result.chat.map(line => [line.name, line.text]), [['Viewer', 'Hello!']])
  await page.close()
})

responsive('Live viewers renew only their own perspective on the replacement', async ({ server, open, t }) => {
  const corp = await server.peer('North'), runner = await server.peer('South')
  const viewer = await server.peer('Viewer'), admin = await server.peer('Operator')
  t.after(() => { for (const p of [corp, runner, viewer, admin]) p.ws.close() })
  await server.db.query("INSERT INTO admin_accounts SELECT owner FROM accounts WHERE username='Operator'")
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: false, spectators: true })
  await runner.send('join', { room, side: 'runner' })
  for (const p of [corp, runner]) await p.send('ready', { room, ready: true, spectators: true })
  const { match } = await corp.send('inspect', { room })
  const { watch, move } = session(match)
  await move(corp, 'keep')
  await move(runner, 'keep')
  for (const [user, path, mode] of [[viewer, '/#watch=', 'public'], [admin, '/admin#live=', 'omni']]) {
    const start = (await watch(corp)).brief.revision
    const page = await open(path + match, user)
    const board = n => page.locator(`.table[data-viewing=${mode}][data-revision="${n}"]`).first()
    await board(start).waitFor()
    const next = await handoffs(page, t)
    const first = next()
    await page.reload()
    await board(start).waitFor()
    await first.notice()
    const resumed = next('hello')
    await first.stop()
    await resumed.hello.wait()
    await move(corp, 'credit')
    assert(await board(start).isVisible())
    resumed.release()
    await board(start + 1).waitFor()
    assert.equal(await page.locator('.error[role=alert], .sessionRetry, .table:not([data-viewing])').count(), 0)
    await page.close()
  }
})
