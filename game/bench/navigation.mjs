// Optional local benchmark. Use a fresh browser each round to include the
// first audio-device open, then revisit the workshop with a warm session.
import test from 'node:test'
import { join } from 'node:path'
import { localServer } from '../tests/server/testServer.ts'

const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? 'playwright')
const traceDir = process.env.NAV_TRACE_DIR
const rapid = process.env.NAV_RAPID === '1'

function measureInput(rapid) {
  localStorage.homeScreenTipDismissed = '1'
  localStorage['guest.heistTip.off'] = '1'
  window.visits = []
  window.stalls = []
  window.paints = {}
  if (rapid) window.AudioContext = new Proxy(AudioContext, {
    construct(type, args) {
      const start = performance.now()
      const context = Reflect.construct(type, args)
      window.constructorMs = Math.round(performance.now() - start)
      return context
    },
  })
  new PerformanceObserver(list => {
    for (const e of list.getEntries()) {
      if (e.name !== 'click') continue
      window.paints[e.startTime] = {
        clickPaintMs: e.duration,
        inputDelayMs: Math.round(e.processingStart - e.startTime),
        processingMs: Math.round(e.processingEnd - e.processingStart),
        // Event Timing rounds duration, so even a real paint can appear
        // to precede the end of event dispatch by a few milliseconds.
        presentationMs: Math.max(0, Math.round(e.startTime + e.duration - e.processingEnd)),
      }
    }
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

// Submit a second real input even if the renderer is still busy. Waiting
// for Playwright's actionability checks here would hide the input delay.
async function twoTaps(page, cdp, mobile) {
  const actions = ['Skirmish', 'Heist']
  const points = await Promise.all(actions.map(async name => {
    const r = await page.getByRole('button', { name, exact: true }).boundingBox()
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 }
  }))
  const press = point => mobile ? Promise.all([
    cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [point] }),
    cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] }),
  ]) : Promise.all(['mousePressed', 'mouseReleased'].map(type =>
    cdp.send('Input.dispatchMouseEvent', { type, ...point, button: 'left', clickCount: 1 })))
  await page.waitForTimeout(300)
  await Promise.all([press(points[0]), new Promise(resolve => setTimeout(resolve, 100)).then(() => press(points[1]))])
  await page.getByRole('button', { name: actions[1], pressed: true, exact: true }).waitFor()
  return actions
}

async function tour(page, browser, mobile, width, round) {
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
    const trace = traceDir && (mode === 'Heist' || mode === 'Campaign')
    if (trace) await browser.startTracing(page, {
      path: join(traceDir, `${mode}-${width}-${round}.json`),
      categories: ['devtools.timeline', 'disabled-by-default-devtools.timeline', 'disabled-by-default-devtools.timeline.stack', 'latencyInfo', 'loading'],
    })
    await press(mode)
    await press(action)
    await press('Trace Seven home')
    if (trace) await browser.stopTracing()
  }
  return actions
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
        await page.addInitScript(measureInput, rapid)
        const cdp = await page.context().newCDPSession(page)
        await cdp.send('Emulation.setCPUThrottlingRate', { rate: 4 })
        await page.goto(server.url())
        await page.locator('.sceneMotion[data-playing]').first().waitFor()
        const actions = rapid ? await twoTaps(page, cdp, mobile) : await tour(page, browser, mobile, width, round)
        await page.waitForTimeout(300)
        const { visits, stalls, paints, constructorMs } = await page.evaluate(() => ({
          visits: window.visits, stalls: window.stalls, paints: window.paints, constructorMs: window.constructorMs,
        }))
        if (visits.length !== actions.length) throw Error('Missing input sample')
        for (const [i, { start, click, frame, path }] of visits.entries()) {
          const next = visits[i + 1]?.start ?? Infinity
          const later = stalls.filter(s => s.startTime >= frame && s.startTime < next)
          console.log(JSON.stringify({ round, width, action: actions[i], path, frameMs: Math.round(frame - start), ...paints[click],
            constructorMs: i === 0 ? constructorMs : undefined, longestLaterTaskMs: Math.round(Math.max(0, ...later.map(s => s.duration))) }))
        }
        await page.close()
      }
    } finally { await browser.close() }
  }
})
