// The build exports only files intentionally served by the game. A walk of
// public/ would publish drafts, unused recordings and source illustrations.
import { createHash } from 'node:crypto'
import { mkdir, readFile, realpath, writeFile } from 'node:fs/promises'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { checkoutMediaPath, mediaEntries, objectName } from '../server/mediaManifest.ts'
import { systemArt } from '../server/systemArt.ts'
import { mediaPaths } from './media-paths.mjs'
import { rulesMedia } from './rules-media.mjs'

export async function stageMedia(output, rules) {
  const { symbols } = rules ?? await rulesMedia()
  const paths = mediaPaths(symbols)
  if (output) await mkdir(resolve(output, 'objects'), { recursive: true })
  const assets = []
  for (const path of [...paths].sort()) {
    const drawing = systemArt.get(path)
    let bytes
    if (symbols.has(path)) bytes = symbols.get(path)
    else if (drawing) bytes = Buffer.from(drawing)
    else {
      const file = checkoutMediaPath(path)
      if (await realpath(file) !== file) throw Error('Invalid media source path ' + path)
      bytes = await readFile(file)
    }
    const entry = { path, sha256: createHash('sha256').update(bytes).digest('hex'), size: bytes.length }
    assets.push(entry)
    if (output) await writeFile(resolve(output, 'objects', objectName(entry)), bytes)
  }
  const manifest = JSON.stringify({ version: 1, assets }) + '\n'
  mediaEntries(manifest) // also verifies the declared hash in each printed card URL
  if (output) await writeFile(resolve(output, 'media-manifest.json'), manifest)
  return manifest
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  if (process.argv.length !== 3) throw Error('Usage: stage-media.mjs EXPORT_DIRECTORY')
  const manifest = await stageMedia(process.argv[2])
  console.log('Exported', mediaEntries(manifest).length, 'media paths')
}
