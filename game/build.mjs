import historical from './data/historicalRulings.json' with { type: 'json' }
import updates from './data/rulingUpdates.json' with { type: 'json' }
import { rulingChecks, rulingInventory } from './rulingChecks.mjs'
import { translated } from './ui/i18n/messages.ts'
import { bundleBrowser, styleUrls } from './ui/bundle.ts'
import { createHash } from 'node:crypto'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { build } from 'esbuild-wasm'
import { openingScript, openingStyle } from './openingShell.ts'
import { verifyBrowser } from './rust/asset-config.ts'
import { OpeningGame } from './ui/LoadingBar.ts'
import { guides } from './routes.ts'
import { Opening } from './ui/entryPages.ts'
import { PlayGuide } from './ui/publicGuides/page.ts'
import { guideCopy, guideTitle } from './ui/publicGuides/copy.ts'
import { mediaEntries } from './server/mediaManifest.ts'
import { mediaPaths } from './deploy/media-paths.mjs'
import { supported } from './registry.ts'
import { cards, formats, historicalIds, validate } from './catalog.ts'
import { library } from './lists.ts'
import { storyVersion, chapterCount } from './story/index.ts'
import { version, replaySchema } from './version.ts'

verifyBrowser()

// Local AI/UI edits can reuse a completed audit. Keep its source version
// and verify the generated ruling index before replacing any browser files.
const refresh = process.argv.includes('--browser')
if (refresh && (process.env.GAME_COMMIT_SHA || process.env.GAME_RELEASE_NUMBER || process.env.TRACE7_STAGED_MEDIA))
  throw Error('Release builds must use npm run build.')
const cached = refresh ? JSON.parse(await readFile('public/manifest.json', 'utf8')) : undefined
if (refresh && (!cached?.browser || !cached.version || !cached.cases || cached.missing?.length !== 0 ||
    cached.rulingInventory !== rulingInventory))
  throw Error('A browser refresh needs a successful npm run build first.')
const staged = refresh ? 'media-manifest.json' : process.env.TRACE7_STAGED_MEDIA
const media = staged
  ? await readFile(staged, 'utf8')
  : await (await import('./deploy/stage-media.mjs')).stageMedia(mediaPaths())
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
const reviewed = rows.filter(r => historicalIds.has(r.card_id))
if (Object.keys(historical).length !== reviewed.length) throw Error('Historical ruling index changed')
const excluded = {}
for (const [n, update] of Object.entries(updates)) {
  const entry = source[n - 1]
  if (entry?.title !== update.title) throw Error('Ruling source changed at ' + n)
  if (!update.omit) continue
  if (update.hash !== createHash('sha256').update(entry.ruling).digest('hex'))
    throw Error('Review changed exclusion ' + n)
  excluded[n] = update.omit
}
for (const { source_row: n, card_id: id } of reviewed) {
  const entry = historical[n]
  const raw = updates[n]?.source ?? source[n - 1].ruling
  const hash = createHash('sha256').update(raw).digest('hex')
  if (!entry || entry.card !== id || entry.hash !== hash || excluded[n]) throw Error('Review changed historical ruling ' + n)
  if (!!entry.omit?.trim() === !!entry.en?.trim()) throw Error('Expected one explanation or exclusion for ' + n)
  if (entry.omit) excluded[n] = entry.omit
}
const { cases, exceptions, missing } = cached ?? await rulingChecks(rows.filter(r => cards[r.card_id]))
for (const { source_row: n } of reviewed) {
  // Replaced rulings still need a passing assertion against today's rules.
  if (!cases[n] && (source[n - 1].ruling.trim() || !excluded[n])) throw Error('Historical ruling without test ' + n)
}
const published = rows.filter(r => cards[r.card_id] && !excluded[r.source_row])
for (const row of published) {
  const entry = historical[row.source_row]
  const update = updates[row.source_row]
  let value = update?.source ?? source[row.source_row - 1].ruling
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
  // Mark editorial corrections to otherwise current answers in brackets.
  // The raw answer and its reviewed digest are retained independently.
  if (entry?.edited && !/\[[^\]]+\]/.test(entry.edited)) throw Error('Unmarked correction ' + row.source_row)
  ;(index[row.card_id] ??= []).push({
    row: row.source_row,
    verified: update?.verified ?? row.nsg_rules_team_verified,
    value: entry?.en ?? update?.value ?? value,
    ...(entry && { source: entry.edited ?? value, ...(entry.edited && { edited: true }) }),
    tested: !!cases[row.source_row],
  })
}
// Rulings can span paragraphs. Each historical row is keyed by its reviewed
// source with the digest above. Other entries use the complete English value.
const rulings = Object.values(index).flat()
for (const locale of translated) {
  const pack = JSON.parse(await readFile('data/languages/' + locale + '.json', 'utf8'))
  const gaps = rulings.filter(r => {
    const key = r.source ? 'ruling/' + r.row : r.value
    if (!Object.hasOwn(pack, key) || !pack[key].trim()) return true
    if (!r.source) return false
    const full = pack['ruling/full/' + r.row]
    return pack[key] === r.value || !full?.trim() || full === r.source
  })
  for (const key of Object.keys(pack).filter(key => key.startsWith('ruling/')))
    if (!historical[key.replace(/^ruling\/(?:full\/)?/, '')]?.en) throw Error(locale + ' orphaned translation ' + key)
  if (gaps.length) throw Error(locale + ' missing rulings ' + gaps.map(r => r.row).join(', '))
}
const manifest = {
  game: 'netrunner',
  version: cached?.version ?? version,
  rules: 'NSG CR 26.03',
  replaySchema,
  storyVersion,
  chapterCount,
  definitions: [...supported].sort(),
  formats,
  decks: Object.keys(library),
  rulings: rulings.length,
  rulingInventory,
  excludedRulings: excluded,
  cases,
  exceptions,
  missing,
}
if (cached) {
  if (JSON.stringify(index) !== await readFile('public/rulings.json', 'utf8') ||
      JSON.stringify(manifest) !== JSON.stringify({ ...cached, browser: undefined, opening: undefined, notes: undefined }))
    throw Error('The card catalog or rulings changed. Run npm run build.')
  console.log('Refreshing browser files for', version, 'using the ruling audit from', cached.version)
} else {
  await writeFile('public/rulings.json', JSON.stringify(index))
  await writeFile('media-manifest.json', media)
  console.log(
    version,
    supported.size + ' cards',
    manifest.rulings + ' rulings',
    Object.keys(cases).length +
      ' source rows covered by passing tests, ' + Object.keys(excluded).length + ' excluded from inspector, ' +
      Object.keys(exceptions).length +
      ' exceptions, ' +
      missing.length +
      ' missing',
  )
}
const { js, catalog, css, namedMedia, packs, modules } = await bundleBrowser(entries, { entryPoints: ['main.tsx'] }, index)
const digest = body => createHash('sha256').update(body).digest('hex')
manifest.opening = { script: digest(js), catalog: digest(catalog), style: digest(css) }
// Notes follow the release greeting. An older tab can show new highlights
// without changing its gameplay dictionaries or asking the player to reload.
manifest.notes = {}
await mkdir('public/packs', { recursive: true })
let pins = ''
function pin(name, body) {
  return renderToStaticMarkup(createElement('meta', { name, content: digest(body) }))
}
for (const [key, body] of packs) {
  await writeFile('public/packs/' + key + '.json', body)
  if (key.startsWith('notes-')) manifest.notes[key.slice(6)] = digest(body)
  else pins += pin('pack-' + key, body)
}
for (const [key, body] of modules) {
  await writeFile('public/packs/' + key + '.js', body)
  pins += pin('module-' + key, body)
}
await writeFile('public/catalog.js', catalog)
await writeFile('public/game.js', js)
await writeFile('public/game.css', css)
const html = (await readFile('index.html', 'utf8')).replace(/href="(\/[\w./-]+\.(?:ico|svg|png))"/g,
  (_, path) => 'href="' + namedMedia(path) + '"')
const webmanifest = JSON.parse(await readFile('public/trace-seven.webmanifest', 'utf8'))
for (const icon of webmanifest.icons) icon.src = namedMedia(icon.src)
await writeFile('public/site.webmanifest', JSON.stringify(webmanifest) + '\n')
const { outputFiles: guideFiles } = await build({
  entryPoints: ['ui/guideLanguage.ts', 'ui/guides.css'], outdir: 'pages', external: ['*.ttf', '*.webp'],
  bundle: true, format: 'esm', target: 'es2022', minify: true, write: false,
})
const guideScript = guideFiles.find(f => f.path.endsWith('.js'))
const guideCss = styleUrls(guideFiles.find(f => f.path.endsWith('.css')).text, namedMedia)
function script(bytes, path) {
  const hash = createHash('sha256').update(bytes).digest()
  const src = path ? path + '?v=' + hash.toString('hex') : '/static/' + hash.toString('hex') + '.js'
  return renderToStaticMarkup(createElement('script', { type: 'module', src, integrity: 'sha256-' + hash.toString('base64') }))
}
const gameModule = script(catalog) + script(js)
const guideModule = script(guideScript.contents, '/guides/language.js')
// Render the public entry points before the game or its socket is available.
// Deep links into a game must skip the homepage even on a slow connection.
const t = key => key
function page(content, description, module = gameModule, title = 'Trace Seven') {
  const game = module === gameModule
  const cssHash = createHash('sha256').update(game ? css : guideCss).digest()
  const hex = cssHash.toString('hex')
  const meta = description ? renderToStaticMarkup(createElement('meta', { name: 'description', content: description })) : ''
  return html.replace('{{title}}', () => renderToStaticMarkup(createElement('title', null, title)))
             .replace('{{cssUrl}}', game ? '/static/' + hex + '.css' : '/guides/guide.css?v=' + hex)
             .replace('{{cssIntegrity}}', cssHash.toString('base64'))
             .replace('{{description}}', () => meta + (game ? pins : ''))
             .replace('{{opening}}', () => game ? `<style>${openingStyle}</style>` : '')
             .replace('{{media}}', game ? ' disabled media="print" fetchpriority="high"' : '')
             .replace('{{script}}', () => game ? `<script>${openingScript}</script>${module}` : module)
             .replace('{{content}}', () => content ? renderToStaticMarkup(content) : '')
}
const pages = new Map([
  ['index.html', page(createElement(Opening, { t, boot: true }),
    'Play Netrunner online for free in your browser. Learn both sides in nine guided lessons, practice against AI, play a solo campaign or challenge a friend.')],
  ['pages/game.html', page(createElement(OpeningGame, { t }))],
])
for (const guide of guides) {
  const { title, intro } = guideCopy[guide]
  pages.set('pages/' + guide + '.html', page(createElement(PlayGuide, { guide }), intro, guideModule, guideTitle(title)))
}
// Compare the loaded shell and opening files independently of the server's
// release number. Backend-only changes don't require a browser refresh.
manifest.browser = createHash('sha256').update([...pages.values()].join('\n')).digest('hex')
await writeFile('public/manifest.json', JSON.stringify(manifest, null, 2))
await mkdir('public/pages', { recursive: true })
await writeFile('public/pages/language.js', guideScript.contents)
await writeFile('public/pages/guide.css', guideCss)
for (const [file, content] of pages)
  await writeFile('public/' + file, content.replace('{{browserHash}}', manifest.browser))
