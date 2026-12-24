// Reproduce the release's split browser scripts without writing public assets.
import { readFile } from 'node:fs/promises'
import { mediaEntries } from '../server/mediaManifest.ts'
import { BrowserMaps } from '../ui/browserMaps.ts'
import { bundleBrowser } from '../ui/bundle.ts'

const frames = process.argv.slice(2)
if (!frames.length || !frames.every(frame => /^[a-f0-9]{12,64}:[1-9]\d*:[1-9]\d*$/.test(frame)))
  throw Error('Usage: node --experimental-strip-types maintenance/symbolicate.mjs MODULE_HASH:LINE:COLUMN [...]')

const maps = new BrowserMaps()
const entries = mediaEntries(await readFile('media-manifest.json', 'utf8'))
const index = JSON.parse(await readFile('public/rulings.json', 'utf8'))
await bundleBrowser(entries, { entryPoints: ['main.tsx'] }, index, maps)
for (const frame of frames) {
  const [hash, line, column] = frame.split(':')
  try {
    console.log(frame, maps.resolve(hash, Number(line), Number(column)))
  } catch (error) {
    console.error(frame, error.message)
    process.exitCode = 1
  }
}
