import assert from 'node:assert/strict'
import { reachable, responsive } from './responsive.mjs'
import { action, button, card, choiceMatch, notice, step } from './choiceMatch.mjs'

const destination = (page, id) => page.locator('[data-site=' + id + '].reachable :is(.sitename[data-action], .siteRun)')

responsive('Turn choices', async ({ server, open, press, choose, touch, viewport, feature, t }) => {
  const { id, corp, runner, view, move } = await choiceMatch(server, t, 'turns', {
    corp: { credits: 10, hand: ['palisade'] },
    runner: { credits: 5 },
    servers: [
      { id: 'rd', ice: ['palisade'] },
      { id: 'remote1', root: ['isaac_liberdade'] },
      { id: 'remote2', root: ['clearinghouse'] },
      { id: 'remote3', root: ['nico_campaign'] },
    ],
    rig: ['tsakhia_bankhar_gantulga', 'supercorridor', 'rising_tide', 'underdome_irregulars'],
  })
  await move(corp, 'continue')
  await move(corp, 'advance')
  await move(corp, (await view(corp)).actions.find(a => a.id === 'palisade' && a.server === 'hq').key)
  await move(corp, 'credit')
  await move(corp, 'stop/start-window/always')
  await move(runner, 'stop/end-window/always')
  await move(corp, 'end-turn')
  const [r, c] = await Promise.all([runner, corp].map(peer => open('/match/' + id, peer)))
  async function boost() {
    await press(card(r, 'Rising Tide'))
    await reachable(action(r, 'ability'))
    await press(action(r, 'ability'))
    await action(r, 'ability').waitFor({ state: 'hidden' })
  }

  // A server can be both a destination and home to a legal paid play.
  // Inspect its card without moving the upgrade or rezzing anything.
  await press(card(c, 'Isaac Liberdade'))
  await reachable(step(c, 'open').locator('.boardCue'))
  await press(card(c, 'Clearinghouse'))
  await reachable(action(c, 'rez'))
  await press(button(c.locator('.task'), 'Back'))
  await press(destination(c, 'rd'))
  await reachable(notice(c, 'queued'))
  assert.equal((await view(runner)).earlyChoice, undefined)
  await boost()
  await reachable(notice(c, 'interrupted'))
  await press(action(r, 'continue'))
  await reachable(step(c, 'interrupted').locator('.boardCue'))
  assert.match(await notice(c, 'interrupted').innerText(), /Rising Tide/)
  // Avoid the double-tap guard when selecting the same server twice
  // and then a card directly beside the server label.
  if (touch) await c.waitForTimeout(500)
  await press(destination(c, 'rd'))
  if (touch) await c.waitForTimeout(500)
  await press(c.locator('[data-site=rd] .face.available').first())
  await step(r, 'open').waitFor()
  const rd = (await view(corp)).servers.find(s => s.id === 'rd')
  assert.equal(rd.root[0].id, 'isaac_liberdade')
  assert.equal(rd.ice[0].counters.advancement, 1)
  await move(runner, 'stop/end-window/smart')

  // Change the server after a rez interrupts Bankhar. The first target
  // must not replace the subroutine on R&D later this turn.
  await press(destination(r, 'rd'))
  await reachable(notice(r, 'queued'))
  assert.equal((await view(corp)).earlyChoice, undefined)
  await press(card(c, 'Clearinghouse'))
  await reachable(notice(r, 'interrupted'))
  await press(action(c, 'continue'))
  await reachable(step(r, 'interrupted').locator('.boardCue'))
  await reachable(action(r, 'choice'))
  assert.match(await notice(r, 'interrupted').innerText(), /Clearinghouse/)
  if (touch && !feature) {
    await r.setViewportSize({ width: viewport.height, height: viewport.width })
    await reachable(notice(r, 'interrupted'))
    await r.setViewportSize(viewport)
  }
  await press(destination(r, 'hq'))
  await r.locator('.basicActions [data-action]').first().waitFor()
  await move(corp, 'stop/start-window/smart')
  for (let i = 0; i < 3; i++) await move(runner, 'credit')
  await move(runner, (await view(runner)).actions.find(a => a.kind === 'run' && a.server === 'rd').key)
  await move(corp, 'rez')
  await move(runner, 'continue')

  // Pay for a boost alongside the last-click reward to equalize the
  // credit pools. Draw first, discard to six, then accept the bonus.
  const draw = button(step(r, 'open'), 'Draw 2 cards')
  await reachable(draw)
  await reachable(button(step(r, 'open'), 'Remove 1 tag'))
  await boost()
  await press(button(r, 'Timing'))
  await reachable(button(r.locator('dialog[open]'), 'Pass priority'))
  await r.keyboard.press('Escape')
  await reachable(draw)
  await choose(draw)
  await r.locator('.discardHand').waitFor()
  assert.equal((await view(runner)).runner.hand.length, 7)
  await move(runner, 'select')
  await reachable(step(r, 'open').locator('.pickContext'))
  assert.equal((await view(runner)).earlyChoice.id, 'supercorridor')
  const yes = page => action(page, 'choice').first()
  if (touch) await r.waitForTimeout(500)
  await press(yes(r))
  await step(c, 'open').waitFor()
  assert.equal((await view(runner)).runner.credits, 8)

  // Passing without answering leaves the real question available at
  // turn start. Damage and the mandatory draw each happen only once.
  await press(button(c, 'Timing'))
  const pass = button(c.locator('dialog[open]'), 'Keep my pass')
  await reachable(pass)
  await press(pass)
  await step(c, 'open').waitFor({ state: 'hidden' })
  assert.equal((await view(corp)).earlyChoice, undefined)
  await press(yes(c))
  await c.locator('.basicActions [data-action]').first().waitFor()
  assert.equal((await view(corp)).corp.hand.length, 6)
  assert.equal((await view(runner)).runner.hand.length, 5)
})
