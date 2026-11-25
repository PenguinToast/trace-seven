import { copyFile, mkdir } from 'node:fs/promises'
import { dirname, join } from 'node:path'
import { cards } from '../catalog.ts'
import { fullArt } from '../ui/cards/cardArt.ts'

const [source, destination] = process.argv.slice(2)
const paths = new Set()
for (const card of Object.values(cards)) {
  for (const face of [card, ...card.faces]) {
    paths.add(face.art)
    paths.add(fullArt(face.art))
  }
}
for (const path of paths) {
  const object = /^\/art\/objects\/(([0-9a-f]{2})\/\2[0-9a-f]{62}\.(?:jpg|png|webp))$/.exec(path)
  if (!object) throw Error('Invalid art path: ' + path)
  const target = join(destination, object[1])
  await mkdir(dirname(target), { recursive: true })
  await copyFile(join(source, object[1]), target)
}
console.log('Packaged', paths.size, 'catalog images')
