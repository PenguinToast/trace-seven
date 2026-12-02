import { rulingChecks } from './rulingChecks.mjs'
import { build } from 'esbuild-wasm'
import { createHash } from 'node:crypto'
import { readFile, writeFile, readdir, access } from 'node:fs/promises'
import { advanceable, assetTriggers, breakerRates, icePreview, supported } from './registry.ts'
import { cards, formats, validate } from './catalog.ts'
import { printedEmphasis } from './ui/cards/printedEmphasis.ts'
import { fullArt } from './ui/cards/cardArt.ts'
import { library } from './lists.ts'
import { storyVersion, chapterCount } from './story/index.ts'
import { version, replaySchema } from './version.ts'

for (const id of supported) if (!cards[id]) throw Error('Unknown card ' + id)
for (const c of Object.values(cards)) {
  if (!supported.has(c.id)) throw Error('No rules module for ' + c.id)
  for (const face of [c, ...c.faces]) {
    const large = fullArt(face.art)
    if (large === face.art) throw Error('Missing full-size art for ' + face.title)
    await access('../library' + face.art)
    await access('../library' + large)
  }
}
for (const d of Object.values(library)) {
  const failures = validate(d)
  if (failures.length) throw Error(d.name + ' · ' + failures.join(', '))
}

// Keep the large card programs on the server. The client gets the ID index and public asset and encounter data.
const index = Object.fromEntries([...supported].map((id) => [id, []]))
const source = JSON.parse(await readFile('../library/raw/netrunnerdb-rulings.json', 'utf8')).data
const rows = JSON.parse(await readFile('../reference/rulings-index.json', 'utf8')).rows
const { cases, exceptions, missing } = await rulingChecks(rows.filter((r) => cards[r.card_id]))
for (const row of rows) {
  if (!cards[row.card_id]) continue
  let value = source[row.source_row - 1].ruling
  value = value
    .replace(/<span class="icon icon-([\w-]+)">/g, '[$1]')
    .replace(/<[^>]*>/g, '')
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .replace(/^####.*$/gm, '')
    .replace(/^> */gm, '')
    .replace(/\*\*/g, '')
    .trim()
  ;(index[row.card_id] ??= []).push({
    row: row.source_row,
    verified: row.nsg_rules_team_verified,
    value,
    tests: cases[row.source_row]?.map((t) => t.label),
    exception: exceptions[row.source_row],
  })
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
  rulings: Object.values(index).flat().length,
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
const printings = JSON.parse(await readFile('../library/raw/netrunnerdb-cards.json', 'utf8')).data
await build({
  entryPoints: ['main.tsx'],
  bundle: true,
  external: ['*.jpg', '*.webp', '*.ttf', '*.svg'],
  outfile: 'public/game.js',
  jsx: 'automatic',
  format: 'esm',
  platform: 'browser',
  target: 'es2022',
  minify: true,
  define: {
    'process.env.NODE_ENV': '"production"',
    CARD_EMPHASIS: JSON.stringify(printedEmphasis(cards, printings)),
  },
  plugins: [
    {
      name: 'catalog',
      setup(b) {
        b.onLoad({ filter: /\/registry\.ts$/ }, () => ({
          contents: [
            'export const supported=new Set(' + JSON.stringify([...supported]) + ')',
            'export const assetTriggers=' + JSON.stringify(assetTriggers),
            'export const advanceable=new Set(' + JSON.stringify([...advanceable]) + ')',
            'export const icePreview=' + JSON.stringify(icePreview),
            'export const breakerRates=' + JSON.stringify(breakerRates),
          ].join('\n'),
        }))
      },
    },
  ],
})

let html = await readFile('index.html', 'utf8')
for (const extension of ['js', 'css']) {
  const bundle = await readFile(`public/game.${extension}`)
  const hash = createHash('sha256').update(bundle).digest()
  html = html.replace(`{{${extension}Hash}}`, hash.toString('hex'))
             .replace(`{{${extension}Integrity}}`, hash.toString('base64'))
}
// Compare the loaded shell and both bundles independently of the server's
// release number. Backend-only changes don't require a browser refresh.
manifest.browser = createHash('sha256').update(html).digest('hex')
await writeFile('public/manifest.json', JSON.stringify(manifest, null, 2))
await writeFile('public/index.html', html.replace('{{browserHash}}', manifest.browser))
