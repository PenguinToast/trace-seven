// Build-time only. Generated translations share the exact scan in cardArt.
// Published printings keep their own illustration, frame and credits.
import sharp from 'sharp'
import panels from '../server/printDetails/currentPanels.json' with { type: 'json' }

const width = 750, height = 1050, pixels = width * height

// Pairs of exclusive row offsets. Badge cutouts subtract from a panel by
// the even-odd rule. Round the boundaries once in destination coordinates.
function spans(boxes) {
  const rows = Array.from({ length: height }, () => [])
  for (const rect of boxes) {
    const [l, t, r, b] = rect.map(p => Math.round(p * width / 450))
    for (let y = t; y < b; y++) rows[y].push(y * width + l, y * width + r)
  }
  return rows.flatMap(row => row.sort((a, b) => a - b))
}
const masks = new Map()
for (const [rects, codes] of panels) {
  const regions = spans(rects)
  for (const code of codes.split(' ')) masks.set(code, regions)
}

// Increase contrast at visible edges only. Bilinear enlargement stays
// within the original sample range. Keep the luma correction inside the
// neighboring extrema as well, so the two sides of a stroke cannot ring.
function sharpen(data, channels, regions) {
  const y = new Uint8Array(pixels)
  for (let i = 0, j = 0; i < pixels; i++, j += channels)
    y[i] = (77 * data[j] + 150 * data[j + 1] + 29 * data[j + 2] + 128) >> 8
  const row = 2 * width
  for (let k = 0; k < regions.length; k += 2) {
    const start = Math.max(regions[k], row), end = Math.min(regions[k + 1], pixels - row)
    for (let i = start; i < end; i++) {
      const x = i % width
      if (x < 2 || x >= width - 2) continue
      const center = y[i], a = y[i - 2], b = y[i + 2], c = y[i - row], d = y[i + row]
      const low = Math.min(a, b, c, d), high = Math.max(a, b, c, d)
      if (high - low < 22 || center <= low || center >= high) continue
      const j = i * channels
      if (channels === 4 && (data[j + 3] !== 255 || data[j - 8 + 3] !== 255 || data[j + 8 + 3] !== 255 ||
        data[j - row * 4 + 3] !== 255 || data[j + row * 4 + 3] !== 255)) continue
      const gain = Math.min(1, (high - low - 22) / 65)
      const edge = Math.round(gain * (center - (a + b + c + d) * .25))
      const r = data[j], g = data[j + 1], blue = data[j + 2]
      // One offset for all channels preserves hue. Respect the available
      // headroom even on saturated faction colors.
      const delta = edge < 0 ? Math.max(edge, low - center, -r, -g, -blue)
        : Math.min(edge, high - center, 255 - r, 255 - g, 255 - blue)
      data[j] += delta
      data[j + 1] += delta
      data[j + 2] += delta
    }
  }
}

async function read(bytes, w, h) {
  const image = sharp(bytes)
  const meta = await image.metadata()
  if (meta.format !== 'webp' || meta.width !== w || meta.height !== h || meta.pages > 1)
    throw Error('Unexpected stock printing format or dimensions')
  // Sharp honors embedded ICC profiles on input and converts to sRGB.
  // Some supplied Chinese faces have transparent corners.
  if (w !== width) image.resize(width, height, { fit: 'fill', kernel: 'linear' })
  return image.toColourspace('srgb').raw().toBuffer({ resolveWithObject: true })
}

export async function prepareStockZoom(locale, code, thumb, full) {
  const regions = full ? masks.get(code) : [0, pixels]
  if (!regions) throw Error('Missing stock text panels: ' + code)
  // compactPrints straightens and trims this one Catalan scan.
  const fit = locale === 'ca' && code === '26068'
  const small = await read(thumb, fit ? 414 : 450, fit ? 579 : 630)
  const channels = small.info.channels
  sharpen(small.data, channels, regions)
  const output = full ? await read(full, width, height) : small
  if (full) {
    if (fit || channels !== output.info.channels) throw Error('Incompatible stock frame: ' + code)
    for (let k = 0; k < regions.length; k += 2) {
      const start = regions[k] * channels
      small.data.copy(output.data, start, start, regions[k + 1] * channels)
    }
  }
  return sharp(output.data, { raw: { width, height, channels } })
    .webp({ quality: 92, effort: 3, smartSubsample: true }).toBuffer()
}
