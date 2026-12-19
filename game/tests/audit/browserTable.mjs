import { stop } from 'esbuild-wasm'
import { readFile } from 'node:fs/promises'
import { bundleBrowser } from '../../ui/bundle.ts'
import { heistArtPaths } from '../../heist/overdrive.ts'
import { checkoutMediaPath, mediaEntries, mediaPath } from '../../server/mediaManifest.ts'
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? 'playwright')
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
      import './ui/style.css'
      const root = createRoot(document.querySelector('main'))
      window.show = (view, match, revision = 0, lesson) => {
        window.moved = []
        const brief = {id: match || crypto.randomUUID(), revision, side: view.side, level: 0}
        const snap = lesson ?? {view, brief, chat: [], step: revision}
        flushSync(() => root.render(<MotionPreferences>
          {match && <CardPreview />}
          <Table key={brief.id} snap={snap} command={async (key, plan) => window.moved.push({key, plan})} />
        </MotionPreferences>))
      }`
  },
})
stop()
export const browser = await chromium.launch({ executablePath: process.env.CHROMIUM })

export async function tablePage(width, height, motion = true) {
  const touch = width < 600
  const p = await browser.newPage({ viewport: {width, height}, hasTouch: touch, reducedMotion: motion ? 'no-preference' : 'reduce' })
  await p.context().addInitScript({ path: import.meta.dirname + '/muteAudio.js' })
  p.setDefaultTimeout(1500)
  const errors = []
  p.on('pageerror', e => errors.push(e.message))
  // Serve the same art, typefaces and CSS as a build without opening a port.
  await p.route('**/*', async route => {
    const path = new URL(route.request().url()).pathname
    if (path === '/') return route.fulfill({ contentType: 'text/html', body:
      '<!doctype html><link rel="stylesheet" href="/game.css"><main class="tablePage"></main>' })
    if (path === '/game.css') return route.fulfill({ contentType: 'text/css', body: css })
    const logical = byFingerprint.get(path) ?? path
    if (logical.startsWith('/historical/')) {
      const body = (await import('../../server/historicalArt.ts')).historicalArt(logical)
      return route.fulfill({ body, contentType: 'image/svg+xml' })
    }
    if (heistArtPaths.has(logical)) {
      const bytes = (await import('../../server/systemArt.ts')).systemArt.get(logical)
      return bytes ? route.fulfill({ body: bytes, contentType: 'image/svg+xml' }) : route.fulfill({ status: 404 })
    }
    return route.fulfill({ path: checkoutMediaPath(logical) })
  })
  await p.goto('http://localhost/')
  await p.addScriptTag({ content: js })
  const press = control => touch ? control.tap() : control.click()
  const sent = () => p.evaluate(() => window.moved)
  return { p, press, sent, touch, errors }
}
