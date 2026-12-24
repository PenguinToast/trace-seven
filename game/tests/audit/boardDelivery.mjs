import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { session } from '../server/testServer.ts'
import { reachable, responsive } from './responsive.mjs'

// A play reference on a title-only cause invalidates the whole board. Break
// only the delivered log and keep the original snapshot for a later refresh.
function unreadable(view) {
  delete view.log
  view.logMessages = [{ cause: { kind: 'card', id: 'manegarm_skunkworks', playEvent: 1 } }]
}

responsive('An unreadable board settles the watch and reports once per connection', async ({
  server, open, choose, press, viewport, feature,
}) => {
  const seat = await server.peer('Sample')
  const match = await seat.send('solo', { side: 'corp', level: 0, deck: decks['starter-corp'], enemy: 'starter-runner' })
  const path = '/match/' + match
  const page = await open(path, seat)
  const board = page.locator('.table').first()
  await board.waitFor()
  const { watch, stamp } = session(match)
  const before = await watch(seat)
  const key = before.view.actions.find(a => a.kind === 'keep').key
  const sent = []
  let socket, held, corruptWatch = false
  await page.routeWebSocket('**/*', ws => {
    const backend = ws.connectToServer()
    socket = ws
    ws.onMessage(raw => {
      const frame = JSON.parse(raw)
      if (frame.op === 'boardDecodeFailure' || frame.op === 'move') sent.push(frame)
      backend.send(raw)
    })
    backend.onMessage(raw => {
      const frame = JSON.parse(raw)
      if (corruptWatch && frame.value?.brief?.id === match && frame.value.view) {
        unreadable(frame.value.view)
        ws.send(JSON.stringify(frame))
      } else if (frame.snapshot?.brief?.id === match && frame.snapshot.brief.revision > before.brief.revision) {
        if (held) return
        held = raw
        unreadable(frame.snapshot.view)
        ws.send(JSON.stringify(frame))
        ws.send(JSON.stringify(frame))
      } else ws.send(raw)
    })
  })
  await page.addLocatorHandler(page.locator('dialog.tipLayer[open]'), dialog => dialog.press('Escape'))
  await page.addInitScript(hand => { localStorage.actionHand = JSON.stringify(hand) }, process.env.TEST_HAND ?? 'right')
  await page.reload()
  await board.waitFor()
  await seat.send('move', { ...stamp(before), key })
  const error = page.getByRole('alert').filter({ hasText: 'Could not display the latest board' }).first()
  await error.waitFor()
  await reachable(error)
  assert.equal(Number(await board.getAttribute('data-revision')), before.brief.revision)
  assert.equal(sent.length, 1)
  assert.deepEqual(Object.keys(sent[0]).sort(), ['connectionId', 'id', 'match', 'op', 'revision'])
  assert.equal(sent[0].op, 'boardDecodeFailure')
  assert.equal(sent[0].match, match)
  assert.equal(sent[0].revision, JSON.parse(held).snapshot.brief.revision)
  if (!feature && viewport.width === 382 && viewport.height === 580) {
    for (const [width, height] of [[669, 867], [382, 580]]) {
      await page.setViewportSize({ width, height })
      await reachable(error)
    }
  }
  await choose(error)
  await error.waitFor({ state: 'hidden' })
  socket.send(held)
  await page.locator('.table[data-revision="' + sent[0].revision + '"]').first().waitFor()
  assert.equal(sent.length, 1)

  // A malformed watch reply must release navigation. The opponent may
  // advance the game while the player is away from the table.
  corruptWatch = true
  await page.reload()
  await error.waitFor()
  await page.locator('.homeStart .primary').waitFor()
  await reachable(error)
  await press(error)
  assert.equal(sent.length, 2)
  assert.equal(sent[1].op, 'boardDecodeFailure')
  assert.equal(sent[1].match, match)
  corruptWatch = false
  await page.goto(new URL(path, server.url()).href)
  await board.waitFor()
  assert.ok(Number(await board.getAttribute('data-revision')) >= sent[0].revision)
  assert.equal(sent.length, 2)
})
