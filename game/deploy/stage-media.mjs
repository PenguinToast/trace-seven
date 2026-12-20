// Only paths intentionally served by the game belong in the manifest.
import { createHash, createHmac } from 'node:crypto'
import { readFileSync, realpathSync, writeFileSync } from 'node:fs'
import { mkdir, readFile, rename, writeFile } from 'node:fs/promises'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { checkoutMediaPath, mediaEntries, objectName } from '../server/mediaManifest.ts'
import { faceRecord, verifiedFace, verifiedImage } from '../server/archiveFaces.ts'

export function readMedia(path) {
  if (path.startsWith('/historical/')) return verifiedFace(path)
  const file = checkoutMediaPath(path)
  if (realpathSync.native(file) !== file) throw Error('Invalid media source path ' + path)
  const bytes = readFileSync(file)
  return { bytes, sha256: createHash('sha256').update(bytes).digest('hex') }
}

// A disposable BuildKit cache stores lengths and ETags from verified SVGs.
// Only accept records written by the same immutable decoder layer. Losing
// either the cache or its local authentication key forces a cold check.
async function faceCache(file, key) {
  if (key.length !== 32) throw Error('Invalid media cache key')
  const sign = data => createHmac('sha256', key).update(data).digest('hex')
  let previous = {}
  try {
    const raw = await readFile(file, 'utf8')
    const data = raw.slice(64)
    if (sign(data) === raw.slice(0, 64)) previous = JSON.parse(data)
  } catch (e) {
    if (e.code !== 'ENOENT') throw e
  }
  const current = {}, checked = new Set()
  let hits = 0, misses = 0
  return {
    lookup(path) {
      const { printing, digest, parts } = faceRecord(path)
      const group = current[printing] ??= {}
      const cached = previous[printing]?.[path]
      if (cached) {
        // A printing pins its source images by digest. Check their actual
        // bytes once across all languages, sizes and printings.
        for (let i = 1; i < parts.length; i += 2) {
          if (!checked.has(parts[i])) {
            verifiedImage(parts[i])
            checked.add(parts[i])
          }
        }
        hits++
        group[path] = cached
      } else {
        const { bytes } = verifiedFace(path)
        group[path] = { size: bytes.length, etag: fingerprint(bytes) }
        misses++
      }
      return { sha256: digest, ...group[path] }
    },
    async save() {
      // Replace the previous catalog so obsolete records never accumulate.
      const data = JSON.stringify(current)
      await writeFile(file + '.tmp', sign(data) + data)
      await rename(file + '.tmp', file)
      console.log(`Verified archive: ${hits} faces reused, ${misses} reconstructed.`)
    },
  }
}

const fingerprint = bytes => createHash('md5').update(bytes).digest('hex')

// Local builds need only the manifest. CI exports metadata and reconstructs
// needed objects on demand. Only explicit offline images write the full tree.
export async function stageMedia(paths, output, cache) {
  if (output) await mkdir(cache ? output : resolve(output, 'objects'), { recursive: true })
  const assets = []
  const index = {}, firstPath = new Map()
  for (const path of paths) {
    const git = !path.startsWith('/historical/')
    const { bytes, sha256, size = bytes.length, etag } = cache && !git
      ? cache.lookup(path) : readMedia(path)
    const entry = { path, sha256, size }
    assets.push(entry)
    if (!output) continue
    const key = objectName(entry)
    if (!firstPath.has(key)) {
      // Preserve scan order for compression across adjacent translations.
      index[key] = { git, etag: etag ?? fingerprint(bytes) }
      firstPath.set(key, path)
      if (!cache) writeFileSync(resolve(output, 'objects', key), bytes)
    } else if (path < firstPath.get(key)) {
      // The publisher uses the first alias in the sorted manifest as its source.
      firstPath.set(key, path)
      index[key].git = git
    }
  }
  assets.sort((a, b) => a.path < b.path ? -1 : a.path > b.path ? 1 : 0)
  const manifest = JSON.stringify({ version: 1, assets }) + '\n'
  mediaEntries(manifest) // includes the declared hash in each printed card URL
  if (output) {
    await writeFile(resolve(output, 'media-manifest.json'), manifest)
    await writeFile(resolve(output, 'index.json'), JSON.stringify(index))
  }
  if (cache) await cache.save()
  return manifest
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  if (![4, 6].includes(process.argv.length)) throw Error('Usage: stage-media.mjs PATH_LIST EXPORT_DIRECTORY [CACHE_FILE KEY_FILE]')
  const [list, output, file, key] = process.argv.slice(2)
  const paths = JSON.parse(await readFile(list, 'utf8'))
  await stageMedia(paths, output, file && await faceCache(file, await readFile(key)))
  console.log('Exported', paths.length, 'media paths')
}
