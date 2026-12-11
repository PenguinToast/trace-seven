import assert from 'node:assert/strict'
import { reachable, responsive } from './responsive.mjs'
import { action, card, choiceMatch, notice, step } from './choiceMatch.mjs'

responsive('Board target with a paid ability', async ({ server, open, press, choose, touch, viewport, feature, t }) => {
  const { id, corp, runner, view, move } = await choiceMatch(server, t, 'targets', {
    corp: { credits: 12, discard: ['hedge_fund'] },
    runner: { credits: 5 },
    servers: [
      { id: 'remote1', root: ['svyatogor_excavator'] },
      { id: 'remote2', root: ['spin_doctor'] },
      { id: 'hq', ice: ['palisade'] },
    ],
    rig: ['rising_tide'],
  })
  await move(runner, 'stop/start-window/always')
  for (const id of ['spin_doctor', 'svyatogor_excavator']) {
    const rez = (await view(corp)).actions.find(a => a.id === id && a.kind === 'rez')
    assert.ok(rez, id)
    await move(corp, rez.key)
  }
  const c = await open('/match/' + id, corp)
  const spin = card(c, 'Spin Doctor')
  const initial = await view(corp)
  await reachable(step(c, 'open').locator('.offerList'))
  await press(c.locator('.offerList'))
  const sheet = c.locator('.pickSheet')
  await sheet.waitFor()
  assert.equal(await sheet.locator('.pickFooter [data-action]').count(), 1)
  await c.keyboard.press('Escape')
  await sheet.waitFor({ state: 'hidden' })

  // Inspecting a shared target spends nothing. The two commands remain
  // distinct when rotating the board or changing input devices.
  await press(spin)
  const pick = action(c, 'select'), use = action(c, 'ability')
  await reachable(use)
  await reachable(pick)
  assert.match(await pick.innerText(), /Trash.*3.*Svyatogor Excavator/is)
  assert.match(await use.innerText(), /Remove from game.*Archives.*R&D/is)
  await press(c.locator('.focusCard'))
  await c.locator('dialog[open] .details').waitFor()
  await c.keyboard.press('Escape')
  await reachable(pick)
  if (touch && !feature) {
    await c.setViewportSize({ width: viewport.height, height: viewport.width })
    await reachable(use)
    await reachable(pick)
    await c.setViewportSize(viewport)
  }
  await choose(pick)
  await reachable(notice(c, 'queued'))
  assert.match(await notice(c, 'queued').innerText(), /Spin Doctor/)
  assert.equal((await view(runner)).earlyChoice, undefined)
  assert.equal((await view(corp)).corp.credits, initial.corp.credits)
  await move(runner, 'ability')
  await move(runner, 'continue')
  await step(c, 'interrupted').locator('.pickContext').waitFor()
  await reachable(notice(c, 'interrupted'))
  assert.match(await notice(c, 'interrupted').innerText(), /Rising Tide/)
  await press(spin)
  await press(use)
  // Recycle now. Only the ice remains eligible for the Excavator.
  await press(sheet.locator('[data-action]').filter({ hasText: 'Hedge Fund' }).first())
  await step(c, 'open').waitFor()
  assert.equal((await view(corp)).actions.some(a => a.id === 'spin_doctor'), false)
  await press(card(c, 'Palisade'))
  await reachable(notice(c, 'queued'))
  await move(runner, 'continue')
  await c.locator('.basicActions').waitFor()
  const end = await view(corp)
  assert.equal(end.corp.credits, initial.corp.credits + 3)
  assert.deepEqual(end.corp.discard.map(f => f.id), ['palisade'])
})
