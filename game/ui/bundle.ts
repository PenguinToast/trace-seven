import { readFile } from 'node:fs/promises'
import { build, type BuildOptions } from 'esbuild-wasm'
import { browserPrintings, namedMediaUrls } from '../browserPrintings.ts'
import { historicalDigests } from '../historicalPrints.ts'
import { cards } from '../catalog.ts'
import { advanceable, assetTriggers, breakerRates, cardHints, hosting, icePreview, lockdowns, supported, turnActions, turnStamps } from '../registry.ts'
import type { MediaEntry } from '../server/mediaManifest.ts'
import { printedEmphasis } from './cards/printedEmphasis.ts'

// CSS Module names belong to one build. Each entry point must use its
// own matching script and stylesheet, including the board walkthroughs.
export async function bundleBrowser(entries: MediaEntry[], entry: Pick<BuildOptions, 'entryPoints' | 'stdin' | 'format'>) {
  const printings = JSON.parse(await readFile('../library/raw/netrunnerdb-cards.json', 'utf8')).data
  const named = namedMediaUrls(entries)
  function namedMedia(path: string) {
    if (!Object.hasOwn(named, path)) throw Error('Media URL outside the published manifest: ' + path)
    return named[path]
  }

  const { outputFiles } = await build({
    bundle: true,
    external: ['*.jpg', '*.webp', '*.ttf', '*.svg'],
    outfile: 'game.js',
    write: false,
    jsx: 'automatic',
    format: 'esm',
    ...entry,
    platform: 'browser',
    target: 'es2022',
    minify: true,
    // Catch a misspelled CSS Module class at build time instead of dropping its style.
    logOverride: { 'import-is-undefined': 'error' },
    define: {
      'process.env.NODE_ENV': '"production"',
      CARD_EMPHASIS: JSON.stringify(printedEmphasis(cards, printings)),
      HISTORICAL_DIGESTS: JSON.stringify(historicalDigests(new Map(entries.map(e => [e.path, e.sha256])))),
      MEDIA_URLS: JSON.stringify(named),
    },
    plugins: [
      browserPrintings(entries),
      {
        name: 'catalog',
        setup(b) {
          b.onLoad({ filter: /[\\/]registry\.ts$/ }, () => ({
            contents: [
              'export const supported=new Set(' + JSON.stringify([...supported]) + ')',
              'export const cardHints=' + JSON.stringify(cardHints),
              'export const lockdowns=' + JSON.stringify(lockdowns),
              'export const assetTriggers=' + JSON.stringify(assetTriggers),
              'export const advanceable=new Set(' + JSON.stringify([...advanceable]) + ')',
              'export const icePreview=' + JSON.stringify(icePreview),
              'export const hosting=' + JSON.stringify(hosting),
              'export const turnStamps=' + JSON.stringify(turnStamps),
              'export const turnActions=' + JSON.stringify(turnActions),
              'export const breakerRates=' + JSON.stringify(breakerRates),
            ].join('\n'),
          }))
        },
      },
    ],
  })
  const js = outputFiles.find(file => file.path.endsWith('.js'))
  const cssFile = outputFiles.find(file => file.path.endsWith('.css'))
  if (!js || !cssFile) throw Error('Expected a browser script and stylesheet')
  const css = cssFile.text.replace(
    /url\(\s*(['"]?)(\/[\w./-]+)\1\s*\)/g, (_, _quote, path) => 'url(' + namedMedia(path) + ')',
  )
  return { js: js.text, css, namedMedia }
}
