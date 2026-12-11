import assert from 'node:assert/strict'
import { library } from '../../lists.ts'
import { blank } from '../../puzzles/starters.ts'
import { reachable, responsive } from './responsive.mjs'
import { button, choiceMatch, action } from './choiceMatch.mjs'

const step = (page, state) => page.locator('.task[data-movement-choice="' + state + '"]')

responsive('Runner movement choices', async ({ server, open, press, choose, touch, viewport, feature, t }) => {
  const { id, corp, runner, view, move } = await choiceMatch(server, t, 'combine', {
    runner: { hand: ['rising_tide', 'sure_gamble', 'jailbreak', 'overclock', 'creative_commission'], credits: 3 },
    rig: ['unity', 'hyperbaric'], servers: [{ id: 'remote1', root: ['charlotte_cacador'] }],
  }, library['adv-shaper'])
  for (const kind of ['rez', 'advance', 'credit', 'credit', 'end-turn', 'select']) await move(corp, kind)
  await move(corp, 'stop/movement/always')
  const [r, c] = await Promise.all([runner, corp].map(peer => open('/match/' + id, peer)))
  const run = async () => {
    const a = (await view(runner)).actions.find(a => a.kind === 'run' && a.server === 'rd')
    await press(r.locator('[data-action="' + a.key + '"]:visible').first())
    await step(r, 'open').waitFor()
  }
  await run()
  await press(r.locator('.movementHeading'))
  const help = r.locator('.movementHeading + .statTip:popover-open[style*="top"]')
  await reachable(help)
  assert.match(await help.innerText(), /identity button or a highlighted card/)
  assert.match(await help.innerText(), /private until the Corp passes/)
  await r.keyboard.press('Escape')
  // Abilities stay on the board even with several legal plays. Inspecting
  // one and backing out must leave both movement choices available.
  assert.equal(await r.getByRole('group', { name: 'Paid abilities' }).count(), 0)
  assert.equal(await action(r, 'ability').count(), 0)
  const identity = r.locator('.identityAbility:enabled')
  const program = name => r.locator('.face.available[aria-label*="' + name + '"]')
  await reachable(identity)
  await press(program('Unity'))
  await reachable(action(r, 'ability'))
  await press(button(r.locator('.task'), 'Back'))
  await press(program('Hyperbaric'))
  await program('Hyperbaric').waitFor({ state: 'hidden' })
  assert.equal((await view(runner)).rig.find(p => p.id === 'hyperbaric').counters.power, 1)
  await reachable(action(r, 'continue'))
  await reachable(action(r, 'jack-out'))
  // A plain Corp pass resolves Jack out without asking the Runner again.
  await press(action(r, 'jack-out'))
  const pending = step(r, 'queued').locator('.movementNotice')
  await reachable(pending)
  assert.match(await pending.innerText(), /jacking out/i)
  assert.equal((await view(corp)).movementChoice, undefined)
  await press(action(c, 'continue'))
  await pending.waitFor({ state: 'hidden' })
  assert.equal((await view(runner)).run, undefined)

  await run()
  await choose(action(r, 'continue'))
  await reachable(pending)
  assert.match(await pending.innerText(), /approaching R&D/i)
  assert.equal((await view(corp)).movementChoice, undefined)
  assert.equal(await c.locator('.movementNotice').count(), 0)
  await r.evaluate(() => { localStorage.quickPlay = 'false' })
  await r.reload()
  await reachable(pending)
  const use = (await view(corp)).actions.find(a => a.id === 'charlotte_cacador')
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
  // Without one-click play the identity opens its review. Canceling that
  // review must return to the same interruption and keep the choice open.
  await press(identity)
  await reachable(action(r, 'ability'))
  await press(button(r.locator('.task'), 'Back'))
  await reachable(interrupted)
  await press(action(r, 'jack-out'))
  await interrupted.waitFor({ state: 'hidden' })
  assert.equal((await view(runner)).run, undefined)

  // The existing shortcut still skips the *later* approach window.
  await run()
  await press(r.locator('.passOnApproach'))
  await reachable(pending)
  await press(action(c, 'continue'))
  await r.locator('[data-access]').first().waitFor()
  assert.equal((await view(runner)).phase, 'access')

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
  await page.evaluate(() => { localStorage.quickPlay = 'true' })
  await page.goto(new URL('/puzzles/edit/' + draft.id, server.url()).href)
  await press(button(page, 'Record solution'))
  await press(button(page, 'Run R&D').first())
  await step(page, 'open').waitFor()
  await press(identity)
  await press(page.locator('[data-action]:visible').filter({ hasText: 'Rising Tide' }).first())
  await step(page, 'open').waitFor()
  assert.equal(await action(page, 'ability').count(), 0)
  await press(program('Rising Tide'))
  await reachable(action(page, 'ability'))
  await press(action(page, 'ability'))
  await press(action(page, 'continue'))
  await press(button(page, 'Spend 1 · +1 access'))
  await press(page.locator('[data-access=leave]'))
  await press(page.locator('[data-access=steal]'))
  await button(page, 'Publish puzzle').waitFor()
})
