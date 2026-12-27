// Compare a cold visit and two cache-preserving reloads using built game
// files, a private HTTP cache per sample and a repeatable reference deal.
import assert from 'node:assert/strict'
import { reloadOrigin } from './reloadOrigin.mjs'

const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? 'playwright')
const rounds = Number(process.env.ROUNDS ?? 3)
assert(Number.isSafeInteger(rounds) && rounds > 0)
const keep = '.table [data-kind="keep"]'
const network = {
  offline: false, latency: 100, downloadThroughput: 1_000_000,
  uploadThroughput: 200_000, connectionType: 'wifi',
}

async function ready(page, script) {
  const at = await page.waitForFunction(selector => {
    const button = document.querySelector(selector)
    if (!button || button.disabled) return false
    const { x, y, width, height } = button.getBoundingClientRect()
    return width && height && button.contains(document.elementFromPoint(x + width / 2, y + height / 2))
      && Math.round(performance.now())
  }, keep)
  const result = await page.evaluate(async () => {
    const faces = [...document.querySelectorAll('.table img.cardart')]
    await Promise.all(faces.map(img => img.decode()))
    const files = performance.getEntriesByType('resource').filter(e => /\.(?:js|css|json)$/.test(e.name))
    return {
      artMs: Math.round(performance.now()), faces: faces.length,
      assets: files.map(e => ({ path: new URL(e.name).pathname, encoded: e.encodedBodySize, transferred: e.transferSize })),
    }
  })
  assert.equal(result.faces, 5)
  assert(result.assets.some(a => a.path === '/static/' + script + '.js'))
  return { playableMs: await at.jsonValue(), ...result }
}

async function sample(browser, site, prefetch) {
  site.reset()
  const context = await browser.newContext({
    viewport: { width: 390, height: 844 }, deviceScaleFactor: 3,
    isMobile: true, hasTouch: true, locale: 'en',
  })
  try {
    const page = await context.newPage()
    const errors = []
    page.on('pageerror', e => errors.push(e.message))
    await page.addInitScript(() => { localStorage.homeScreenTipDismissed = '1' })
    const cdp = await context.newCDPSession(page)
    await cdp.send('Network.enable')
    await cdp.send('Network.emulateNetworkConditions', network)
    await cdp.send('Emulation.setCPUThrottlingRate', { rate: 4 })
    await page.goto(site.match, { waitUntil: 'commit' })
    const cold = await ready(page, site.entry)
    const paths = sample => sample.assets.map(a => a.path).sort()
    const opening = paths(cold)
    assert.equal(opening.length, site.release.opening ? 3 : 2)
    assert(cold.assets.every(a => a.transferred > 0))
    await page.reload({ waitUntil: 'commit' })
    const unchanged = await ready(page, site.entry)
    assert.deepEqual(paths(unchanged), opening)
    assert(unchanged.assets.every(a => a.transferred === 0))

    // A server without opening pins still announces the new build. This
    // controls for throttling, the socket handoff and the reload gesture.
    if (!prefetch) delete site.release.opening
    site.upgrade()
    const refresh = page.locator('.refreshNow')
    await refresh.waitFor()
    const target = '/static/' + site.next + '.js'
    const background = prefetch ? await (await page.waitForFunction(path => {
      const entry = performance.getEntriesByName(location.origin + path)[0]
      return entry && { ms: Math.round(entry.duration), encoded: entry.encodedBodySize, transferred: entry.transferSize }
    }, target)).jsonValue() : undefined
    if (prefetch) assert(background.transferred > 0)
    await Promise.all([page.waitForEvent('framenavigated', frame => frame === page.mainFrame()), refresh.tap()])
    const changed = await ready(page, site.next)
    assert.deepEqual(paths(changed), opening.map(path => path.replace(site.entry, site.next)).sort())
    assert.deepEqual(changed.assets.filter(a => a.transferred).map(a => a.path), prefetch ? [] : [target])
    assert.equal(page.url(), site.match)
    const clicked = await page.evaluate(selector => {
      const start = performance.now()
      document.querySelector(selector).addEventListener('click', () => { window.keepTime = performance.now() }, { once: true })
      return start
    }, keep)
    await page.locator(keep).tap()
    const accepted = await page.waitForFunction(() => document.querySelector('.table[data-revision="1"]') &&
      { click: window.keepTime, applied: performance.now() })
    const { click, applied } = await accepted.jsonValue()
    assert(click >= clicked)
    assert.equal(site.revision, 1)
    assert.deepEqual(errors, [])
    return { cold, unchanged, changed, background, updateMs: Math.round(applied - click) }
  } finally { await context.close() }
}

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM })
const sites = []
try {
  const directory = process.env.BASELINE
  if (process.env.BASELINE_IDENTITY === '1') {
    assert(directory, 'Set BASELINE to the old public directory')
    sites.push(['identity', await reloadOrigin({ directory, compress: false }), false])
  } else {
    if (directory) sites.push(['baseline', await reloadOrigin({ directory }), false])
    const current = await reloadOrigin()
    sites.push(['candidate', current, false])
    assert(current.release.opening, 'Rebuild the browser to include opening hashes')
    sites.push(['prefetch', current, true])
  }
  for (let round = 1; round <= rounds; round++) {
    for (const [name, site, prefetch] of round % 2 ? sites : sites.toReversed()) {
      console.log(JSON.stringify({ name, round, chrome: browser.version(), ...await sample(browser, site, prefetch) }))
    }
  }
} finally {
  await browser.close()
  await Promise.all([...new Set(sites.map(([, site]) => site))].map(site => site.close()))
}
