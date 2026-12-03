import { build, stop } from 'esbuild-wasm'
import { readFile } from 'node:fs/promises'
import { cards } from '../../catalog.ts'
import { browserPrintings } from '../../browserPrintings.ts'
import { mediaEntries, mediaPath } from '../../server/mediaManifest.ts'
import { printedEmphasis } from '../../ui/cards/printedEmphasis.ts'
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? 'playwright')
const prints = JSON.parse(await readFile('../library/raw/netrunnerdb-cards.json')).data
const media = mediaEntries(await readFile('media-manifest.json', 'utf8'))
const byFingerprint = new Map(media.map(entry => [mediaPath(entry), entry.path]))
const named = Object.fromEntries(media.filter(entry => !entry.path.startsWith('/art/objects/'))
  .map(entry => [entry.path, mediaPath(entry)]))
const js = await build({
  stdin: {
    resolveDir: process.cwd(), loader: 'tsx', contents: `
      import { createRoot } from 'react-dom/client'
      import { flushSync } from 'react-dom'
      import { CardPreview } from './ui/cards/cardPreview.tsx'
      import { Table } from './ui/table/Table.tsx'
      const root = createRoot(document.querySelector('main'))
      window.show = (view, match, revision = 0, lesson) => {
        window.moved = []
        const brief = {id: match || crypto.randomUUID(), revision, side: view.side, level: 0}
        const snap = lesson ?? {view, brief, chat: [], step: revision}
        flushSync(() => root.render(<>{match && <CardPreview />}<Table key={brief.id} snap={snap}
          command={async (key, plan) => window.moved.push({key, plan})} /></>))
      }`
  },
  loader: {'.css': 'empty'}, bundle: true, write: false, jsx: 'automatic', format: 'iife',
  plugins: [browserPrintings(media)],
  define: { 'process.env.NODE_ENV': '"production"', CARD_EMPHASIS: JSON.stringify(printedEmphasis(cards, prints)),
    MEDIA_URLS: JSON.stringify(named) },
})
stop()
export const browser = await chromium.launch({ executablePath: process.env.CHROMIUM })

export async function tablePage(width, height, motion = true) {
  const touch = width < 600
  const p = await browser.newPage({ viewport: {width, height}, hasTouch: touch, reducedMotion: motion ? 'no-preference' : 'reduce' })
  p.setDefaultTimeout(1500)
  const errors = []
  p.on('pageerror', e => errors.push(e.message))
  // Serve the same art, typefaces and CSS as a build without opening a port.
  await p.route('**/*', async route => {
    const path = new URL(route.request().url()).pathname
    if (path === '/') return route.fulfill({ contentType: 'text/html', body:
      '<!doctype html><html class="' + (motion ? '' : 'still') + '"><link rel="stylesheet" href="/game.css"><main class="tablePage"></main></html>' })
    const logical = byFingerprint.get(path) ?? path
    if (logical.startsWith('/heist-art/') && logical.endsWith('.svg')) {
      const bytes = (await import('../../server/systemArt.ts')).systemArt.get(logical)
      return bytes ? route.fulfill({ body: bytes, contentType: 'image/svg+xml' }) : route.fulfill({ status: 404 })
    }
    return route.fulfill({ path: (logical.startsWith('/art/objects/') ? '../library' : 'public') + logical })
  })
  await p.goto('http://localhost/')
  await p.addScriptTag({content: js.outputFiles[0].text})
  const press = control => touch ? control.tap() : control.click()
  const sent = () => p.evaluate(() => window.moved)
  return { p, press, sent, touch, errors }
}
