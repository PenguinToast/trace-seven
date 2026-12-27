import { readFile } from 'node:fs/promises'
import { basename } from 'node:path'
import { build, type BuildOptions, type Metafile, type Plugin } from 'esbuild-wasm'
import { browserPrintings, englishHistoricalRules, namedMediaUrls, printingData } from '../browserPrintings.ts'
import { localeData, localeRows } from './localeData.ts'
import { linkModules } from './linkModules.ts'
import type { BrowserMaps } from './browserMaps.ts'
import { hintData } from './hintData.ts'
import type { Rulings } from './i18n/translator.ts'
import { cards } from '../catalog.ts'
import { advanceable, assetTriggers, breakerRates, cardHints, hosting, icePreview, lockdowns, supported, turnActions, turnStamps } from '../registry.ts'
import type { MediaEntry } from '../server/mediaManifest.ts'
import { printedEmphasis } from './cards/printedEmphasis.ts'

export function styleUrls(css: string, namedMedia: (path: string) => string) {
  return css.replace(
    /url\(\s*(['"]?)(\/[\w./-]+)\1\s*\)/g, (_, _quote, path) => 'url(' + namedMedia(path) + ')',
  )
}

// linkModules folds every shared chunk into game.js. A feature can still
// have its own download even when a static import moved its implementation
// into the opening board. Check the emitted code, ignoring type-only edges.
function checkOpeningScript(meta: Metafile) {
  const deferred = new Set([
    'ai.ts', 'ai/policy.ts', 'ai/traits.ts', 'ui/table/importReplay.ts', 'engine/promoteReplay.ts',
    'ui/pages.ts', 'engine/match.ts', 'data/historicalRulings.json', 'data/rulingUpdates.json',
  ])
  const pages = meta.inputs['ui/pages.ts']
  if (!pages) throw Error('Missing optional page index. Check the browser entry points in COLD_LOAD.md.')
  for (const edge of pages.imports)
    if (!edge.external && edge.kind === 'import-statement') deferred.add(edge.path)
  const eager: string[] = []
  for (const [path, output] of Object.entries(meta.outputs)) {
    if (!path.endsWith('.js') || (output.entryPoint && output.entryPoint !== 'main.tsx')) continue
    for (const [source, { bytesInOutput }] of Object.entries(output.inputs)) {
      if (bytesInOutput && (deferred.has(source) || source.startsWith('data/languages/')))
        eager.push(source + ' (' + bytesInOutput + ' bytes via ' + path + ')')
    }
  }
  if (eager.length) throw Error('Unexpected code in the opening script. Keep optional imports lazy ' +
    'and move shared helpers to a separate module. See COLD_LOAD.md.\n' + eager.join('\n'))
}

// Use the same public projections for the shipping catalog and standalone
// walkthroughs. Neither may pull the executable card programs into the page.
const registry = {
  supported, cardHints, lockdowns, assetTriggers, advanceable, icePreview, hosting, turnStamps, turnActions, breakerRates,
}
const registryPlugin: Plugin = {
  name: 'public-registry',
  setup(b) {
    b.onLoad({ filter: /[\\/]registry\.ts$/ }, () => ({
      contents: Object.entries(registry).map(([key, value]) => 'export const ' + key + '=' +
        (value instanceof Set ? 'new Set(' + JSON.stringify([...value]) + ')' : JSON.stringify(value))).join('\n'),
    }))
  },
}

// Both module tags start downloading during HTML parsing. They execute in
// order, so even top-level catalog consumers get synchronous access. Stable
// field names keep UI minification and chunk numbering out of catalog.js.
const tables = [
  'cards', 'historicalCards', 'rebootCards', 'formatHistory', 'rebootPools', 'legacyMessages',
  'poolPrintings', 'cardArt', 'printedTitles', 'historicalRules', 'setIndex', 'worlds',
]
const catalogBindings: Plugin = {
  name: 'opening-catalog',
  setup(b) {
    b.onLoad({ filter: /[\\/]data[\\/][^\\/]+\.json$/ }, ({ path }) => {
      const key = basename(path, '.json')
      if (tables.includes(key)) return { contents: 'export default globalThis.trace7Catalog.' + key, loader: 'js' }
    })
    b.onLoad({ filter: /[\\/]registry\.ts$/ }, () => ({
      contents: 'export const {' + Object.keys(registry).join() + '} = globalThis.trace7Catalog.registry',
    }))
  },
}

async function bundleCatalog(plugins: Plugin[], maps?: BrowserMaps) {
  const { outputFiles } = await build({
    stdin: {
      resolveDir: process.cwd(), sourcefile: 'catalog-entry.js',
      contents: [
        ...tables.map(key => 'import ' + key + ' from "./data/' + key + '.json"'),
        'import * as registry from "./registry.ts"',
        'globalThis.trace7Catalog = {' + tables.join() + ',registry}',
      ].join('\n'),
    },
    outfile: 'catalog.js', bundle: true, write: false, format: 'esm', target: 'es2022',
    minify: true, charset: 'utf8', plugins,
    ...(maps && { sourcemap: 'external', sourcesContent: false }),
  })
  return maps ? maps.linked(outputFiles, true) : outputFiles[0].text
}

// CSS Module names belong to one build. Each entry point must use its
// own matching script and stylesheet, including the board walkthroughs.
export async function bundleBrowser(entries: MediaEntry[], entry: Pick<BuildOptions, 'entryPoints' | 'stdin' | 'format'>,
  rulings?: Rulings, maps?: BrowserMaps) {
  const split = !!rulings
  const printings = JSON.parse(await readFile('../library/raw/netrunnerdb-cards.json', 'utf8')).data
  const named = namedMediaUrls(entries)
  function namedMedia(path: string) {
    if (!Object.hasOwn(named, path)) throw Error('Media URL outside the published manifest: ' + path)
    return named[path]
  }

  const packs = new Map<string, string>()
  if (split) {
    for (const [key, value] of Object.entries({
      ...printingData(entries), ...await localeData(rulings), 'rules-en': englishHistoricalRules(), 'rulings-en': rulings,
    })) {
      const body = JSON.stringify(value)
      packs.set(key, body)
    }
  }

  const projections = [browserPrintings(entries, split), registryPlugin, ...(split ? [localeRows()] : [])]
  const catalog = split ? await bundleCatalog(projections, maps) : undefined
  const { outputFiles, metafile } = await build({
    bundle: true,
    external: ['*.jpg', '*.webp', '*.ttf', '*.svg'],
    ...(split ? { outdir: 'browser', splitting: true, metafile: true } : { outfile: 'game.js' }),
    ...(maps && { sourcemap: 'external', sourcesContent: false }),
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
      ...(split && { BROWSER_PACKS: 'true' }),
      MEDIA_URLS: JSON.stringify(named),
    },
    plugins: [...(split ? [catalogBindings] : []), ...projections, hintData()],
  })
  const js = outputFiles.find(file => file.path.endsWith('.js'))
  const cssFile = outputFiles.find(file => file.path.endsWith(split ? 'main.css' : 'game.css'))
  if (!js || !cssFile) throw Error('Expected a browser script and stylesheet')
  const css = styleUrls(cssFile.text, namedMedia)
  if (split) checkOpeningScript(metafile!)
  const scripts = split ? await linkModules(outputFiles, metafile!, maps) : { js: js.text, modules: new Map<string, string>() }
  return { ...scripts, catalog, css, namedMedia, packs }
}
