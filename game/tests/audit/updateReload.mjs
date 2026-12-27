// Exercise the built Home shell on a loopback origin with a replaceable
// release greeting. Keep the normal HTTP cache, including through Refresh.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { reloadOrigin } from '../../bench/reloadOrigin.mjs'
import { translated } from '../../ui/i18n/messages.ts'
import { checkLayout, emulate, launchBrowser, layoutCases } from './responsive.mjs'

const locales = ['en', ...translated]
async function exercise(browser, site, { layout, mixedPrimary }, locale) {
  site.reset()
  const [width, height] = layout
  const touch = width < 1280
  const context = await browser.newContext({
    viewport: { width, height }, screen: { width, height }, hasTouch: touch, isMobile: touch, reducedMotion: 'reduce',
  })
  try {
    const page = await context.newPage()
    page.setDefaultTimeout(12_000)
    const errors = [], requests = []
    page.on('pageerror', error => errors.push(error.message))
    page.on('request', req => requests.push(new URL(req.url()).pathname))
    await page.addInitScript({ path: import.meta.dirname + '/muteAudio.js' })
    await page.addInitScript(lang => {
      localStorage.homeScreenTipDismissed = '1'
      localStorage.language = lang
    }, locale)
    const press = async selector => {
      const el = page.locator(selector)
      await el.scrollIntoViewIfNeeded()
      if (touch) await el.tap()
      else if (mixedPrimary) await el.click()
      else await el.press('Enter')
    }
    await emulate(page, layout)
    await page.goto(site.url)
    await page.locator('.releaseLink').waitFor()
    await checkLayout(page, layout, mixedPrimary)
    const notes = locale === 'en' ? {} : JSON.parse(readFileSync('public/packs/notes-' + locale + '.json', 'utf8'))
    const title = build => notes[build.notes.title] ?? build.notes.title
    assert(!requests.some(path => /^\/static\/.*\.json$/.test(path)))
    // New highlights can arrive on reconnect without a new browser build.
    site.release.live.number++
    site.reconnect()
    await page.locator('.releaseLink').filter({ hasText: '#3' }).waitFor()
    assert.equal(await page.locator('.refreshNow').count(), 0)
    await press('.releaseLink')
    await page.locator('.releaseNotes h3').first().filter({ hasText: title(site.release.live) }).waitFor()
    if (locale !== 'en') assert(requests.includes('/static/' + site.release.notes[locale] + '.json'))
    await press('.releaseHistory summary')
    await page.locator('.releaseHistory h3').filter({ hasText: title(site.release.earlier[0]) }).waitFor()
    await press('dialog .exit')
    site.upgrade()
    await page.locator('.refreshNow').waitFor()
    const target = '/static/' + site.next + '.js'
    await page.waitForFunction(path => performance.getEntriesByName(location.origin + path).length > 0, target)
    assert.equal(requests.filter(path => path === target).length, 1)
    assert.equal(await page.locator('script[src="' + target + '"]').count(), 0)
    const inDialog = width % 3 === 0
    if (inDialog) {
      await press('.updateNotice .bare')
      await press('.releaseLink')
    }
    await Promise.all([
      page.waitForEvent('framenavigated', frame => frame === page.mainFrame()),
      press(inDialog ? '.refreshGame button' : '.refreshNow'),
    ])
    await page.locator('.releaseLink').filter({ hasText: '#4' }).waitFor()
    assert.equal(await page.locator('.refreshNow').count(), 0)
    assert.equal(await page.locator('script[src="' + target + '"]').count(), 1)
    assert.deepEqual(errors, [])
    console.log('passed', browser.browserType().name(), ...layout, mixedPrimary ?? '', locale)
  } finally { await context.close() }
}

for (const engine of process.argv.slice(2).length ? process.argv.slice(2) : ['chromium', 'webkit']) {
  assert(['chromium', 'webkit'].includes(engine))
  const cases = layoutCases(engine)
  const browser = await launchBrowser(engine)
  const workers = Number(process.env.WALK_WORKERS ?? 3)
  assert(Number.isSafeInteger(workers) && workers > 0)
  let next = 0
  async function run() {
    const site = await reloadOrigin()
    try {
      while (next < cases.length) {
        const index = next++, profile = cases[index]
        const mixed = profile.mixedPrimary && await launchBrowser(engine, profile.mixedPrimary)
        try { await exercise(mixed || browser, site, profile, locales[index % locales.length]) }
        catch (error) {
          next = cases.length
          throw Error(engine + ' ' + JSON.stringify(profile) + ' ' + locales[index % locales.length], { cause: error })
        } finally { if (mixed) await mixed.close() }
      }
    } finally { await site.close() }
  }
  try {
    const results = await Promise.allSettled(Array.from({ length: workers }, run))
    for (const result of results) if (result.status === 'rejected') throw result.reason
  } finally { await browser.close() }
}
