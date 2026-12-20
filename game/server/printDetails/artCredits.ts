import type { Card } from '../../catalog.ts'
import { printedArtist } from '../../ui/cards/cardArt.ts'
import { measure, xml } from '../printFrame.ts'
import { corpRegistration } from './corpRegistration.ts'
import { runnerRegistration } from './runnerRegistration.ts'
import { illustrators } from './printedText.ts'

// The abbreviated and joint credits as typeset on each edition. Preserve
// contemporary names and diacritics from the catalog (including Mia
// Siergiejew), even on printings that predate them.
const names: Record<string, string> = {}
function by(name: string, codes: string) {
  for (const code of codes.split(' ')) names[code] = name
}
by('Matthew Zeilinger', '01019 01046 01048 01060 01081 01085 01103 12003 12059 13040 13046 20060 22025 22032 22049 23027 23101')
by('Adam Doyle', '22002 22006 22028 22038 22039 22040')
by('M. Zeilinger & A. Christenson', '22001 22008 22015')
by('Vinicius de S. Menezes', '22026')
by('Dmitry Prosvirnin and Atha Kanaani', '20059 20118 20121 20125')
by('Martin Diego Sádaba', '22010 22018 22043')
by('Zefanya Maega', '04009 04038 04065 22021')
by('Wenjuinn', '08002 08117')
by('Yogesh C. Joshi', '12105')

const noCredit = new Set([
  '01054', '01067', '01080', '01093', '02010', '02031', '02076', '02114',
  '11017', '11038', '11054', '11072', '20061', '20077', '20093', '20109',
])

// Colors sampled along the illuminated name strips, from the name
// towards "Illus." in the standard FFG trim. Keep the metal lips and
// the original paper around the strip; no second graded scan is drawn.
const colors: Record<string, Record<string, string>> = {
  agenda: {
    haas_bioroid: 'e3dfe1 d4d0d7 c6c1ca', jinteki: 'e8d3c9 f3eae5 b78f7e',
    nbn: 'e2c79f cfb182 b99a6c', weyland_consortium: 'c3d0bf d3e1d2 99a292',
    neutral_corp: 'c9c2bd b4aca7 a29790',
  },
  operation: {
    haas_bioroid: 'c8c4c6', jinteki: 'dfc5b7 f8f3ef cfac9c', nbn: 'ceb997 c8b18d bfa885',
    weyland_consortium: 'bbc6bb d1dfcf 9fab9a', neutral_corp: 'c9c3bc b7afa9 a1968e',
  },
  asset: {
    haas_bioroid: 'c3c0d1 b3afc2 bfbdcf', jinteki: 'e8dacf d9c7bb e1cdc1',
    nbn: 'fce9c5 f5d494 f9dba0', weyland_consortium: 'e9f6f0 daefe5 c9e4dc',
    neutral_corp: 'e3ded8 cdc7c2 d6d0c9',
  },
  upgrade: {
    haas_bioroid: 'bdbac4 b1aebb bab4bc', jinteki: 'eed4c3', nbn: 'f7e3bb',
    weyland_consortium: 'e2e2d9', neutral_corp: 'e1e0d8',
  },
  event: { anarch: 'fff7f0', shaper: 'f4f5df', criminal: 'f3fafb', apex: 'f2fbfd' },
  hardware: { shaper: 'f0f3de', adam: 'e1dfa3', apex: 'e3e4ef' },
  ice: { haas_bioroid: 'efedef', jinteki: 'fbf3ef', nbn: 'fbf9ed' },
}

type Strip = [x: number, y: number, height: number, limit: number]
const strips: Record<string, Strip> = {
  event: [286, 249, 9.4, 137], program: [286, 181.3, 10.4, 134],
  resource: [13, 387.9, 10, 136], hardware: [28.5, 392.8, 8.1, 135],
  agenda: [281.4, 272, 10.2, 109], operation: [281.2, 247, 8.9, 133],
  ice: [270, 216.8, 9.5, 129], asset: [286, 387.1, 9.2, 143],
  upgrade: [271.5, 386.8, 11, 132],
}
const exceptions: Record<string, Strip> = {
  '04119': [281.4, 302.5, 10.2, 80],
  '05020': [270, 309.2, 9.5, 42],
  '05027': [281.2, 257.4, 8.9, 105],
  '06090': [281.2, 283.9, 8.9, 75],
  '20125': [281.4, 269, 10.2, 121],
  '23100': [48.5, 409, 7.6, 78], '23101': [29, 410, 7.6, 78],
}

function identity(c: Card, code: string): Strip {
  if (c.side === 'corp') return [284.6, code < '05000' ? 162 : 145, 0, code === '22026' ? 90 : 76]
  const start = code < '05000' ? 222 : code < '08000' ? 205 : code < '12000' ? 214.5 : code < '22000' ? 208 : 211
  return [284.6, start, 0, code < '05000' ? 68 : code < '22000' ? 78 : 111]
}

function paper(rgb: string, leading: boolean, extent: number, height: number, offset: number) {
  const [a, b, c] = rgb.split(' ')
  // Fade into the original highlight on the pale runners and ice.
  const stops = c
    ? `gradientUnits="userSpaceOnUse" x1="${offset}" x2="${offset - 112}"><stop stop-color="#${a}"/><stop offset=".46" stop-color="#${b}"/><stop offset="1" stop-color="#${c}"/>`
    : `x2="0" y2="1"><stop stop-color="#${a}" stop-opacity="0"/><stop offset=".11" stop-color="#${a}"/><stop offset=".9" stop-color="#${a}"/><stop offset="1" stop-color="#${a}" stop-opacity="0"/>`
  // The stamp and the cost/rez pip border the short end. Feather the
  // opposite end more gradually, back to the printed paper. Bound the
  // mask to these few rows; it never samples or filters the card image.
  const box = `x="${leading ? -3 : -extent - 4}" y="${-height / 2}" width="${extent + 7}" height="${height}"`
  return `<linearGradient id="byline" ${stops}</linearGradient>` +
    `<linearGradient id="ends" x1="${leading ? 0 : 1}" x2="${leading ? 1 : 0}">` +
    `<stop/><stop offset="${(2 / (extent + 7)).toFixed(3)}" stop-color="#fff"/>` +
    `<stop offset="${(1 - 5 / (extent + 7)).toFixed(3)}" stop-color="#fff"/><stop offset="1"/></linearGradient>` +
    `<mask id="slip" maskUnits="userSpaceOnUse" ${box}><rect ${box} fill="url(#ends)"/></mask>` +
    `<rect ${box} fill="url(#byline)" mask="url(#slip)"/>`
}

export function artCredits(c: Card, code: string) {
  if (code >= '26000' || noCredit.has(code)) return ''
  const artist = printedArtist(code) ?? names[code] ?? illustrators.get(code.split('/')[0])
  if (!artist) throw Error('Missing printed illustrator: ' + code)
  const label = 'Illus. ' + artist
  const id = c.type === 'identity'
  const promo = code === '23100' || code === '23101'
  const vertical = id || c.type === 'ice' || c.type === 'operation' || c.type === 'agenda'
  const leading = id || promo || c.type === 'resource' || c.type === 'hardware'
  const [x, y, height, limit] = exceptions[code] ?? (id ? identity(c, code) : strips[c.type])
  const trim = c.side === 'runner' ? runnerRegistration(c, code) : corpRegistration(code)
  const registration = promo ? '' : `translate(${trim.x} ${trim.y}) scale(${trim.sx} ${trim.sy}) `
  const size = promo ? 5.4 : 7.5
  const width = Math.min(limit, Math.round(measure(label, size * 1.065)))
  // The legal and illustrator text share a single backing on identities.
  const extent = Math.min(limit + 1, Math.max(width + 7, artist === 'Mia Siergiejew' ? 85 : 0))
  const color = code === '23100' ? 'eae9ea' : code === '23101' ? 'eeebe7' :
    colors[c.type]?.[c.faction] ?? (c.type === 'ice' ? 'f7f7f7' : 'fdfcfa')
  const backing = id ? '' : paper(color, leading, extent,
    height, vertical ? y - strips[c.type][1] : 0)
  const ink = id ? 'fill="#fff" stroke="#241f1d" stroke-width=".55" stroke-opacity=".5" paint-order="stroke"' : 'fill="#161415"'
  return `<g transform="${registration}translate(${x} ${y})${vertical ? ' rotate(-90)' : ''}">` + backing +
    `<text x="${leading ? 0 : -width}" y="${promo ? 1.7 : 2.35}" font-family="Arial,sans-serif" font-size="${size}" textLength="${width}" lengthAdjust="spacingAndGlyphs" ${ink}>${xml(label)}</text></g>`
}
