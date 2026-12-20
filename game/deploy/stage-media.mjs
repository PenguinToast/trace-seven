// The build exports only files intentionally served by the game. A walk of
// public/ would publish drafts, unused recordings and source illustrations.
import { createHash } from 'node:crypto'
import { writeFileSync } from 'node:fs'
import { mkdir, readFile, realpath, writeFile } from 'node:fs/promises'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { checkoutMediaPath, mediaEntries, objectName } from '../server/mediaManifest.ts'
import { verifiedFace } from '../server/archiveFaces.ts'

export async function stageMedia(paths, output) {
  if (output) await mkdir(resolve(output, 'objects'), { recursive: true })
  const assets = []
  const index = {}, firstPath = new Map()
  // Both sizes and all languages of a printing share an archive record.
  // Keep them together to read it once. No image processing belongs here.
  for (const path of paths) {
    const historical = path.startsWith('/historical/')
    let bytes, sha256
    if (historical) ({ bytes, sha256 } = verifiedFace(path))
    else {
      const file = checkoutMediaPath(path)
      if (await realpath(file) !== file) throw Error('Invalid media source path ' + path)
      bytes = await readFile(file)
      sha256 = createHash('sha256').update(bytes).digest('hex')
    }
    const entry = { path, sha256, size: bytes.length }
    assets.push(entry)
    if (!output) continue
    const git = !historical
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
  // browserPrintings checks the stock pairs against this manifest on
  // every browser build, including when BuildKit reuses the media export.
  if (output) {
    await writeFile(resolve(output, 'media-manifest.json'), manifest)
    await writeFile(resolve(output, 'index.json'), JSON.stringify(index))
  }
  return manifest
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  if (process.argv.length !== 4) throw Error('Usage: stage-media.mjs PATH_LIST EXPORT_DIRECTORY')
  const paths = JSON.parse(await readFile(process.argv[2], 'utf8'))
  await stageMedia(paths, process.argv[3])
  console.log('Exported', paths.length, 'media paths')
}
