import { createHash } from 'node:crypto'
import sharp from 'sharp'
import { cards, historicalIds } from '../../catalog.ts'
import reprints from '../reprintSources.json' with { type: 'json' }
import { frameGrade, frameMask, matchInk } from '../../server/frameColor.ts'
import { gradedFile, historicalSource } from '../../server/historicalArt.ts'
import { preparePrints } from './print-cache.mjs'

// Render only the frame mask in SVG. Work at the native scan resolution,
// before applying the trim shared by the illustration and the vector ink.
async function grade({ ink, mask, sha, large, code }, [bytes]) {
  if (createHash('sha256').update(bytes).digest('hex') !== sha)
    throw Error('Incorrect historical scan: ' + code)
  const { data, info } = await sharp(bytes).raw().toBuffer({ resolveWithObject: true })
  const { width, height, channels } = info
  if (channels !== 3) throw Error('Expected opaque RGB scan: ' + code)
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" ` +
    `viewBox="0 0 300 419" preserveAspectRatio="none">${mask}</svg>`
  const weights = await sharp(Buffer.from(svg)).extractChannel(0).raw().toBuffer()
  const pixels = new Uint8ClampedArray(data)
  matchInk(pixels, ink)
  for (let i = 0; i < weights.length; i++) {
    const fraction = weights[i] / 255
    if (fraction === 1) continue
    for (let j = 3 * i; j < 3 * i + 3; j++)
      pixels[j] = data[j] + fraction * (pixels[j] - data[j])
  }
  return sharp(Buffer.from(pixels.buffer), { raw: { width, height, channels } })
    .webp({ quality: large ? 95 : 93 }).toBuffer()
}

export async function prepareGrades() {
  const jobs = []
  function add(c, code, art) {
    const ink = frameGrade(c, code)
    if (!ink) return
    const mask = frameMask(c, code)
    for (const large of [false, true]) {
      const { path, sha } = historicalSource(art, code, large)
      jobs.push({ sources: [path], output: gradedFile(code, large), key: JSON.stringify([sha, ink, mask]),
        sha, ink, mask, code, large })
    }
  }
  for (const id of historicalIds) {
    const c = cards[id]
    if (!c) continue
    add(c, c.code, c.art)
    c.faces.forEach((face, i) => add({ ...c, ...face }, c.code + '/' + (i + 1), face.art))
  }
  for (const [code, { id, art }] of Object.entries(reprints)) add(cards[id], code, art)
  await preparePrints('grade', jobs, [new URL(import.meta.url), new URL('../../server/frameColor.ts', import.meta.url)], grade)
}
