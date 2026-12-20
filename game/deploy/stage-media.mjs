// The build exports only files intentionally served by the game. A walk of
// public/ would publish drafts, unused recordings and source illustrations.
import { createHash } from 'node:crypto'
import { writeFileSync } from 'node:fs'
import { mkdir, readFile, realpath, writeFile } from 'node:fs/promises'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { checkoutMediaPath, mediaEntries, objectName, preparedZoom } from '../server/mediaManifest.ts'
import { historicalArt } from '../server/historicalArt.ts'
import { systemArt } from '../server/systemArt.ts'
import { mediaPaths } from './media-paths.mjs'
import { prepareGrades } from './grade-frames.mjs'
import { prepareStock } from './prepare-stock.mjs'

// The inventory pairs thumbnails with HD faces. Visit HD faces separately
// so each size's translations reuse the renderer's one cached scan.
function* scanOrder(paths) {
  for (const hd of [false, true])
    for (const path of paths)
      if (path.startsWith('/historical/hd/') === hd) yield path
}

export async function stageMedia(output) {
  if (output) await mkdir(resolve(output, 'objects'), { recursive: true })
  const paths = mediaPaths()
  await prepareGrades()
  await prepareStock()
  const assets = []
  const index = {}, firstPath = new Map()
  for (const path of scanOrder(paths)) {
    const historical = path.startsWith('/historical/')
    const drawing = historical ? historicalArt(path) : systemArt.get(path)
    if (historical && !drawing) throw Error('Missing historical card face: ' + path)
    let bytes
    if (drawing) bytes = Buffer.from(drawing)
    else {
      const file = checkoutMediaPath(path)
      if (await realpath(file) !== file) throw Error('Invalid media source path ' + path)
      bytes = await readFile(file)
    }
    const entry = { path, sha256: createHash('sha256').update(bytes).digest('hex'), size: bytes.length }
    assets.push(entry)
    if (!output) continue
    const git = !drawing && !preparedZoom(path)
    const key = objectName(entry)
    if (!firstPath.has(key)) {
      // Compute the R2 cache validator while the SHA-256 input is in memory.
      // Preserve scan order so the handoff can compress adjacent translations.
      index[key] = { git, etag: createHash('md5').update(bytes).digest('hex') }
      firstPath.set(key, path)
      writeFileSync(resolve(output, 'objects', key), bytes)
    } else if (path < firstPath.get(key)) {
      // The publisher uses the first alias in the sorted manifest as its source.
      firstPath.set(key, path)
      index[key].git = git
    }
  }
  assets.sort((a, b) => a.path < b.path ? -1 : a.path > b.path ? 1 : 0)
  const manifest = JSON.stringify({ version: 1, assets }) + '\n'
  mediaEntries(manifest) // also verifies the declared hash in each printed card URL
  if (output) {
    await writeFile(resolve(output, 'media-manifest.json'), manifest)
    await writeFile(resolve(output, 'index.json'), JSON.stringify(index))
  }
  return manifest
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  if (process.argv.length !== 3) throw Error('Usage: stage-media.mjs EXPORT_DIRECTORY')
  const manifest = await stageMedia(process.argv[2])
  console.log('Exported', mediaEntries(manifest).length, 'media paths')
}
