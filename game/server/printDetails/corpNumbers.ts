import { cards, type Card } from '../../catalog.ts'
import { baseDesign } from '../../reboot.ts'
import { corpRegistration } from './corpRegistration.ts'
import { costPath } from './costInk.ts'

// The printed numerals are optically centered. Values here are offsets
// in units of cap height, shared by all four sizes of the FFG digits.
const bearing: Record<string, number> = { '1': -.068, '2': .007, '3': -.011, '4': .007, '5': .047,
  '6': .01, '7': .007, '9': .01, X: .041 }
const round = (x: number) => +x.toFixed(3)
type Ink = 'cost' | 'strength' | 'advance' | 'points'
const inks = {
  cost: { h: 11.35, fill: '#fffefd', edge: '#242326', stroke: 4.6 },
  strength: { h: 13.86, fill: '#1b191a', edge: '#eef6fa', stroke: 4.6 },
  advance: { h: 17.8, fill: '#fffefa', edge: '#181617', stroke: 4.1 },
  points: { h: 17.8, fill: 'url(#cbPoints)', edge: '#10171c', stroke: 4.1 },
}
// The first Core cards have silver point values. Later printings use blue.
function pointInk(code: string) {
  const stops = code.startsWith('01')
    ? ['#fff', '#ecf4f6', '#d3e7ee'] : ['#deeef6', '#c0deeb', '#a8daee']
  return '<linearGradient id="cbPoints" x2="0" y2="1">'
    + stops.map((color, i) => '<stop offset="' + i / 2 + '" stop-color="' + color + '"/>').join('')
    + '</linearGradient>'
}

// A changed digit needs a clean dial, including the holes in the new
// numeral. Feather the edge into the scan beyond the old ink and shadow.
function dialSurface(kind: Ink, original: number | null): string {
  if (kind === 'cost' && original !== null && original >= 10)
    return '<path fill="#242326" stroke="none" d="M-6-14.5H6L14.5-6V6L6 14.5H-6L-14.5 6V-6Z"/>'
  const [radius, color] = {
    cost: [14, '#212124'], strength: [15, '#f6fbff'],
    advance: [17, '#f5f2eb'], points: [original === 1 ? 13.5 : 16, '#d5e8ec'],
  }[kind]
  return `<radialGradient id="surface-${kind}"><stop offset=".9" stop-color="${color}"/>` +
    `<stop offset="1" stop-color="${color}" stop-opacity="0"/></radialGradient>` +
    `<circle r="${radius}" fill="url(#surface-${kind})" stroke="none"/>`
}

function dial(kind: Ink, value: number | null, x: number, y: number, original = value): string {
  const { h, fill, edge, stroke } = inks[kind]
  const text = String(value ?? 'X')
  const digit = (n: string, offset: number) => {
    const d = costPath(n)
    return '<path transform="translate(' + round(offset) + ') scale('
      + round(h * (n === '1' ? .95 : .988) / 28) + ' ' + round(h / 28) + ')" d="' + d + '"/>'
  }
  // Keep double digits together. Ice strength reads up the card.
  let ink: string
  if (text.length === 1) ink = digit(text, h * (bearing[text] ?? 0))
  else if (kind === 'strength' && value === 10) ink = digit('1', -8.8) + digit('0', 9.55)
  else if (kind === 'cost' && value === 11) ink = digit('1', -7.35) + digit('1', 5.96)
  else if (kind === 'cost' && /^1[0245]$/.test(text)) ink = digit('1', -9.45) + digit(text[1], 4.8 + (value === 15 ? .6 : 0))
  else throw Error('Unknown Corp numeral: ' + kind + ' ' + text)
  return '<g transform="translate(' + round(x) + ' ' + round(y) + ')' + (kind === 'strength' ? ' rotate(-90)' : '')
    + '" fill="' + fill + '" fill-rule="evenodd" stroke="' + edge + '" stroke-width="' + stroke
    + '" stroke-linejoin="round" paint-order="stroke fill">'
    + (original === value ? '' : dialSurface(kind, original)) + ink + '</g>'
}

// A handful of the source scans have displaced numbers within the dials.
const costCenters: Record<string, [number, number]> = {
  '01102': [33.8, 33.3], '02012': [33.65, 33.3], '03016': [33.89, 33.48],
  '04058': [33.47, 35.92], '14011': [33.82, 33.42], '23101': [35.2, 30.4],
}
const strengthCenters: Record<string, [number, number]> = {
  '01064': [20.23, 391.9], '04030': [19.45, 389.8], '06010': [19.70, 388.72],
  '14011': [19.25, 389.42], '06009': [20.14, 389.20], '14010': [19.53, 389.44],
}

export function corpNumbers(c: Card, code: string): string {
  if (c.side !== 'corp' || c.type === 'identity' || code >= '26000') return ''
  const { x, y, sx, sy } = corpRegistration(code)
  const first = code < '06021', prize = code.startsWith('23')
  const original = c.designer === 'reboot' ? cards[baseDesign(c.id)] : c
  let ink = ''
  if (c.type === 'agenda') {
    if (c.advancement !== null)
      ink += dial('advance', c.advancement, prize || code === '06001' ? 270.9 : first ? 271.34 : 271.19, prize ? 22.2 : first ? 23.42 : 23.58, original.advancement)
    if (c.points !== null)
      ink += pointInk(code) + dial('points', c.points, prize ? 33.15 : 33.45, prize ? 224.91 : first ? 226.29 : 226.52, original.points)
  } else {
    const operation = c.type === 'operation'
    // Only four operations have a printed X cost. Other null values
    // must not become an invented X.
    if (c.cost !== null || ['01085', '08035', '09020', '20120'].includes(code)) {
      const [u, v] = costCenters[code] ?? (operation
        ? [first ? 33.43 : 33.22, code >= '06021' && code < '06041' ? 37 : 36.56]
        : [prize ? 33.47 : first ? 33.33 : 33.21, prize ? 32.65 : first ? 33.26 : 33.47])
      ink += dial('cost', c.cost, u, v, original.cost)
    }
    if (c.type === 'ice' && (c.strength !== null || code === '21118')) {
      const [u, v] = strengthCenters[code] ?? (prize ? [18.95, 389.01] : first ? [code.startsWith('06') ? 19.55 : 19.87, 389.24] : [20.03, 389.75])
      ink += dial('strength', c.strength, u, v, original.strength)
    }
  }
  return ink ? '<g transform="translate(' + x + ' ' + y + ') scale(' + sx + ' ' + sy + ')">' + ink + '</g>' : ''
}
