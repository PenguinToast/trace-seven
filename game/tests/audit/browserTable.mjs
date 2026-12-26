import assert from 'node:assert/strict'
import { stop } from 'esbuild-wasm'
import { readFile } from 'node:fs/promises'
import { openingStyle } from '../../openingShell.ts'
import { bundleBrowser } from '../../ui/bundle.ts'
import { checkoutMediaPath, mediaEntries, mediaPath } from '../../server/mediaManifest.ts'
import { localizedCatalog } from '../../data/localizedCatalog.ts'
import { languages } from '../../ui/i18n/messages.ts'
import { checkLayout, emulate, launchBrowser, layoutCases } from './responsive.mjs'
export const locales = Object.keys(languages)
const catalogs = new Map()
const media = mediaEntries(await readFile('media-manifest.json', 'utf8'))
const byFingerprint = new Map(media.map(entry => [mediaPath(entry), entry.path]))
const { js, css } = await bundleBrowser(media, {
  format: 'iife',
  stdin: {
    resolveDir: process.cwd(), loader: 'tsx', contents: `
      import { createRoot } from 'react-dom/client'
      import { flushSync } from 'react-dom'
      import { CardPreview } from './ui/cards/cardPreview.tsx'
      import { MotionPreferences } from './ui/motionPreferences.tsx'
      import { Table } from './ui/table/Table.tsx'
      import { TableHeader } from './ui/table/TablePreferences.tsx'
      import './ui/style.css'
      import { LanguageProvider, useLanguage } from './ui/i18n/language.tsx'
      import { ArtworkContext, artworkFor } from './ui/cards/artwork.ts'
      import { useMemo, useState } from 'react'
      function Probe({children}) {
        const lang = window.lang = useLanguage()
        const art = useMemo(() => artworkFor([], false, lang.locale), [lang.locale])
        return <ArtworkContext.Provider value={art}>{children}</ArtworkContext.Provider>
      }
      // A tip referring to Match must find the desktop portal or the
      // handheld Menu, just as it does inside the app's Frame.
      function WithHeader({children}) {
        const [slot, setSlot] = useState(null)
        const header = useMemo(() => ({slot, settings() {}}), [slot])
        return <><nav><span className="grow" /><span className="tableHeader" ref={setSlot} /></nav>
          <TableHeader value={header}>{children}</TableHeader></>
      }
      // A native double-tap can be redirected to the replacement control.
      // Keep its timing deterministic even while new fonts or images load.
      window.tapAt = function(touch, time, [clientX, clientY], target = document.elementFromPoint(clientX, clientY)) {
        const init = { clientX, clientY, bubbles: true, cancelable: true, pointerType: touch ? 'touch' : 'mouse' }
        for (const event of [new PointerEvent('pointerdown', init), new PointerEvent('pointerup', init),
          new MouseEvent('click', { ...init, detail: 1 })]) {
          Object.defineProperty(event, 'timeStamp', { value: time += 25 })
          window.flush(() => target.dispatchEvent(event))
        }
        return time
      }
      window.flush = flushSync
      const root = createRoot(document.querySelector('main'))
      flushSync(() => root.render(<LanguageProvider><Probe /></LanguageProvider>))
      window.show = (view, match, revision = 0, snapshot, opponentPace, frame) => {
        window.moved = []
        const brief = {id: match || crypto.randomUUID(), revision, side: view.side, level: 0}
        const snap = snapshot ?? {view, brief, chat: [], step: revision}
        const table = <Table key={brief.id} snap={snap} opponentPace={opponentPace} {...frame}
          navigation={frame && {render: () => null}}
          command={async (key, plan) => window.moved.push({key, plan})} />
        flushSync(() => root.render(<LanguageProvider><Probe><MotionPreferences>
          {match && <CardPreview />}
          {frame ? <WithHeader>{table}</WithHeader> : table}
        </MotionPreferences></Probe></LanguageProvider>))
      }`
  },
})
stop()
export const browser = await launchBrowser('chromium')

// Iterate the same profiles as the live walkthroughs without a separate
// database per case. A filter is useful when reproducing a failing profile.
export async function walkTableProfiles(name, walk) {
  await walkTableGroups(name, profiles => walk(profiles[0]), false)
}

const touchWidth = 1280

// The locale matrix can resize a page without downloading every pack again.
// Group only plain viewports with the same input mode. Isolate CDP overrides.
export async function walkTableGroups(name, walk, batch = true) {
  const filter = new RegExp(process.env.PROFILE ?? '')
  let index = 0, checked = 0
  try {
    for (const engine of ['chromium', 'webkit']) {
      let regular = engine === 'chromium' ? browser : undefined
      try {
        const groups = new Map()
        for (const profile of layoutCases(engine)) {
          const { layout, mixedPrimary } = profile
          const label = [engine, ...layout, mixedPrimary].filter(v => v !== undefined).join('-')
          const i = index++
          if (!filter.test(label)) continue
          const id = batch && !mixedPrimary && !layout[2] ? layout[0] < touchWidth ? 'touch' : 'mouse' : i
          if (!groups.has(id)) groups.set(id, [])
          groups.get(id).push({ ...profile, label, index: i, engine })
        }
        for (const profiles of groups.values()) {
          const { mixedPrimary, label } = profiles[0]
          const instance = mixedPrimary
            ? await launchBrowser(engine, mixedPrimary)
            : (regular ??= await launchBrowser(engine))
          try {
            await walk(profiles.map(p => ({ browser: instance, ...p })))
            for (const p of profiles) console.log(name, p.label, 'checked')
            checked += profiles.length
          } catch (error) {
            console.error(name, label)
            throw error
          } finally {
            if (mixedPrimary) await instance.close()
          }
        }
      } finally {
        if (regular && regular !== browser) await regular.close()
      }
    }
  } finally {
    await browser.close()
  }
  if (!checked) throw Error('No matching layouts')
}

export async function setLocale(page, locale) {
  await page.evaluate(locale => {
    localStorage.language = locale
    window.dispatchEvent(new StorageEvent('storage', { key: 'language' }))
  }, locale)
  await page.waitForFunction(locale => window.lang?.locale === locale && !window.lang.loading &&
    document.documentElement.lang === locale, locale, { timeout: 10000 })
}

export async function tablePage(width, height, motion = true, options = {}) {
  const touch = width < (options.layout ? touchWidth : 600)
  const p = await (options.browser ?? browser).newPage({ locale: 'en-US', isMobile: touch && !!options.layout, screen: { width, height }, viewport: {width, height}, hasTouch: touch, reducedMotion: motion ? 'no-preference' : 'reduce' })
  await p.context().addInitScript({ path: import.meta.dirname + '/muteAudio.js' })
  const errors = []
  p.on('pageerror', e => errors.push(e.message))
  // The opening style stays on the page during play. Omitting its body
  // font can trigger a different font download and reflow on first Inspect.
  await p.route('**/*', async route => {
    const path = new URL(route.request().url()).pathname
    if (path === '/') return route.fulfill({ contentType: 'text/html', body:
      `<!doctype html><meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
       <style>${openingStyle}</style><link rel="stylesheet" href="/game.css"><main class="screen tablePage"></main>` })
    if (path.startsWith('/languages/')) {
      const locale = path.slice(11, -5)
      if (!catalogs.has(locale)) catalogs.set(locale, JSON.stringify(localizedCatalog(locale)))
      return route.fulfill({ body: catalogs.get(locale), contentType: 'application/json' })
    }
    if (path === '/game.css') return route.fulfill({ contentType: 'text/css', body: css })
    const logical = byFingerprint.get(path) ?? path
    if (logical.startsWith('/historical/')) {
      const body = (await import('../../server/archiveFaces.ts')).archivedFace(logical)
      return route.fulfill({ body, contentType: 'image/svg+xml' })
    }
    return route.fulfill({ path: checkoutMediaPath(logical) })
  })
  if (options.layout) await emulate(p, options.layout)
  await p.goto('http://localhost/')
  await p.addScriptTag({ content: js })
  // Keep the short deadline for controls. Loading a fresh browser page
  // and injecting the complete game bundle can take longer in parallel.
  p.setDefaultTimeout(1500)
  if (options.layout) await checkLayout(p, options.layout, options.mixedPrimary)
  if (options.locale) await setLocale(p, options.locale)
  const press = control => touch ? control.tap() : control.click()
  const sent = () => p.evaluate(() => window.moved)
  return { p, press, sent, touch, errors }
}

export async function walkTableSeats(name, seats, walk) {
  let count = 0
  await walkTableGroups(name, async profiles => {
    const first = profiles[0]
    const { p, touch, errors } = await tablePage(...first.layout.slice(0, 2), false, first)
    try {
      await p.evaluate(data => { window.seats = data }, seats)
      for (const [i, locale] of locales.entries()) {
        await setLocale(p, locale)
        for (const { layout, index, label, mixedPrimary } of profiles) {
          try {
            if (profiles.length > 1) {
              const [width, height] = layout
              await p.setViewportSize({ width, height })
              await p.evaluate(() => new Promise(requestAnimationFrame))
              await checkLayout(p, layout)
            }
            for (const side of Object.keys(seats))
              await p.evaluate(walk, { side, touch: touch || mixedPrimary === 'touch', hand: (index + i) % 2 ? 'left' : 'right' })
            assert.deepEqual(errors, [])
            count++
          } catch (error) {
            console.error(label, locale)
            throw error
          }
        }
      }
    } finally {
      await p.close()
    }
  })
  console.log(name, count, 'layout and language pairs passed for both seats')
}
