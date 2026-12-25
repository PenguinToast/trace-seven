// Optional Playwright walkthroughs against the built game. Keep in sync with CHECKS.md.
import assert from 'node:assert/strict'
import test from 'node:test'
import { localServer } from '../server/testServer.ts'

const playwright = await import(process.env.PLAYWRIGHT_MODULE ?? 'playwright')

// Move only this result's deadline. Native history and profile reads enforce
// expiry even when the background sweep hasn't removed the recording yet.
export async function expireReplay(server, match) {
  const result = await server.db.query(`UPDATE native_matches SET data=jsonb_set(data,'{replayExpiresAt}','1')
    WHERE id=$1 AND data ? 'winner'`, [match])
  assert.equal(result.rowCount, 1)
}

const sizes = [
  [382,580], [382,618], [594,368], [594,406], [669,867], [669,902], [951,585], [951,620], [385,571], [385,609],
  [320,568], [568,320], [375,667], [667,375], [390,844], [844,390], [932,430], [812,320],
  [540,720], [720,540], [768,1024], [1024,768], [820,1180], [1180,820],
  [600,600], [660,660], [660,659], [740,760], [760,740], [800,800],
  [1280,600], [1280,720], [1366,768], [1440,900], [1920,1080],
]
const overrides = [
  [1114,720,'vertical',34], [720,1114,'horizontal',34], [951,585,'vertical',0], [669,867,'horizontal',0],
  [844,390,'safe'], [667,320,'safe'], [933,392,'safe'], [390,844,'safe'],
]

export async function emulate(page, [width, height, feature, maskLength]) {
  if (!feature) return
  const cdp = await page.context().newCDPSession(page)
  if (feature === 'safe') {
    const insets = width > height ? { left: 47, right: 47, bottom: 21 } : { top: 47, bottom: 34 }
    await cdp.send('Emulation.setSafeAreaInsetsOverride', { insets })
    return
  }
  const offset = Math.floor(((feature === 'vertical' ? width : height) - maskLength) / 2)
  await cdp.send('Emulation.setDeviceMetricsOverride', {
    width, height, deviceScaleFactor: 1, mobile: true, screenWidth: width, screenHeight: height,
    displayFeature: { orientation: feature, offset, maskLength }, devicePosture: { type: 'folded' },
  })
}

export async function checkLayout(page, [width, height, feature], mixedPrimary) {
  if (mixedPrimary) {
    const mouse = mixedPrimary === 'mouse'
    assert.deepEqual(await page.evaluate(() => [
      matchMedia('(hover: hover)').matches, matchMedia('(pointer: fine)').matches,
      matchMedia('(any-hover: hover)').matches, matchMedia('(any-pointer: fine)').matches,
      matchMedia('(any-pointer: coarse)').matches, navigator.maxTouchPoints,
    ]), [mouse, mouse, true, true, true, 2])
  }
  assert.deepEqual(await page.evaluate(() => [innerWidth, innerHeight]), [width, height])
  if (feature === 'safe') {
    const edges = await page.evaluate(() => ['top', 'right', 'bottom', 'left'].map(side =>
      parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--safe-' + side))))
    assert.deepEqual(edges, width > height ? [0, 47, 21, 47] : [47, 0, 34, 0])
  } else if (feature) {
    const axis = feature === 'vertical' ? 'horizontal' : 'vertical'
    assert(await page.evaluate(axis => matchMedia('(' + axis + '-viewport-segments: 2)').matches, axis))
  }
}

export async function walkLayout(t, browser, layout, walk, mixedPrimary) {
  const [width, height, feature] = layout
  const viewport = { width, height }
  const touch = width < 1280
  const server = await localServer(t)
  const errors = []
  async function open(path, peer, locale, beforeNavigate) {
    const context = await browser.newContext({
      viewport, screen: viewport, hasTouch: touch, isMobile: touch,
      reducedMotion: process.env.WALK_MOTION === '1' ? 'no-preference' : 'reduce',
    })
    t.after(() => context.close())
    if (peer) {
      const [name, value] = peer.cookie.split('=')
      await context.addCookies([{ name, value, url: server.url() }])
    }
    await context.addInitScript({ path: import.meta.dirname + '/muteAudio.js' })
    await context.addInitScript(locale => {
      localStorage.homeScreenTipDismissed = '1'
      if (locale) localStorage.language ??= locale
    }, locale)
    const page = await context.newPage()
    page.setDefaultTimeout(10000)
    page.on('pageerror', e => errors.push(e.message))
    await emulate(page, layout)
    await beforeNavigate?.(page)
    await page.goto(new URL(path, server.url()).href)
    await checkLayout(page, layout, mixedPrimary)
    return page
  }
  const press = locator => touch ? locator.tap() : locator.click()
  // Test a decision with the secondary input too. On a regular desktop
  // use the keyboard, and on a mixed-input device tap the real control.
  async function choose(button) {
    await button.scrollIntoViewIfNeeded()
    if (mixedPrimary) {
      const { x, y, width, height } = await button.boundingBox()
      const page = button.page()
      const cdp = await page.context().newCDPSession(page)
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: x + width / 2, y: y + height / 2 }] })
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
    } else if (touch) await press(button)
    else await button.press('Enter')
  }
  await walk({ server, open, press, choose, viewport, touch, feature, mixedPrimary, t })
  assert.deepEqual(errors, [])
}

export async function reachable(el) {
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

export function layoutCases(engine) {
  const layouts = (engine === 'chromium' ? sizes.concat(overrides) : sizes).map(layout => ({ layout }))
  if (engine === 'chromium') for (const mixedPrimary of ['mouse', 'touch'])
    layouts.push({ layout: [1440, 900], mixedPrimary })
  return layouts
}

export function launchBrowser(engine, mixedPrimary) {
  const input = mixedPrimary === 'mouse' ? 'primaryPointerType=4,primaryHoverType=2' : 'primaryPointerType=2,primaryHoverType=1'
  return playwright[engine].launch({
    executablePath: process.env[engine.toUpperCase()],
    args: mixedPrimary ? ['--blink-settings=' + input + ',availablePointerTypes=6,availableHoverTypes=2,maxTouchPoints=2'] : [],
  })
}

export function responsive(name, walk) {
  for (const engine of ['chromium', 'webkit']) {
    test(name + ' · ' + engine, { concurrency: Number(process.env.WALK_WORKERS || 3) }, async t => {
      const browser = await launchBrowser(engine)
      t.after(() => browser.close())
      const layouts = layoutCases(engine).filter(o => !o.mixedPrimary).map(o => o.layout)
      await Promise.all(layouts.map(layout =>
        t.test(layout.join(' × '), { timeout: 60000 }, sub => walkLayout(sub, browser, layout, walk))))
    })
  }
  // Playwright's hasTouch switches Chromium to touch-only. Set Blink's
  // available pointers to both coarse (2) and fine (4) and drive the mouse.
  for (const primary of ['mouse', 'touch']) {
    test(name + ' · chromium mixed · ' + primary + ' primary', { timeout: 60000 }, async t => {
      const browser = await launchBrowser('chromium', primary)
      t.after(() => browser.close())
      await walkLayout(t, browser, [1440, 900], walk, primary)
    })
  }
}
