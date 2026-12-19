import updates from './data/rulingUpdates.json' with { type: 'json' }
import { rulingChecks } from './rulingChecks.mjs'
import { translated } from './ui/i18n/messages.ts'
import { bundleBrowser } from './ui/bundle.ts'
import { createHash } from 'node:crypto'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { build } from 'esbuild-wasm'
import { guides } from './routes.ts'
import { Opening, PlayGuide, guideCopy } from './ui/entryPages.ts'
import { mediaEntries } from './server/mediaManifest.ts'
import { mediaPaths } from './deploy/media-paths.mjs'
import { supported } from './registry.ts'
import { cards, formats, historicalIds, validate } from './catalog.ts'
import { library } from './lists.ts'
import { storyVersion, chapterCount } from './story/index.ts'
import { version, replaySchema } from './version.ts'

const staged = process.env.TRACE7_STAGED_MEDIA
const media = staged
  ? await readFile(staged, 'utf8')
  : await (await import('./deploy/stage-media.mjs')).stageMedia()
const entries = mediaEntries(media)
if (staged) {
  const expected = mediaPaths()
  for (const { path } of entries) {
    if (!expected.delete(path)) throw Error('Unexpected staged media: ' + path)
  }
  if (expected.size) throw Error('Missing staged media: ' + [...expected].join(', '))
}
for (const id of supported) if (!cards[id]) throw Error('Unknown card ' + id)
for (const c of Object.values(cards)) {
  if (!supported.has(c.id)) throw Error('No rules module for ' + c.id)
}
for (const d of Object.values(library)) {
  const failures = validate(d)
  if (failures.length) throw Error(d.name + ' · ' + failures.join(', '))
}

// Keep the large card programs on the server. The client gets the ID index and public asset and encounter data.
const index = Object.fromEntries([...supported].map((id) => [id, []]))
const source = JSON.parse(await readFile('../library/raw/netrunnerdb-rulings.json', 'utf8')).data
const rows = JSON.parse(await readFile('../reference/rulings-index.json', 'utf8')).rows
// The translated ruling library covers the original Open NSG pool. Keep
// legacy source rows out of the inspector until reviewed and translated.
const published = rows.filter(r => cards[r.card_id] && !historicalIds.has(r.card_id))
const pending = rows.filter(r => cards[r.card_id] && historicalIds.has(r.card_id))
console.log(pending.length + ' historical rulings pending review and translation')
const { cases, historicalCases, exceptions, missing } = await rulingChecks(published, pending)
for (const row of published) {
  let value = source[row.source_row - 1].ruling
  value = value
    .replace(/<span class="icon icon-([\w-]+)">/g, '[$1]')
    .replace(/<[^>]*>/g, '')
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .replace(/^####.*$/gm, '')
    .replace(/^> */gm, '')
    .replace(/\*\*/g, '')
    .trim()
  // The answer to Aniccam #581 names the wrong player's hand.
  // Mark the correction in the displayed text and preserve the source file.
  if (row.source_row === 581 && row.card_id === 'aniccam')
    value = value.replace('Networking adding itself to HQ', 'Networking adding itself to [the grip]')
  const update = updates[row.source_row]
  if (update && source[row.source_row - 1].title !== update.title)
    throw Error('Ruling source changed at ' + row.source_row)
  ;(index[row.card_id] ??= []).push({
    row: row.source_row,
    verified: update?.verified ?? row.nsg_rules_team_verified,
    value: update?.value ?? value,
    tested: !!cases[row.source_row],
  })
}
// Rulings can span paragraphs. Require the complete source entry in
// each pack so an updated ruling cannot silently revert to English.
const rulings = Object.values(index).flat()
for (const locale of translated) {
  const pack = JSON.parse(await readFile('data/languages/' + locale + '.json', 'utf8'))
  const gaps = rulings.filter(r => !Object.hasOwn(pack, r.value) || !pack[r.value].trim())
  if (gaps.length) throw Error(locale + ' missing rulings ' + gaps.map(r => r.row).join(', '))
}
await writeFile('public/rulings.json', JSON.stringify(index))
const manifest = {
  game: 'netrunner',
  version,
  rules: 'NSG CR 26.03',
  replaySchema,
  storyVersion,
  chapterCount,
  definitions: [...supported].sort(),
  formats,
  decks: Object.keys(library),
  rulings: rulings.length,
  pendingHistoricalRulings: pending.map(r => r.source_row),
  historicalCases,
  cases,
  exceptions,
  missing,
}
console.log(
  version,
  supported.size + ' cards',
  manifest.rulings + ' rulings',
  Object.keys(cases).length +
    ' covered by passing tests, ' +
    Object.keys(exceptions).length +
    ' exceptions, ' +
    missing.length +
    ' missing',
)
await writeFile('media-manifest.json', media)
const { js, css, namedMedia } = await bundleBrowser(entries, { entryPoints: ['main.tsx'] })
await writeFile('public/game.js', js)
await writeFile('public/game.css', css)
let html = (await readFile('index.html', 'utf8')).replace(/href="(\/[\w./-]+\.(?:ico|svg|png))"/g,
  (_, path) => 'href="' + namedMedia(path) + '"')
const webmanifest = JSON.parse(await readFile('public/trace-seven.webmanifest', 'utf8'))
for (const icon of webmanifest.icons) icon.src = namedMedia(icon.src)
await writeFile('public/site.webmanifest', JSON.stringify(webmanifest) + '\n')
const cssHash = createHash('sha256').update(css).digest()
html = html.replace('{{cssHash}}', cssHash.toString('hex'))
           .replace('{{cssIntegrity}}', cssHash.toString('base64'))
const { outputFiles: [guideScript] } = await build({
  entryPoints: ['ui/guideLanguage.ts'], bundle: true, format: 'esm', target: 'es2022', minify: true, write: false,
})
function script(bytes, path) {
  const hash = createHash('sha256').update(bytes).digest()
  const src = path ? path + '?v=' + hash.toString('hex') : '/static/' + hash.toString('hex') + '.js'
  return renderToStaticMarkup(createElement('script', { type: 'module', src, integrity: 'sha256-' + hash.toString('base64') }))
}
const gameModule = script(js)
const guideModule = script(guideScript.contents, '/guides/language.js')
// Render the public entry points before the game or its socket is available.
// Deep links into a game must skip the homepage even on a slow connection.
const t = key => key
function page(content, description, module = gameModule) {
  const meta = description ? renderToStaticMarkup(createElement('meta', { name: 'description', content: description })) : ''
  return html.replace('{{description}}', () => meta)
             .replace('{{script}}', module)
             .replace('{{content}}', () => content ? renderToStaticMarkup(content) : '')
}
const pages = new Map([
  ['index.html', page(createElement(Opening, { t }),
    'Play Netrunner online for free in your browser. Learn both sides in nine guided lessons, practice against AI, play a solo campaign or challenge a friend.')],
  ['pages/game.html', page()],
])
for (const guide of guides) {
  const { title, description } = guideCopy[guide]
  pages.set('pages/' + guide + '.html', page(createElement(PlayGuide, { t, guide }), title + '. ' + description, guideModule))
}
// Compare the loaded shell and both bundles independently of the server's
// release number. Backend-only changes don't require a browser refresh.
manifest.browser = createHash('sha256').update([...pages.values()].join('\n')).digest('hex')
await writeFile('public/manifest.json', JSON.stringify(manifest, null, 2))
await mkdir('public/pages', { recursive: true })
await writeFile('public/pages/language.js', guideScript.contents)
for (const [file, content] of pages)
  await writeFile('public/' + file, content.replace('{{browserHash}}', manifest.browser))
