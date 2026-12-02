// The build exports only files intentionally served by the game. A walk of
// public/ would publish drafts, unused recordings and source illustrations.
import { createHash } from 'node:crypto'
import { mkdir, readFile, realpath, writeFile } from 'node:fs/promises'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { cards } from '../catalog.ts'
import { landmarks, prepJobs } from '../heist/model.ts'
import { mediaEntries, objectName, printedPath } from '../server/mediaManifest.ts'
import { systemArt } from '../server/systemArt.ts'
import { script } from '../story/recordedLines.ts'
import { fullArt } from '../ui/cards/cardArt.ts'
import { rulesMedia } from './rules-media.mjs'

export async function stageMedia(output) {
  const { symbols } = await rulesMedia()
  const paths = new Set([
    '/rain.svg', '/favicon.svg', '/favicon.ico', '/apple-touch-icon.png', '/trace-192.png', '/trace-512.png',
    '/trace-maskable.png', '/back-orbit.webp', '/back-koi.webp', '/credit.ttf', '/barlow-Barlow-Medium.ttf',
    '/barlowcondensed-BarlowCondensed-SemiBold.ttf', '/barlowcondensed-BarlowCondensed-BoldItalic.ttf',
    '/barlow-OFL.txt', '/barlowcondensed-OFL.txt',
    ...['safehouse-dawn', 'safehouse-dusk', 'underway', 'beanstalk', 'floodplain', 'river-dawn', 'river-dusk',
      ...[...prepJobs, ...landmarks, 'headquarters', 'homecoming'].map(job => 'site-' + job)]
      .map(name => '/heist-art/' + name + '.webp'),
    ...['ambulance', 'beads', 'beto', 'blink', 'bus', 'celia', 'clinic', 'cover', 'dispatch', 'handover',
      'iara', 'ice', 'link', 'live', 'luz-body', 'luz', 'poster', 'relay', 'street', 'workbench']
      .map(shot => '/cel-' + shot + '.webp'),
    ...[...script.keys()].map(key => '/voice/' + key + '.mp3'),
    ...systemArt.keys(),
    ...symbols.keys(),
  ])
  for (const card of Object.values(cards)) {
    for (const face of [card, ...card.faces]) {
      for (const path of [face.art, fullArt(face.art)]) {
        if (!printedPath.test(path)) throw Error('Invalid printed art path')
        paths.add(path)
      }
    }
  }
  if (output) await mkdir(resolve(output, 'objects'), { recursive: true })
  const assets = []
  for (const path of [...paths].sort()) {
    const drawing = systemArt.get(path)
    let bytes
    if (symbols.has(path)) bytes = symbols.get(path)
    else if (drawing) bytes = Buffer.from(drawing)
    else {
      const file = resolve(import.meta.dirname, '..', (path.startsWith('/art/') ? '../library' : 'public') + path)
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
