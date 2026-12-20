// Explicit authoring step. Ordinary builds only read the published sheets.
import { writeFile } from 'node:fs/promises'
import { systemArt } from '../../server/systemArt.ts'
import { checkoutMediaPath } from '../../server/mediaManifest.ts'

for (const [path, svg] of systemArt) {
  if (!/^\/heist-art\/[\w-]+\.svg$/.test(path)) throw Error('Unexpected Heist face: ' + path)
  await writeFile(checkoutMediaPath(path), svg)
}
