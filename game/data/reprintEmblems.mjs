// Run from game/ with libjpeg-turbo and libwebp. System Update 2021 has
// low-resolution scans. Its Runner faction emblems are identical to those
// on System Gateway, which has high-resolution artwork in this checkout.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'

const load = file => JSON.parse(readFileSync(file, 'utf8'))
const reprints = load('data/reprintSources.json')
const stock = load('data/cards.json').filter(c => c.code.startsWith('30')).sort((a, b) => a.code.localeCompare(b.code))
const cards = new Map(load('data/historicalCards.json').map(c => [c.id, c]))
const sources = new Map(load('../library/art/manifest.json').images
  .filter(i => i.face === 'front' && i.size === 'xlarge' && i.status === 'present')
  .map(i => [i.printing_id, '/art/' + i.path]))

// Read only content-addressed, original scans. Never write to the library.
function scan(art, hd) {
  const path = '../library' + art
  const hash = createHash('sha256').update(readFileSync(path)).digest('hex')
  if (!art.includes('/' + hash + '.')) throw Error('Wrong source ' + art)
  const ppm = hd
    ? execFileSync('dwebp', [path, '-quiet', '-ppm', '-o', '-'], { maxBuffer: 3000000 })
    : execFileSync('djpeg', ['-rgb', path])
  const header = hd ? 'P6\n750 1050\n255\n' : 'P6\n300 420\n255\n'
  if (ppm.toString('ascii', 0, header.length) !== header ||
    ppm.length - header.length !== 3 * (hd ? 750 * 1050 : 300 * 420)) throw Error('Wrong geometry ' + art)
  return ppm.subarray(header.length)
}

// Reject any differing pips, text or frame geometry. Allow only a small
// JPEG coding difference where an adjacent block contains different ink.
function check(a, b, [x, y, w, h], code) {
  let sum = 0, channels = 0
  for (let j = Math.floor(y / 2.5); j < (y + h) / 2.5; j++) {
    for (let i = Math.floor(x / 2.5); i < (x + w) / 2.5; i++) {
      for (let c = 0; c < 3; c++) {
        const p = (300 * j + i) * 3 + c
        const diff = Math.abs(a[p] - b[p])
        if (diff > 5) throw Error('Different emblem at ' + code + ' ' + i + ',' + j)
        sum += diff
        channels++
      }
    }
  }
  if (sum / channels > 0.11) throw Error('Different frame colors at ' + code)
}

function emblem(source, [x, y, w, h]) {
  const pixels = Buffer.alloc(w * h * 4)
  for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) {
    const a = ((y + j) * 750 + x + i) * 3, b = (j * w + i) * 4
    source.copy(pixels, b, a, a + 3)
    // Blend only the perimeter into the existing frame, leaving the
    // emblem itself opaque and unmodified at its native scale.
    const t = Math.min(1, Math.min(i, j, w - i - 1, h - j - 1) / 5)
    pixels[b + 3] = Math.round(255 * t * t * (3 - 2 * t))
  }
  const header = 'P7\nWIDTH ' + w + '\nHEIGHT ' + h + '\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n'
  return execFileSync('cwebp', ['-quiet', '-lossless', '-o', '-', '--', '-'],
    { input: Buffer.concat([Buffer.from(header), pixels]) }).toString('base64')
}

const plates = {}
for (const [code, { id, art }] of Object.entries(reprints)) {
  if (!code.startsWith('31')) continue
  const { side, type, faction } = cards.get(id)
  if (side !== 'runner' || faction === 'neutral_runner') continue
  const match = stock.find(s => s.faction === faction && s.type === type)
  if (!match || !sources.has(match.code)) throw Error('Missing source for ' + code)
  // Native pixel bounds. The lower emblem starts below the final
  // influence pip and ends above the credit line.
  const box = type === 'identity' ? [610, 3, 140, 139] : [680, 930, 60, 60]
  check(scan(art, false), scan(match.art, false), box, code)
  plates[match.code] ??= { codes: [], box, webp: emblem(scan(sources.get(match.code), true), box) }
  plates[match.code].codes.push(code)
}
writeFileSync(new URL('./reprintEmblems.json', import.meta.url), JSON.stringify(plates, null, 2) + '\n')
