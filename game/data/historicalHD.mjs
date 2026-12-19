// Offline authoring only. Requires macOS 26+, Apple Silicon, Xcode command line
// tools, pkg-config and libwebp. No Apple code, model or SDK ships with the game.
// Model output can vary slightly between runs. Pin the actual bytes in the index.
// Generate bases for historicalDetail.cpp in a separate directory. Omit
// the codes for the whole library. Never overwrite reviewed restorations.
// node --experimental-strip-types data/historicalHD.mjs --preview /tmp/cards 01001 09001-1
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { cards, historicalIds } from '../catalog.ts'
import { checkoutMediaPath, printedPath } from '../server/mediaManifest.ts'
import reprints from './reprintSources.json' with { type: 'json' }

const here = import.meta.dirname
const args = process.argv.slice(2)
if (args[0] !== '--preview' || !args[1]) throw Error('Expected --preview output_directory [code ...]')
const filters = new Set(args.slice(2))
const published = join(here, '../public/historical-hd')
const output = resolve(args[1])
if (output === published || output === here) throw Error('Use a separate preview directory')
const digest = path => createHash('sha256').update(readFileSync(path)).digest('hex')
const sources = new Map()
function add(key, art) {
  if (filters.size && !filters.has(key)) return
  if (sources.has(key) || !/^\d{5}(-\d+)?$/.test(key)) throw Error('Invalid face ' + key)
  const sha = printedPath.exec(art)?.[2]
  const path = checkoutMediaPath(art)
  if (!sha || digest(path) !== sha) throw Error('Invalid source ' + key)
  sources.set(key, { path, sha })
}
for (const id of historicalIds) {
  const card = cards[id]
  if (!card) continue
  for (const [i, face] of [card, ...card.faces].entries()) {
    const key = card.code + (i ? '-' + i : '')
    add(key, face.art)
  }
}
for (const [code, scan] of Object.entries(reprints))
  if (!scan.large) add(code, scan.art)
for (const key of filters) if (!sources.has(key)) throw Error('Unknown face ' + key)
if (!sources.size) throw Error('No historical scans found')

const work = mkdtempSync(join(tmpdir(), 'historical-hd-'))
try {
  const binary = join(work, 'upscale')
  const libraries = ['Foundation', 'CoreImage', 'VideoToolbox', 'CoreMedia', 'CoreVideo', 'CoreGraphics']
  const webp = execFileSync('pkg-config', ['--libs', '--cflags', 'libwebp'], { encoding: 'utf8' })
  execFileSync('xcrun', ['clang', '-O2', '-fobjc-arc', '-mmacosx-version-min=26.0',
    ...libraries.flatMap(name => ['-framework', name]), ...webp.trim().split(/\s+/),
    join(here, 'historicalHD.m'), '-o', binary], { stdio: 'inherit' })

  const keys = [...sources.keys()].sort()
  const file = key => join(work, key + '.webp')
  // One session at a time. Limit argv size even in deep checkout paths.
  for (let i = 0; i < keys.length; i += 300) {
    const batch = keys.slice(i, i + 300)
    execFileSync(binary, batch.flatMap(key => [sources.get(key).path, file(key)]), { stdio: 'inherit' })
    console.log(`Upscaled ${i + batch.length} of ${keys.length} faces`)
  }

  const lines = keys.map(key => '  ' + JSON.stringify(key) + ': ' +
    JSON.stringify({ source: sources.get(key).sha, hd: digest(file(key)) }))
  mkdirSync(output, { recursive: true })
  for (const key of keys) copyFileSync(file(key), join(output, key + '.webp'))
  writeFileSync(join(output, 'historicalHD.json'), '{\n' + lines.join(',\n') + '\n}\n')
} finally {
  rmSync(work, { recursive: true, force: true })
}
