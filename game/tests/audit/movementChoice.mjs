import assert from 'node:assert/strict'
import { library } from '../../lists.ts'
import { blank } from '../../puzzles/starters.ts'
import { matchStore } from '../../server/matchStore.ts'
import { peerSeat, session } from '../server/testServer.ts'
import { responsive } from './responsive.mjs'

const button = (page, name) => page.getByRole('button', { name, exact: true })
const step = (page, state) => page.locator('.task[data-movement-choice="' + state + '"]')
const action = (page, kind) => page.locator('.task [data-kind="' + kind + '"]')

async function reachable(el) {
  await el.scrollIntoViewIfNeeded()
  assert(await el.evaluate(node => {
    const r = node.getBoundingClientRect()
    const root = document.documentElement
    const safe = k => parseFloat(getComputedStyle(root).getPropertyValue('--safe-' + k)) || 0
    const panes = window.viewport?.segments ?? [{ left: 0, top: 0, right: innerWidth, bottom: innerHeight }]
    return root.scrollWidth <= innerWidth + 1 && node.scrollWidth <= node.clientWidth + 1 &&
      panes.some(p => r.left >= p.left + safe('left') - 1 && r.right <= p.right - safe('right') + 1 &&
        r.top >= p.top + safe('top') - 1 && r.bottom <= p.bottom - safe('bottom') + 1)
  }), await el.innerText())
}

responsive('Runner movement choices', async ({ server, open, press, touch, viewport, feature, mixedPrimary, t }) => {
  const corp = await server.peer('Lex'), runner = await server.peer('Kai')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  const seat = (peer, deck, extra) => ({
    ...peerSeat(peer.token), deck: { ...deck, format: 'open', cards: { ...deck.cards, ...extra } },
  })
  const store = matchStore(server.db)
  const room = await corp.send('room', { side: 'corp', format: 'open', private: true })
  await runner.send('join', { room, side: 'runner' })
  const { id } = await store.create({
    corp: seat(corp, library.built, { charlotte_cacador: 1 }),
    runner: seat(runner, library['adv-shaper'], { rising_tide: 1, trickster_taka: 1, the_twinning: 1 }),
  }, 'Open R&D', { room, seed: 'combine', setup: {
    runner: { hand: ['rising_tide', 'sure_gamble', 'jailbreak', 'overclock', 'creative_commission'], credits: 1 },
    rig: ['unity', 'carmen', 'trickster_taka', 'the_twinning'], servers: [{ id: 'remote1', root: ['charlotte_cacador'] }],
  } })
  await store.saveRoom({ ...await store.get('rooms', room), match: id })
  const { watch, move } = session(id)
  await move(corp, 'keep')
  await move(runner, 'keep')
  for (const kind of ['rez', 'advance', 'credit', 'credit', 'end-turn', 'select']) await move(corp, kind)
  await move(corp, 'stop/movement/always')
  const [r, c] = await Promise.all([runner, corp].map(peer => open('/match/' + id, peer)))
  const run = async () => {
    const a = (await watch(runner)).view.actions.find(a => a.kind === 'run' && a.server === 'rd')
    await press(r.locator('[data-action="' + a.key + '"]:visible').first())
    await step(r, 'open').waitFor()
  }
  await run()
  await press(r.locator('.movementHeading'))
  const help = r.locator('.movementHeading + .statTip:popover-open[style*="top"]')
  await reachable(help)
  assert.match(await help.innerText(), /private until the Corp passes/)
  await r.keyboard.press('Escape')
  const abilities = r.locator('.movementAbilities')
  const toggle = abilities.locator('button[aria-expanded]')
  await press(toggle)
  const plays = abilities.locator('[data-action]')
  assert.equal(await plays.count(), 3)
  for (const play of await plays.all()) await reachable(play)
  await press(toggle)
  await reachable(action(r, 'continue'))
  await reachable(action(r, 'jack-out'))
  // A plain Corp pass resolves Jack out without asking the Runner again.
  await press(action(r, 'jack-out'))
  const pending = step(r, 'queued').locator('.movementNotice')
  await reachable(pending)
  assert.match(await pending.innerText(), /jacking out/i)
  assert.equal((await watch(corp)).view.movementChoice, undefined)
  await press(action(c, 'continue'))
  await pending.waitFor({ state: 'hidden' })
  assert.equal((await watch(runner)).view.run, undefined)

  await run()
  if (mixedPrimary) {
    const { x, y, width, height } = await action(r, 'continue').boundingBox()
    const cdp = await r.context().newCDPSession(r)
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: x + width / 2, y: y + height / 2 }] })
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  } else if (touch) await press(action(r, 'continue'))
  else await action(r, 'continue').press('Enter')
  await reachable(pending)
  assert.match(await pending.innerText(), /approaching R&D/i)
  assert.equal((await watch(corp)).view.movementChoice, undefined)
  assert.equal(await c.locator('.movementNotice').count(), 0)
  await r.reload()
  await reachable(pending)
  const use = (await watch(corp)).view.actions.find(a => a.id === 'charlotte_cacador')
  await press(c.locator('.face[data-uid="' + use.card + '"]').first())
  await press(c.locator('[data-action="' + use.key + '"]:visible').last())
  const interrupted = step(r, 'interrupted').locator('.movementNotice')
  await reachable(interrupted)
  assert.match(await interrupted.innerText(), /Charlotte Caçador/)
  assert.doesNotMatch(await interrupted.innerText(), /choose again/i)
  await press(action(c, 'continue'))
  await reachable(action(r, 'jack-out'))
  await reachable(interrupted)
  assert.match(await interrupted.innerText(), /choose again/i)
  if (touch && !feature) {
    await r.setViewportSize({ width: viewport.height, height: viewport.width })
    await reachable(interrupted)
    await r.setViewportSize(viewport)
  }
  await press(action(r, 'jack-out'))
  await interrupted.waitFor({ state: 'hidden' })
  assert.equal((await watch(runner)).view.run, undefined)

  // The existing shortcut still skips the *later* approach window.
  await run()
  await press(r.locator('.passOnApproach'))
  await reachable(pending)
  await press(action(c, 'continue'))
  await r.locator('[data-access]').first().waitFor()
  assert.equal((await watch(runner)).view.phase, 'access')

  // A Runner can spend a hosted credit before approaching an unprotected
  // server even though the breaker's temporary strength won't help.
  const puzzle = {
    ...blank('runner', s => s), clicks: 1, title: 'Second access',
    runner: { identity: 'arissana_rocha_nahu_street_artist', credits: 1, hand: ['rising_tide'] },
    corp: { identity: library.built.identity, credits: 0, deck: ['hedge_fund', 'offworld_office'] },
    rig: [{ id: 'trickster_taka', counters: { credit: 1 } }, 'the_twinning'],
  }
  const draft = await runner.send('savePuzzleDraft', { puzzle })
  const page = r
  await page.goto(new URL('/puzzles/edit/' + draft.id, server.url()).href)
  await press(button(page, 'Record solution'))
  await press(button(page, 'Run R&D').first())
  const ability = step(page, 'open').locator('.movementAbilities button')
  await reachable(ability)
  await press(ability)
  await press(page.locator('[data-action]:visible').filter({ hasText: 'Rising Tide' }).first())
  await reachable(ability)
  await press(ability)
  await press(action(page, 'continue'))
  await press(button(page, 'Spend 1 · +1 access'))
  await press(page.locator('[data-access=leave]'))
  await press(page.locator('[data-access=steal]'))
  await button(page, 'Publish puzzle').waitFor()
})
