// Rebuild the historical SVG paper plates from this checkout's NetrunnerDB
// library. Requires djpeg (libjpeg-turbo) and cwebp, only at authoring time.
// No source scan is modified. Matching printings expose different portions
// of the same faction watermark, colour transitions and paper grain.
import { execFileSync } from 'node:child_process'
import { writeFileSync, mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { cards, historicalIds } from '../catalog.ts'
import { runnerFrame } from '../server/runnerPrintFrame.ts'
import { corpFrame } from '../server/corpPrintFrame.ts'
import { reprintFrame } from '../server/reprintFrame.ts'
import { frameGrade } from '../server/frameColor.ts'
import { scanFits } from '../server/printDetails/scanFit.ts'
import sources from './reprintSources.json' with { type: 'json' }
import { checkoutMediaPath } from '../server/mediaManifest.ts'

const width = 300, height = 419
const groups = new Map()
const reprints = process.argv.includes('--reprints')
if (reprints) for (const [code, {id, art, large}] of Object.entries(sources)) {
  const c = cards[id], frame = reprintFrame(c, code)
  const key = [code.slice(0, 2), c.type, c.faction, frame.title.box[1]].join('/')
  if (!groups.has(key)) groups.set(key, [])
  groups.get(key).push({ code, frame, art: code.startsWith('32') ? large : art, grade: frameGrade(c, code) })
}
else for (const id of historicalIds) {
  const c = cards[id]
  if (!c) continue
  for (const [i, face] of [c, ...c.faces].entries()) {
    const code = c.code + (i ? '/' + i : '')
    const frame = (c.side === 'corp' ? corpFrame : runnerFrame)(c, code)
    const key = [c.type, c.faction, frame.title.box[1]].join('/')
    if (!groups.has(key)) groups.set(key, [])
    groups.get(key).push({ code, frame, art: face.art, grade: frameGrade(c, code) })
  }
}

// Bring each contributor into the same sRGB palette before combining it
// with other printings. Use the same interpolation and clipping as the SVG.
function matchInk(rgb, ink) {
  if (!ink) return
  if (ink.length === 12) {
    for (let i = 0; i < rgb.length; i += 3) {
      const r = rgb[i], g = rgb[i + 1], b = rgb[i + 2]
      for (let j = 0; j < 12; j += 4)
        rgb[i + j / 4] = r * ink[j] + g * ink[j + 1] + b * ink[j + 2] + 255 * ink[j + 3]
    }
  } else {
    const ramps = [0, 9, 18].map(start => Array.from({ length: 256 }, (_, value) => {
      const x = 8 * value / 255, j = start + Math.floor(x)
      return 255 * (ink[j] + (x % 1) * (ink[start + Math.ceil(x)] - ink[j]))
    }))
    for (let i = 0; i < rgb.length; i++) rgb[i] = ramps[i % 3][rgb[i]]
  }
}

// The orange and green booster watermarks are dark enough to look
// like letters after resampling. Gather uninked samples at the native
// resolution, where the paper always has one bright channel.
function boosterPaper(path, red) {
  const ppm = execFileSync('dwebp', [path, '-quiet', '-ppm', '-o', '-'], { maxBuffer: 3000000 })
  const header = 'P6\n750 1050\n255\n'
  if (ppm.toString('ascii', 0, header.length) !== header) throw Error('Unexpected booster scan')
  const src = ppm.subarray(header.length)
  const rgb = new Float32Array(width * height * 3), counts = new Uint8Array(width * height)
  for (let y = 1; y < 1049; y++) for (let x = 1; x < 749; x++) {
    const i = 3 * (750 * y + x)
    // Leave a margin around the old ink to exclude antialiasing.
    let clean = true
    for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) {
      const j = i + 3 * (750 * dy + dx)
      if (src[j + (red ? 0 : 1)] < (red ? 215 : 172)) clean = false
    }
    if (!clean) continue
    const p = Math.floor((y + .5) * height / 1050) * width + Math.floor((x + .5) * width / 750)
    for (let c = 0; c < 3; c++) rgb[3 * p + c] += src[i + c]
    counts[p]++
  }
  for (let i = 0; i < rgb.length; i++) rgb[i] /= counts[Math.floor(i / 3)] || 1
  return { rgb, counts }
}

function scan({ code, art, grade }) {
  if (code === '32001' || code === '32003') return boosterPaper(checkoutMediaPath(art), code === '32001')
  const path = checkoutMediaPath(art)
  const ppm = art.endsWith('.webp')
    ? execFileSync('dwebp', [path, '-quiet', '-resize', '300', '419', '-ppm', '-o', '-'])
    : execFileSync('djpeg', ['-rgb', path])
  const header = /^P6\n300 (\d+)\n255\n/.exec(ppm.subarray(0, 24).toString('ascii'))
  if (!header || ppm.length !== header[0].length + 900 * Number(header[1]))
    throw Error('Unrecognized scan ' + art)
  const h = Number(header[1])
  const rgb = new Uint8ClampedArray(width * height * 3)
  const sample = scanFits.get(code)?.sample
  if (sample) {
    const [a, b, c, d, tx, ty] = sample
    for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
      const u = Math.floor(a * (x + .5) + c * (y + .5) + tx)
      const v = Math.floor((b * (x + .5) + d * (y + .5) + ty) * h / height)
      // Pixels outside the source remain black so the ink mask rejects them.
      if (u < 0 || u >= width || v < 0 || v >= h) continue
      const i = header[0].length + 3 * (v * width + u)
      rgb.set(ppm.subarray(i, i + 3), 3 * (y * width + x))
    }
  } else for (let y = 0; y < height; y++) {
    const start = header[0].length + 900 * Math.floor((y + .5) * h / height)
    rgb.set(ppm.subarray(start, start + 900), 900 * y)
  }
  // Summed area table excludes ink *and* nearby antialiasing, including
  // bright JPEG halos. Select clean samples in preference to bright ones.
  const stride = width + 1
  const ink = new Int32Array(stride * (height + 1))
  for (let y = 0; y < height; y++) {
    let total = 0
    for (let x = 0; x < width; x++) {
      const p = (y * width + x) * 3, k = y * stride + x + 1
      if ((rgb[p] + 2 * rgb[p + 1] + rgb[p + 2]) < 4 * 172) total++
      ink[k + stride] = ink[k] + total
    }
  }
  matchInk(rgb, grade)
  return { rgb, ink }
}

// The SVG clips to the actual shaped borders. Include the wider extents
// of a non-rectangular field, and a few pixels of bleed for resampling.
function bounds(fields) {
  const xs = [], ys = []
  for (const { box: [x, y, w, h], mask } of fields) {
    xs.push(x, x + w)
    ys.push(y, y + h)
    if (!mask) continue
    if (mask.includes('h')) {
      const [, x, y, w, h] = /^M(\d+) (\d+)h(\d+)v(\d+)h-\d+Z$/.exec(mask).map(Number)
      xs.push(x, x + w)
      ys.push(y, y + h)
    } else for (const [, command, args] of mask.matchAll(/([MLHVQ])([\d ]+)/g)) {
      args.split(' ').map(Number).forEach((v, i) => (command === 'V' || i % 2 ? ys : xs).push(v))
    }
  }
  return [Math.max(0, Math.min(...xs) - 2), Math.max(0, Math.min(...ys) - 2),
    Math.min(width, Math.max(...xs) + 2), Math.min(height, Math.max(...ys) + 2)]
}

function panel(out, scans, box) {
  const [x0, y0, x1, y1] = box, stride = width + 1
  const known = new Uint8Array(width * height)
  const pixels = new Float32Array(width * height * 3)
  const gaps = []
  for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) {
    const p = y * width + x
    const top = Math.max(0, y - 2) * stride, bottom = Math.min(height, y + 3) * stride
    const l = Math.max(0, x - 2), r = Math.min(width, x + 3)
    let n = 0
    for (const { rgb, ink, counts } of scans) {
      if (counts ? !counts[p] : ink[bottom+r] - ink[bottom+l] !== ink[top+r] - ink[top+l]) continue
      for (let c = p * 3; c < p * 3 + 3; c++) pixels[c] += rgb[c]
      if (++n === 3) break
    }
    if (!n) gaps.push(p)
    else {
      known[p] = 1
      for (let c = p * 3; c < p * 3 + 3; c++) pixels[c] /= n
    }
  }

  // Shared words (especially the type) cover exactly the same pixels even
  // across printings. Extend exposed paper through these small regions from
  // all four sides, then relax the interpolant without changing any samples.
  const steps = [-width, -1, 1, width]
  function extend(p) {
    let n = 0, r = 0, g = 0, b = 0
    for (const s of steps) if (known[p + s]) {
      const k = (p + s) * 3
      r += pixels[k]; g += pixels[k + 1]; b += pixels[k + 2]; n++
    }
    if (n) {
      pixels[3*p] = r/n; pixels[3*p+1] = g/n; pixels[3*p+2] = b/n
    }
    return n
  }
  let missing = gaps
  while (missing.length) {
    const ready = missing.filter(extend)
    if (!ready.length) throw Error('No exposed paper in ' + box)
    for (const p of ready) known[p] = 1
    missing = missing.filter(p => !known[p])
  }
  for (let i = 0; i < 8; i++) for (const p of gaps) extend(p)
  for (let y = y0; y < y1; y++)
    out.set(pixels.subarray(3*(width*y+x0), 3*(width*y+x1)), 3*(width*y+x0))
}

const dir = mkdtempSync(join(tmpdir(), 'historical-paper-'))
const file = join(dir, 'paper.ppm')
process.on('exit', () => rmSync(dir, { recursive: true }))
const plates = []
for (const group of groups.values()) {
  const scans = group.map(scan)
  const paper = new Uint8ClampedArray(3 * width * height).fill(255)
  for (const name of ['title','subtitle','type','rules','credit']) {
    const fields = group.map(c => c.frame[name]).filter(Boolean)
    if (!fields.length) continue
    const box = bounds(fields)
    if (fields[0].reversed) {
      const [x, top, right, bottom] = box
      for (let y = top; y < bottom; y++) paper.fill(39, 3 * (width * y + x), 3 * (width * y + right))
    } else if ((name === 'title' || name === 'subtitle') && ['31040', '31050', '31060', '31070'].includes(group[0].code)) {
      // These narrow ribbons have a horizontal gradient. A
      // clean row beside the ink preserves the tint of each identity.
      const [x, top, right, bottom] = box
      const offset = 3 * (width * (name === 'title' ? 13 : 47) + x)
      const row = scans[0].rgb
      const strip = new Uint8ClampedArray(3 * (right - x))
      for (let i = 0; i < strip.length; i++) {
        let total = 0
        for (let dx = -2; dx <= 2; dx++) total += row[offset + i + 3 * dx]
        strip[i] = total / 5
      }
      for (let y = top; y < bottom; y++) paper.set(strip, 3 * (width * y + x))
    } else panel(paper, scans, box)
  }
  const ppm = Buffer.concat([Buffer.from('P6\n300 419\n255\n'), Buffer.from(paper)])
  writeFileSync(file, ppm)
  const webp = execFileSync('cwebp', ['-quiet', '-q', '92', file, '-o', '-'], { timeout: 30000 })
  plates.push([group.map(c => c.code).join(' '), webp.toString('base64')])
}
writeFileSync(new URL(reprints ? './reprintPaper.json' : './historicalPaper.json', import.meta.url),
  '[\n' + plates.map(p => JSON.stringify(p)).join(',\n') + '\n]\n')
console.log(plates.length, 'historical paper plates')
