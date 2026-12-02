import { createHash } from 'node:crypto'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { basename, dirname, extname, join } from 'node:path'
import cards from '../data/cards.json' with { type: 'json' }
import { fullArt } from '../ui/cards/cardArt.ts'

const [source, destination] = process.argv.slice(2)
const paths = new Set()
for (const card of cards) {
  for (const face of [card, ...card.faces]) {
    paths.add(face.art)
    paths.add(fullArt(face.art))
  }
}
for (const path of paths) {
  const object = /^\/art\/objects\/(([0-9a-f]{2})\/\2[0-9a-f]{62}\.(?:jpg|png|webp))$/.exec(path)
  if (!object) throw Error('Invalid art path: ' + path)
  const bytes = await readFile(join(source, object[1]))
  if (createHash('sha256').update(bytes).digest('hex') !== basename(path, extname(path)))
    throw Error('Art bytes do not match the content-addressed path: ' + path)
  const target = join(destination, object[1])
  await mkdir(dirname(target), { recursive: true })
  await writeFile(target, bytes)
}
console.log('Packaged', paths.size, 'catalog images')
