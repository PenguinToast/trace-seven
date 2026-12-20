// Run from game/ with libjpeg-turbo and libwebp. System Update 2021 has
// low-resolution scans. The library includes native 750px printings with
// matching faction emblems and influence tracks in Gateway and Ashes.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'

const load = file => JSON.parse(readFileSync(file, 'utf8'))
const reprints = load('data/reprintSources.json')
const modern = load('data/cards.json').sort((a, b) => a.code.localeCompare(b.code))
const stock = modern.filter(c => c.code.startsWith('30'))
const cards = new Map(load('data/historicalCards.json').map(c => [c.id, c]))
const sources = new Map(load('../library/art/manifest.json').images
  .filter(i => i.face === 'front' && i.size === 'xlarge' && i.status === 'present')
  .map(i => [i.printing_id, '/art/' + i.path]))

// Read only content-addressed, original scans. Never write to the library.
const compact = new Map()
function scan(art, hd) {
  if (!hd && compact.has(art)) return compact.get(art)
  const path = '../library' + art
  const hash = createHash('sha256').update(readFileSync(path)).digest('hex')
  if (!art.includes('/' + hash + '.')) throw Error('Wrong source ' + art)
  const ppm = hd
    ? execFileSync('dwebp', [path, '-quiet', '-ppm', '-o', '-'], { maxBuffer: 3000000 })
    : execFileSync('djpeg', ['-rgb', path])
  const header = hd ? 'P6\n750 1050\n255\n' : 'P6\n300 420\n255\n'
  if (ppm.toString('ascii', 0, header.length) !== header ||
    ppm.length - header.length !== 3 * (hd ? 750 * 1050 : 300 * 420)) throw Error('Wrong geometry ' + art)
  const pixels = ppm.subarray(header.length)
  if (!hd) compact.set(art, pixels)
  return pixels
}

// Reject any differing pips, text or frame geometry. Allow only a small
// JPEG coding difference where an adjacent block contains different ink.
function matches(a, b, [x, y, w, h], max, mean) {
  let sum = 0, channels = 0
  for (let j = Math.floor(y / 2.5); j < (y + h) / 2.5; j++) {
    for (let i = Math.floor(x / 2.5); i < (x + w) / 2.5; i++) {
      for (let c = 0; c < 3; c++) {
        const p = (300 * j + i) * 3 + c
        const diff = Math.abs(a[p] - b[p])
        if (diff > max) return false
        sum += diff
        channels++
      }
    }
  }
  return sum / channels <= mean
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
const tracks = [...stock, ...modern.filter(c => ['26051', '26052', '26108'].includes(c.code))]
const track = c => c.type === 'ice' ? 'ice' : c.side

// Influence tracks have five sockets, filled from the bottom. Check
// the bright spot in each on both the actual reprint and the HD donor.
function checkPips(scan, scale, code, card) {
  const [x, y] = { runner: [282, 309], ice: [277, 319], corp: [20, 328] }[track(card)]
  for (let i = 0; i < 5; i++) {
    const p = 3 * (300 * scale * Math.round((y + 13.8 * i) * scale) + Math.round(x * scale))
    const brightness = (scan[p] + scan[p + 1] + scan[p + 2]) / 3
    if (5 - i <= card.influence ? brightness < 170 : brightness > 130) {
      throw Error('Wrong influence at ' + code + ' socket ' + i)
    }
  }
}

function influence(code, art, card) {
  const kind = track(card)
  const original = scan(art, false)
  checkPips(original, 1, code, card)
  // The bar is opaque. Prefer the same faction and match the entire
  // strip. If adjacent art affects its edges, use a narrower interior.
  const candidates = tracks.filter(s => track(s) === kind && s.influence === card.influence &&
    s.type !== 'agenda' && s.type !== 'identity')
    .sort((a, b) => Number(b.faction === card.faction) - Number(a.faction === card.faction))
  const boxes = {
    runner: [[695, 763, 25, 167]],
    ice: [[685, 790, 25, 165], [688, 793, 19, 159]],
    corp: [[40, 810, 25, 167], [43, 813, 19, 159]],
  }
  for (const box of boxes[kind]) {
    const donor = candidates.find(s => matches(original, scan(s.art, false), box, 34, 3.8))
    if (!donor) continue
    const key = donor.code + '/pips/' + box[2]
    if (!plates[key]) {
      const pixels = scan(sources.get(donor.code), true)
      checkPips(pixels, 2.5, donor.code, card)
      plates[key] = { influence: card.influence, codes: [], box, webp: emblem(pixels, box) }
    }
    plates[key].codes.push(code)
    return
  }
  throw Error('Missing influence track at ' + code)
}

for (const [code, { id, art }] of Object.entries(reprints)) {
  if (!code.startsWith('31')) continue
  const card = cards.get(id)
  const { side, type, faction } = card
  if (type !== 'identity' && type !== 'agenda') influence(code, art, card)
  if (faction.startsWith('neutral_')) continue
  const match = stock.find(s => s.faction === faction && s.type === type)
  if (!match || !sources.has(match.code)) throw Error('Missing source for ' + code)
  // Native coordinates. Footer crops exclude both the influence pips
  // and credit line. Corp identity and ice logos border different art.
  // Only use their opaque centers, allowing for JPEG ringing there.
  const nearArt = side === 'corp' && (type === 'identity' || type === 'ice')
  const box = side === 'runner'
    ? type === 'identity' ? [610, 3, 140, 139] : [680, 930, 60, 60]
    : code === '31070' ? [18, 27, 88, 52]
    : type === 'identity' ? [28, 28, 82, 49]
    : type === 'ice' ? [680, 958, 40, { haas_bioroid: 62, jinteki: 47, nbn: 44, weyland_consortium: 49 }[faction]]
    : type === 'operation' && faction === 'haas_bioroid' ? [8, 990, 82, 59]
    : [8, 980, 82, 69]
  const crop = [...box]
  // The Weyland logo sits 3 native pixels lower in System Update.
  // Pin these two scans so the offset cannot be reused on other art.
  if (code === '31070') {
    if (art !== '/art/objects/46/46bf9962c21c61648c1b3d3371e182b7484777d807b3129b94766aab67753a83.jpg' ||
        match.art !== '/art/objects/c2/c2c19a27cb003153d83d32c729291aeb07ba9de4b26c5e0fa41b6f8910431775.jpg') {
      throw Error('Weyland identity changed')
    }
    scan(art, false)
    scan(match.art, false)
    crop[1] -= 3
  } else if (!matches(scan(art, false), scan(match.art, false), box, nearArt ? 18 : 5, nearArt ? 1.8 : 0.11)) {
    throw Error('Different emblem at ' + code)
  }
  plates[match.code] ??= { codes: [], box, webp: emblem(scan(sources.get(match.code), true), crop) }
  plates[match.code].codes.push(code)
}
writeFileSync(new URL('./reprintEmblems.json', import.meta.url), JSON.stringify(plates, null, 2) + '\n')
