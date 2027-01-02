import assert from 'node:assert/strict'
import { gameTips } from '../../gameTips.ts'
import { button, card, choiceMatch } from './choiceMatch.mjs'
import { responsive } from './responsive.mjs'

const revision = page => page.locator('.table').getAttribute('data-revision').then(Number)
const updated = (page, expected) => page.waitForFunction(n =>
  Number(document.querySelector('.table')?.dataset.revision) === n, expected)

// Hold the first move until all inputs have landed. Even a fast local server
// must see only one request for the current decision.
async function burst(control, touch, inputs, moves = inputs) {
  const page = control.page()
  await control.waitFor()
  const rev = await revision(page)
  await page.evaluate(() => {
    const send = WebSocket.prototype.send
    const pending = []
    WebSocket.prototype.send = function (message) {
      if (JSON.parse(message).op === 'move') pending.push(() => send.call(this, message))
      else send.call(this, message)
    }
    window.releaseMove = () => {
      WebSocket.prototype.send = send
      pending[0]?.()
      return pending.length
    }
  })
  if (touch) {
    await control.tap()
    const { x, y, width, height } = await control.boundingBox()
    for (let i = 1; i < inputs; i++) await page.touchscreen.tap(x + width / 2, y + height / 2)
  } else await control.click({ clickCount: inputs })
  assert.equal(await page.evaluate(() => window.releaseMove()), 1)
  await updated(page, rev + moves)
}

responsive('Repeated board actions', async ({ server, open, touch, choose, t }) => {
  const { corp, runner, id, view, move } = await choiceMatch(server, t, 'rapid', {
    corp: { credits: 12, readyIce: 'hq', hand: ['seamless_launch'] }, runner: { credits: 8 },
    servers: [{ id: 'hq', ice: ['palisade'] }, { id: 'remote1', root: ['regolith_mining_license'] },
      { id: 'remote2', root: ['witch_hunt'] }],
    rig: ['coalescence'], rigPower: { coalescence: 2 },
  })
  await server.db.query('UPDATE accounts SET profile=$1 WHERE username IN ($2, $3)',
    [JSON.stringify({ seenTips: Object.keys(gameTips) }), corp.token, runner.token])
  await move(corp, 'continue')
  await move(corp, 'rez')
  const c = await open('/match/' + id, corp)
  await c.emulateMedia({ reducedMotion: 'no-preference' })
  await burst(card(c, 'Regolith'), touch, 3)
  assert.equal((await view(corp)).corp.credits, 19)
  const rev = await revision(c)
  await choose(button(c, 'Undo'))
  await updated(c, rev + 1)
  assert.equal((await view(corp)).corp.credits, 16)
  await move(corp, 'undo')
  await move(corp, 'undo')

  // Leave two advances to go. A third press must not score the agenda.
  await move(corp, (await view(corp)).actions.find(a => a.id === 'seamless_launch').key)
  await move(corp, (await view(corp)).actions.find(a => a.id === 'witch_hunt').key)
  await updated(c, rev + 5)
  await burst(card(c, 'Witch Hunt'), touch, 3, 2)
  assert((await view(corp)).actions.some(a => a.kind === 'score'))
  await c.close()
  await move(corp, 'score')
  await move(corp, 'end-turn')

  const r = await open('/match/' + id, runner)
  await r.emulateMedia({ reducedMotion: 'no-preference' })
  await burst(r.locator('.basicCell[data-kind="remove-tag"]'), touch, 4, 3)
  const { runner: seat } = await view(runner)
  assert.deepEqual([seat.tags, seat.clicks, seat.credits, seat.hand.length], [0, 1, 2, 5])
  await burst(card(r, 'Coalescence'), touch, 3, 2)
  assert.equal((await view(runner)).runner.credits, 6)

  // The same counter ability works in the encounter panel with zero clicks.
  const before = await revision(r)
  await move(runner, 'undo')
  await move(runner, 'undo')
  await move(runner, (await view(runner)).actions.find(a => a.kind === 'run' && a.server === 'hq').key)
  await updated(r, before + 3)
  // On short phones the encounter button can land under the previous
  // rig tap. Start a separate gesture after the spill guard expires.
  await r.waitForTimeout(500)
  await burst(r.locator('.runAbility'), touch, 3, 2)
  const end = await view(runner)
  assert.deepEqual([end.window, end.runner.clicks, end.runner.credits, end.rig[0].counters.power],
    ['encounter-ice', 0, 6, 0])
})
