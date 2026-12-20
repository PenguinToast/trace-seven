// Expensive raster processing belongs to the media build, never a request.
// The checkout and BuildKit each retain only the current image per path.
import { createHash, randomUUID } from 'node:crypto'
import { mkdir, readFile, realpath, rename, writeFile } from 'node:fs/promises'
import { availableParallelism } from 'node:os'
import { dirname, relative, resolve, sep } from 'node:path'
import sharp from 'sharp'

const base = resolve(import.meta.dirname, '../.print-cache')
const hash = bytes => createHash('sha256').update(bytes).digest('hex')

async function read(path) {
  if (await realpath(path) !== path) throw Error('Invalid print source: ' + path)
  return readFile(path)
}
async function cached(path) {
  try { return await read(path) }
  catch (err) { if (err.code !== 'ENOENT') throw err }
}
async function store(path, bytes) {
  const file = path + '.' + randomUUID()
  await writeFile(file, bytes, { flag: 'wx' })
  await rename(file, path)
}

export async function preparePrints(group, jobs, recipes, draw) {
  const indexPath = resolve(base, group + '.json')
  const version = hash(JSON.stringify([
    process.platform, process.arch, sharp.versions,
    ...(await Promise.all(recipes.map(url => readFile(url)))).map(hash),
  ]))
  for (const dir of new Set(jobs.map(job => dirname(job.output)))) {
    if (!dir.startsWith(base + sep)) throw Error('Invalid print cache path')
    await mkdir(dir, { recursive: true })
    if (await realpath(dir) !== dir) throw Error('Invalid print cache directory')
  }
  const previous = JSON.parse(await cached(indexPath) ?? '{}')
  const index = Object.create(null)
  let next = 0, updated = 0
  async function work() {
    while (next < jobs.length) {
      const job = jobs[next++]
      const id = relative(base, job.output)
      const inputs = await Promise.all(job.sources.map(read))
      const key = hash(JSON.stringify([version, id, job.key, inputs.map(hash)]))
      const stamp = previous[id]
      if (stamp?.[0] === key) {
        const bytes = await cached(job.output)
        if (bytes && hash(bytes) === stamp[1]) {
          index[id] = stamp
          continue
        }
      }
      const bytes = await draw(job, inputs)
      await store(job.output, bytes)
      index[id] = [key, hash(bytes)]
      updated++
    }
  }
  await Promise.all(Array.from({ length: Math.min(6, availableParallelism()) }, work))
  if (updated || Object.keys(previous).length !== jobs.length)
    await store(indexPath, JSON.stringify(index))
  console.log('Prepared', updated, 'of', jobs.length, group, 'images')
}
