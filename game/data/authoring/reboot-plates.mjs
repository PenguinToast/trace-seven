// Offline authoring. Each Reboot print supplies its own frame, numbers and
// illustration. Clear only the measured text regions before typesetting.
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import sharp from 'sharp'
import cards from '../rebootCards.json' with { type: 'json' }
import prints from '../rebootPlates.json' with { type: 'json' }
import { panels as corp } from './rebootCorpPanels.mjs'
import { panels as runner } from './rebootRunnerPanels.mjs'

const [source] = process.argv.slice(2)
if (!source) throw Error('Pass the directory of individual source prints')
const hash = bytes => createHash('sha256').update(bytes).digest('hex')
const byCode = new Map(cards.map(c => [c.code, c]))

// Exclude antialiased edges as well as the core of each glyph. Interpolate
// along both axes, preferring the shorter span across each stroke. This
// retains the underlying paper texture, including the faction watermark.
function removeInk(rgb, { width, height }, fields) {
  const mask = new Uint8Array(width * height)
  const radius = Math.ceil(width / 480)
  for (const { box: [x, y, w, h], white } of fields) {
    const x0 = Math.floor(x * width / 300), x1 = Math.ceil((x + w) * width / 300)
    const y0 = Math.floor(y * height / 419), y1 = Math.ceil((y + h) * height / 419)
    for (let row = y0; row < y1; row++) for (let col = x0; col < x1; col++) {
      const i = row * width + col
      const luma = (rgb[i * 3] + rgb[i * 3 + 1] * 2 + rgb[i * 3 + 2]) / 4
      if (white ? luma < 143 : luma > 129) continue
      for (let j = i - radius * width; j <= i + radius * width; j += width)
        mask.fill(1, j - radius, j + radius + 1)
    }
  }
  for (let i = 0; i < mask.length; i++) {
    if (!mask[i]) continue
    let l = i - 1, r = i + 1, u = i - width, d = i + width
    while (mask[l]) l--
    while (mask[r]) r++
    while (mask[u]) u -= width
    while (mask[d]) d += width
    const dx = r - l, dy = (d - u) / width, weight = dy ** 2 / (dx ** 2 + dy ** 2)
    for (let k = 0; k < 3; k++) {
      const a = (rgb[l * 3 + k] * (r - i) + rgb[r * 3 + k] * (i - l)) / dx
      const b = (rgb[u * 3 + k] * (d - i) + rgb[d * 3 + k] * (i - u)) / (d - u)
      rgb[i * 3 + k] = Math.round(a * weight + b * (1 - weight))
    }
  }
}

for (const [code, ref] of Object.entries(prints)) {
  const c = byCode.get(ref.also ?? code.split('/')[0])
  const bytes = readFileSync(join(source, ref.file))
  if (hash(bytes) !== ref.sha256) throw Error('Changed source for ' + code)
  const { data, info } = await sharp(bytes).removeAlpha().raw().toBuffer({ resolveWithObject: true })
  if (info.channels !== 3 || info.width / info.height < .70 || info.width / info.height > .73)
    throw Error('Expected an individual RGB face for ' + code)
  removeInk(data, info, (c.side === 'corp' ? corp : runner)(c, code))
  const plate = await sharp(data, { raw: info }).resize(1200, 1676, { fit: 'fill' })
    .webp({ quality: 93, smartSubsample: true }).toBuffer()
  ref.plate = hash(plate)
  writeFileSync(new URL('../faceArchive/images/' + ref.plate + '.webp', import.meta.url), plate)
}
writeFileSync(new URL('../rebootPlates.json', import.meta.url), JSON.stringify(prints, null, 2) + '\n')
