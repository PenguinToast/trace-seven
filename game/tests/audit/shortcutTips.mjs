import assert from 'node:assert/strict'
import { responsive, reachable } from './responsive.mjs'
import { button, choiceMatch } from './choiceMatch.mjs'

responsive('Shortcut tips outside lessons', async ({ server, open, press, touch, t }) => {
  const { id, corp, runner, move, view } = await choiceMatch(server, t, 'shortcut-tips', {
    corp: { hand: ['hedge_fund'] },
    servers: [{ id: 'remote1', root: ['offworld_office'] }, { id: 'remote2', root: ['send_a_message'] }],
    runner: { hand: ['unity', 'cleaver'], credits: 10 }, rig: [],
  })
  const lesson = await runner.send('solo', { side: 'runner', runId: 'lessons', lesson: 'firstRun', level: 0 })
  const r = await open('/match/' + lesson, runner)
  await r.locator('.table[data-lesson]').waitFor()
  await r.keyboard.press('Tab')
  await r.keyboard.press('?')
  assert.equal(await r.locator('.tableTip').count(), 0)
  if ((await view(corp)).actions.some(a => a.kind === 'continue')) await move(corp, 'continue')
  const c = await open('/match/' + id, corp)
  const tip = (page, id) => page.locator('[data-tip="' + id + '"]')
  async function inspect(name, method) {
    const peek = button(c.locator('.serverrow'), 'Inspect ' + name)
    if (method === 'click') await (touch ? peek : peek.locator('..').locator('.face')).hover()
    await peek[method]()
    const back = button(c.locator('.task'), 'Back')
    await back.waitFor()
    assert.equal(await c.locator('.tableTip').count(), 0)
    await back[method]()
  }
  if (touch) {
    await inspect('Offworld Office', 'tap')
    await inspect('Send a Message', 'tap')
  }
  await inspect('Offworld Office', 'click')
  assert.equal(await c.locator('.tableTip').count(), 0)
  await inspect('Send a Message', 'click')
  const menu = tip(c, 'card-menu')
  await reachable(menu.locator('[data-dismiss-tip]'))
  assert.match(await menu.innerText(), /Double right-click/)
  const spot = c.locator('.tipSpotlight rect').first()
  const box = await spot.boundingBox()
  const clicks = (await view(corp)).corp.clicks
  await c.mouse.click(box.x + box.width / 2, box.y + box.height / 2)
  await menu.waitFor({ state: 'hidden' })
  assert.equal((await view(corp)).corp.clicks, clicks)

  // A different gesture in the same decision can trigger its own tip.
  const navigate = page => page.locator('.basicActions [data-action]').first().press('ArrowRight')
  await navigate(c)
  await reachable(tip(c, 'keyboard-hints').locator('[data-dismiss-tip]'))
  await spot.waitFor()
  await c.locator('.basicActions [data-keycap]').first().waitFor()
  await c.keyboard.press('c')
  await c.keyboard.press('Escape')
  await spot.waitFor({ state: 'hidden' })
  assert.equal(await c.locator('.basicActions [data-keycap]').count(), 0)
  assert.equal((await view(corp)).corp.clicks, clicks)
  await c.reload()
  await navigate(c)
  assert.equal(await c.locator('.tableTip').count(), 0)
  await move(corp, (await view(corp)).actions.find(a => a.id === 'hedge_fund').key)
  for (const key of ['credit', 'credit', 'end-turn']) await move(corp, key)

  await r.evaluate(() => {
    localStorage.tableKeys = JSON.stringify({ hints: 'J' })
    localStorage.tableKeysEnabled = 'false'
  })
  await r.goto(new URL('/match/' + id, r.url()).href)
  await navigate(r)
  assert.equal(await r.locator('.tableTip').count(), 0)
  await r.evaluate(() => { localStorage.tableKeysEnabled = 'true' })
  await r.reload()
  await navigate(r)
  const keys = tip(r, 'keyboard-hints')
  await reachable(keys.locator('[data-dismiss-tip]'))
  assert.match(await keys.innerText(), /Press J/)
  await press(keys.getByText('Field guide · Tips'))
  assert.equal(await r.locator('.guidePages details[open] h3').first().innerText(), 'Show keyboard shortcuts')
  await r.locator('.guideHeading input').fill('hotkeys')
  assert.match(await r.locator('.guidePages details[open]').innerText(), /Press J/)
  await press(button(r.locator('dialog[open]'), 'Close'))
  await r.keyboard.press('j')
  await r.locator('.basicActions [data-keycap]').first().waitFor()
  assert.equal(await keys.count(), 0)
  assert.equal((await view(runner)).runner.clicks, 4)
})
