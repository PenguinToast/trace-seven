// Optional local benchmark. Run builds in isolation on the same machine.
// Report timings without asserting a frame budget on an emulated device.
import test from 'node:test'
import assert from 'node:assert/strict'
import { card, choiceMatch } from '../tests/audit/choiceMatch.mjs'
import { walkLayout } from '../tests/audit/responsive.mjs'

const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? 'playwright')

async function profile({ t, server, open, touch, press }) {
  const { id, corp, move, view } = await choiceMatch(server, t, 'localperf', {
    corp: { credits: 20, hand: ['palisade', 'hedge_fund', 'palisade', 'hedge_fund', 'palisade'] },
    runner: { credits: 5 }, rig: ['cleaver', 'buzzsaw', 'mayfly', 'daily_casts', 'docklands_pass'],
    servers: ['hq', 'rd', 'archives', 'remote1', 'remote2', 'remote3'].map(id => ({
      id, ice: ['palisade', 'whitespace'], root: id === 'remote1' ? ['regolith_mining_license'] : [],
    })),
  })
  await move(corp, 'continue')
  await move(corp, (await view(corp)).actions.find(a => a.kind === 'rez' && a.id === 'regolith_mining_license').key)
  const page = await open('/match/' + id, corp)
  await page.emulateMedia({ reducedMotion: 'no-preference' })
  const face = card(page, 'Regolith')
  await face.waitFor()
  await page.evaluate(() => document.fonts.ready)
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('Performance.enable')
  async function metrics() {
    const { metrics } = await cdp.send('Performance.getMetrics')
    return Object.fromEntries(metrics.map(({ name, value }) => [name, value]))
  }
  async function sample(label, play) {
    const before = await metrics()
    await page.evaluate(() => {
      const times = []
      let id
      function tick(now) { times.push(now); id = requestAnimationFrame(tick) }
      id = requestAnimationFrame(tick)
      window.finishSample = () => {
        cancelAnimationFrame(id)
        return times.slice(1).map((t, i) => t - times[i])
      }
    })
    await play()
    const frames = (await page.evaluate(() => window.finishSample())).sort((a, b) => a - b)
    const after = await metrics()
    const ms = key => ((after[key] - before[key]) * 1000).toFixed(1)
    const gap = percentile => frames[Math.ceil(percentile * frames.length) - 1].toFixed(1)
    t.diagnostic([label, 'script ' + ms('ScriptDuration'), 'style ' + ms('RecalcStyleDuration'),
      'layout ' + ms('LayoutDuration') + ' (' + (after.LayoutCount - before.LayoutCount) + ' passes)',
      'rAF gap p95 ' + gap(.95) + ' p99 ' + gap(.99) + ' ms'].join(' · '))
  }

  const menu = page.locator('.matchOptions:visible, .playMenu:visible').first()
  const dialog = page.locator('dialog[open]')
  async function cycle() {
    await press(menu)
    await dialog.waitFor()
    await page.waitForTimeout(180) // include the backdrop and opening fade
    await page.keyboard.press('Escape')
    await dialog.waitFor({ state: 'hidden' })
  }
  await cycle()
  await sample('Menu ×5', async () => {
    for (let i = 0; i < 5; i++) await cycle()
  })
  await sample('Inspect and return', async () => {
    if (touch) await press(face.locator('..').locator('.peek'))
    else await face.click({ modifiers: ['Shift'] })
    await page.locator('.task').getByRole('button', { name: 'Back', exact: true }).waitFor()
    await page.waitForTimeout(350)
    await page.keyboard.press('Escape')
    await page.waitForTimeout(350)
  })
  await face.scrollIntoViewIfNeeded()
  await page.waitForTimeout(400)
  const revision = Number(await page.locator('.table').getAttribute('data-revision'))
  await sample('Payout ×3', async () => {
    if (touch) {
      const { x, y, width, height } = await face.boundingBox()
      for (let i = 0; i < 3; i++) await page.touchscreen.tap(x + width / 2, y + height / 2)
    } else await face.click({ clickCount: 3 })
    await page.waitForFunction(n => Number(document.querySelector('.table').dataset.revision) === n, revision + 3)
    await page.waitForTimeout(1000)
  })
  assert.equal((await view(corp)).corp.credits, 27)
}

test('Table performance in Chromium', async t => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM })
  t.after(() => browser.close())
  for (const layout of [[1440, 900], [390, 844]]) {
    await t.test(layout.join(' × '), sub => walkLayout(sub, browser, layout, profile))
  }
})
