// Optional local benchmark. Use a fresh browser each round to include the
// first audio-device open, then revisit the workshop with a warm session.
import test from 'node:test'
import { localServer } from '../tests/server/testServer.ts'

const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? 'playwright')

function measureInput() {
  localStorage.homeScreenTipDismissed = '1'
  localStorage['guest.heistTip.off'] = '1'
  window.visits = []
  window.stalls = []
  window.paints = {}
  new PerformanceObserver(list => {
    for (const e of list.getEntries()) if (e.name === 'click') window.paints[e.startTime] = e.duration
  }).observe({ type: 'event', durationThreshold: 16 })
  new PerformanceObserver(list => {
    for (const { startTime, duration } of list.getEntries()) window.stalls.push({ startTime, duration })
  }).observe({ type: 'longtask' })
  let start
  window.addEventListener('pointerdown', e => { start = e.timeStamp }, true)
  window.addEventListener('click', e => {
    const down = start
    requestAnimationFrame(() => setTimeout(() => {
      window.visits.push({ start: down, click: e.timeStamp, frame: performance.now(), path: location.pathname })
    }, 0))
  }, true)
}

test('menu navigation timings', async t => {
  const server = await localServer(t)
  for (let round = 1; round <= 5; round++) {
    const browser = await chromium.launch({ executablePath: process.env.CHROMIUM })
    try {
      for (const [width, height] of [[390, 844], [1440, 900]]) {
        const mobile = width === 390
        const page = await browser.newPage({ viewport: { width, height }, isMobile: mobile, hasTouch: mobile, locale: 'en-US' })
        await page.addInitScript({ path: import.meta.dirname + '/../tests/audit/muteAudio.js' })
        await page.addInitScript(measureInput)
        const cdp = await page.context().newCDPSession(page)
        await cdp.send('Emulation.setCPUThrottlingRate', { rate: 4 })
        await page.goto(server.url())
        await page.locator('.sceneMotion[data-playing]').first().waitFor()
        const actions = []
        async function press(name) {
          // Leave time for the last screen's animation and delayed work.
          await page.waitForTimeout(300)
          const button = page.getByRole('button', { name, exact: true })
          await (mobile ? button.tap() : button.click())
          actions.push(name)
        }
        for (const name of ['Deck workshop', 'Deck workshop', 'Match history']) {
          await press(name)
          await press('Trace Seven home')
        }
        for (const [mode, action] of [
          ['Skirmish', 'Set up game'], ['Multiplayer', 'Sign in to play'],
          ['Heist', 'Plan a heist'], ['Campaign', 'Begin campaign'], ['Puzzles', 'All puzzles'],
        ]) {
          await press(mode)
          await press(action)
          await press('Trace Seven home')
        }
        await page.waitForTimeout(300)
        const { visits, stalls, paints } = await page.evaluate(() => ({ visits: window.visits, stalls: window.stalls, paints: window.paints }))
        if (visits.length !== actions.length) throw Error('Missing input sample')
        for (const [i, { start, click, frame, path }] of visits.entries()) {
          const next = visits[i + 1]?.start ?? Infinity
          const later = stalls.filter(s => s.startTime >= frame && s.startTime < next)
          console.log(JSON.stringify({ round, width, action: actions[i], path, frameMs: Math.round(frame - start), clickPaintMs: paints[click],
            longestLaterTaskMs: Math.round(Math.max(0, ...later.map(s => s.duration))) }))
        }
        await page.close()
      }
    } finally { await browser.close() }
  }
})
