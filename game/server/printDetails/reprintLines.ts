import type { Card } from '../../catalog.ts'
import { printedArtist } from '../../ui/cards/cardArt.ts'
import { xml } from '../printFrame.ts'
import { reprintTrim } from './reprintTrim.ts'

// Artwork is specific to a printing. Card.artist belongs to the default face.
// The supplied v2 printing index gives NtscapeNavigator's current credit on
// 28005/6 and Zoe Cohen on 31077 (blank on the scan). On 31080 the scan
// credits both artists, while the index lists only one.
const artists = new Map(Object.entries({
  'Krembler': [28001, 28004, 31007, 31009, 31022, 31024, 31027, 31031, 31041, 31043, 31045, 31055, 31056],
  'Patrick Burk/Mark Chandler': [28002],
  'Kevin Tame': [28003, 31067],
  'NtscapeNavigator': [28005, 28006, 31049, 31054, 31075, 31079],
  'Benjamin Giletti': [31001, 31002, 31013, 31014, 31018, 31025, 31026, 31081],
  'Seojun Park': [31003, 31017, 31074, 31082],
  'Zoe Cohen': [31004, 31005, 31006, 31010, 31015, 31019, 31021, 31033, 31034, 31039, 31044, 31046, 31051, 31059, 31061, 31062, 31073, 31077, 31078],
  'Patrick B.': [31008],
  'Krembler & Zoe Cohen': [31011],
  'Nedliv Audiovisuell': [31012, 31016, 31020, 31028, 31036, 31068, 31069],
  'Atomikrin': [31023, 31030],
  'N. Hopkins': [31029, 31032, 31047, 31053, 31057, 31058, 31066, 31076],
  'Krembler & Alexis Spicer': [31035],
  'Chelsea Geter': [31037],
  'Zoe Cohen & Alexis Spicer': [31038],
  'Kira L. Nguyen': [31040, 31050, 31060, 31070, 31072],
  'Dimik': [31042, 31052],
  'Olie Boldador': [31048],
  'David Lei': [31063],
  'Philippe Laroche': [31064],
  'Alexis Spicer': [31065],
  'NtscapeNavigator & Matt Burton': [31071],
}).flatMap(([artist, codes]) => codes.map(code => [String(code), artist] as const)))

// Both sets use 300 × 420 sources before fitting the common 419-high viewBox.
const fit = (svg: string) => `<g transform="scale(1 ${419 / 420})">${svg}</g>`
const flat: Record<string, string> = {
  anarch: '#895033', criminal: '#2a5578', shaper: '#497246', neutral_runner: '#6f6b6a',
  haas_bioroid: '#4e205e', jinteki: '#812323', nbn: '#c18918', weyland_consortium: '#354235',
  neutral_corp: '#555658',
}
// The identities put black ink on the bottom edge of the paper.
const paper: Record<string, string[]> = {
  anarch: ['#f1b38c', '#ffe0cb', '#ffe3ce', '#f6c199'],
  criminal: ['#90c0e4', '#cfe9fa', '#d4ecf8', '#a0c9e5'],
  shaper: ['#c5dab9', '#d4e3cb', '#d1dfc9', '#cbe4bd'],
  haas_bioroid: ['#b39ac1', '#dccde2', '#e0d5e5', '#bca6ca'],
  jinteki: ['#f0c3ae', '#fbded6', '#f8e4db', '#f4c9b6'],
  nbn: ['#d9c7a1', '#eedab5', '#f1e5cd', '#e6dbbd'],
  weyland_consortium: ['#c9d1c6', '#d4d9d3', '#e8eae5', '#cbd3c8'],
}

function stops(colors: string[]) {
  return colors.map((color, i) => `<stop offset="${i / (colors.length - 1)}" stop-color="${color}"/>`).join('')
}

// At eight pixels across, neither mark is clear on a single print. The
// horizontal and rotated scans sample the same ink at different offsets.
// Registered together they show the "21" between two refresh arrows and
// four holes in the inscribed Magnum Opus triangle.
function setMark(older: boolean, color: string) {
  if (older) {
    const hole = (x: number, y: number, r: number) =>
      `M${x - r} ${y}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0Z`
    return `<circle fill="none" r="3.94" stroke="${color}" stroke-width=".72"/>` +
      `<path fill-rule="evenodd" d="M0-4.25L3.68 2.13H-3.68Z${hole(0, 0, 1.55)}${hole(0, -2.38, .5)}${hole(2.06, 1.19, .5)}${hole(-2.06, 1.19, .5)}"/>`
  }
  const arrow = 'M-4.18 .78A4.25 4.25 0 0 1 2.22-3.62L2.94-4.26 3.57-2.08 1.29-2.18 1.53-2.76A3.15 3.15 0 0 0-3.05 .78Z'
  return `<path d="${arrow}"/><path d="${arrow}" transform="rotate(180)"/>${ink(21, 0, 0, 2.65, color)}`
}

export function reprintCredits(c: Card, code: string) {
  if (!code.startsWith('28') && !code.startsWith('31')) return ''
  const artist = printedArtist(code) ?? artists.get(code)
  if (!artist) throw Error('Missing reprint credit: ' + code)
  const older = code.startsWith('28')
  const ice = c.type === 'ice', runner = c.side === 'runner', identity = c.type === 'identity'
  // Artist, baseline center, center of the set symbol. Ice reads bottom-up.
  const [x, y, symbol] = ice ? (older ? [171, 0, 353] : [141, 0, 350])
    : identity ? (runner ? [57, 406.5, 231] : [15, 406.5, 264.5])
    : older ? (runner ? [11, 410.5, 244.5] : code === '28006' ? [11, 406.5, 224.5] : [40, 408.5, 220.5])
    : [runner ? (c.type === 'program' ? 82 : 17) : 38, 408.5, 241.5]
  const fill = identity ? 'url(#reprint-paper)' : code === '31081' ? flat.neutral_runner
    : code === '28004' || code === '31069' ? '#c28a2c' : flat[c.faction]
  const color = identity ? '#121113' : '#fff'
  const label = (older ? '2019 NISEI' : '2023 Null Signal Games') + ' Illus. ' + artist
  const number = Number(code.slice(2))
  const width = Math.min(symbol - x - 8, (older ? 61 : 93) + 3.74 * artist.length)
  const height = identity ? 11.5 : 14
  return fit((identity ? `<linearGradient id="reprint-paper" gradientUnits="userSpaceOnUse" x1="${x}" x2="${symbol + 15}">${stops(paper[c.faction])}</linearGradient>` : '') +
    `<g${ice ? ' transform="translate(291.5 420) rotate(-90)"' : ''} fill="${color}" font-family="Arial,sans-serif" font-weight="bold" font-size="7.2">` +
    `<rect x="${x - 2}" y="${y - height / 2}" width="${symbol - x + 19}" height="${height}" fill="${fill}" rx="1"/>` +
    `<g transform="translate(${symbol} ${y - .25})">${setMark(older, color)}</g>` +
    `<text x="${x}" y="${y + 2.5}" textLength="${width}" lengthAdjust="spacingAndGlyphs">${xml(label)}</text>` +
    `<text x="${symbol + 6}" y="${y + 2.5}">${number}</text></g>`)
}

// Squared numerals measured in the 15-unit cap height of a cost dial.
// The same figures appear in the smaller memory and deck-building fields.
const digits: Record<string, string> = {
  0: 'M2 0H12Q14 0 14 2V13Q14 15 12 15H2Q0 15 0 13V2Q0 0 2 0ZM3.5 2.5V12.5H10.5V2.5Z',
  1: 'M1 0H6V15H2.5V2.5H0Z',
  2: 'M0 0H12Q14 0 14 2V5.7Q14 7.2 12.4 7.8L3.5 10.9V12.5H14V15H0V10.5Q0 9 1.6 8.4L10.5 5.2V2.5H0Z',
  3: 'M0 0H12Q14 0 14 2V6Q14 7.2 13.3 7.5Q14 7.9 14 9V13Q14 15 12 15H0V12.5H10.5V8.7H3V6.3H10.5V2.5H0Z',
  4: 'M7.5 0H13V9.6H15.5V12.2H13V15H9.5V12.2H0V8.7ZM9.5 2.4L3.3 9.6H9.5Z',
  5: 'M0 0H14V2.5H3.5V6H12Q14 6 14 8V13Q14 15 12 15H0V12.5H10.5V8.5H0Z',
  6: 'M2 0H14V2.5H3.5V5H12Q14 5 14 7V13Q14 15 12 15H2Q0 15 0 13V2Q0 0 2 0ZM3.5 7.5V12.5H10.5V7.5Z',
  7: 'M0 0H14V2.5L6.8 15H3.2L10.4 2.5H0Z',
  8: 'M2 0H12Q14 0 14 2V6Q14 7 13.3 7.5Q14 8 14 9V13Q14 15 12 15H2Q0 15 0 13V9Q0 8 .7 7.5Q0 7 0 6V2Q0 0 2 0ZM3.5 2.5V6.3H10.5V2.5ZM3.5 8.7V12.5H10.5V8.7Z',
  9: 'M12 15H0V12.5H10.5V10H2Q0 10 0 8V2Q0 0 2 0H12Q14 0 14 2V13Q14 15 12 15ZM10.5 7.5V2.5H3.5V7.5Z',
  X: 'M0 0H4L7.6 5.1 11.1 0H14L9 7.1 14.5 15H10.5L6.6 9.4 2.8 15H0L5.2 7.4Z',
  '-': 'M2 6.25H12V8.75H2Z',
}

function ink(n: string | number, x: number, y: number, height = 15, fill = '#fff') {
  let offset = 0
  const paths = [...String(n)].map(ch => {
    if (!digits[ch]) throw Error('Unknown numeral ' + ch)
    const path = `<path transform="translate(${offset})" d="${digits[ch]}"/>`
    offset += (ch === '1' ? 6 : ch === '4' ? 15.5 : 14) + 2
    return path
  })
  return `<g transform="translate(${x} ${y}) scale(${height / 15}) translate(${1 - offset / 2} -7.5)" fill="${fill}" fill-rule="evenodd">${paths.join('')}</g>`
}

// The dial is shared by runner cards and operations. The three short
// marks on either side of the pip follow the arc of the silver band.
function dial(n: number | null, x: number, y: number) {
  const marks = [[-45, 1.75], [-29, 1.25], [-14, 1]].map(([angle, width]) =>
    [angle, -angle].map(a => `<path transform="rotate(${a})" d="M-${width} 19h${width * 2}" stroke="#ececed" stroke-width="1.15"/>`).join('')).join('')
  return `<g transform="translate(${x} ${y})">
    <linearGradient id="dial-edge" y1="0.25" y2="0.75">${stops(['#ffe454', '#b59b46', '#564426'])}</linearGradient>
    <radialGradient id="dial-face" fx=".38" fy=".3" r=".53">${stops(['#6d6c6c', '#333134', '#100f0e'])}</radialGradient>
    <circle r="27" fill="url(#dial-edge)"/><circle r="23.45" fill="url(#dial-face)" stroke="#10100e" stroke-width=".65"/>
    <path fill="none" stroke="#f6f6f3" stroke-width="1.15" d="M-19 0A19 19 0 0 1 19 0 M18.8 3A19 19 0 0 1 16.4 9.6 M-18.8 3A19 19 0 0 0-16.4 9.6"/>
    ${marks}<circle cy="19" r="1.85" fill="#fff"/>${ink(n ?? 'X', 0, -1.75)}</g>`
}

function rez(n: number, x: number, y: number) {
  return `<g transform="translate(${x} ${y})">
    <radialGradient id="rez-face"><stop offset=".69" stop-color="#020205"/><stop offset="1" stop-color="#020205" stop-opacity="0"/></radialGradient>
    <circle r="18" fill="url(#rez-face)"/>${ink(n, 0, 0)}</g>`
}

function trash(n: number, older: boolean) {
  return `<g transform="translate(${older ? 282 : 281} ${older ? 384 : 383.5})">
    <path stroke="#514e50" stroke-width="1.45" d="M-18-8H-10M-20-3H-9M-14.5 0H-9"/>
    <path fill="white" stroke="#504d4f" stroke-width="1.55" stroke-linejoin="round"
      d="M-12-16H-8.7L-7.5-18H7.5L8.7-16H12L8 13H-8ZM-11.5-12.6H11.5"/>
    ${ink(n, 0, 0, 10.3, '#535152')}</g>`
}

function chip(n: number, id: boolean) {
  return `<g transform="${id ? 'translate(22 72.4) scale(1.12)' : 'translate(24 78.4)'}">
    <radialGradient id="chip">${stops(['#626468', '#343439'])}</radialGradient>
    <path fill="url(#chip)" stroke="#ccc" stroke-width="1.4" d="M-9-7.8H9V5.7L6.5 7.8H-9Z"/>
    <rect x="9" width="4.8" y="-8.5" height="14.8" fill="#cdced0"/>
    <path d="M11.6-7.4V6" stroke="#53545a" stroke-width="2.1" stroke-dasharray="1.5 1.1"/>
    ${ink(n, 0, 0, 8.7)}</g>`
}

// On ice the whole strength assembly turns with the left rail.
function strength(c: Card, older: boolean) {
  const ice = c.type === 'ice'
  const transform = ice ? `translate(${older ? 23.5 : 24.5} 394) rotate(-90)` : 'translate(34.75 394.4)'
  const colors = ice ? (older ? ['#fff', '#f6f6f6', '#b5b5b5'] : ['#fafafa', '#ebebeb', '#bfbfc0'])
    : ['#cecece', '#fafafa', '#fff']
  return `<g transform="${transform}">
    <radialGradient id="str-feather"><stop offset=".74" stop-color="white"/><stop offset="1" stop-color="white" stop-opacity="0"/></radialGradient>
    <linearGradient id="str-shade" x2="0" y2="1">${stops(colors)}</linearGradient>
    <mask id="str-face"><circle r="16" fill="url(#str-feather)"/></mask>
    <circle r="16" fill="url(#str-shade)" mask="url(#str-face)"/>
    <path stroke="#828385" stroke-width="3.35" d="${ice ? 'M-28-5.5H-13M-28-11.8H-10M-28-18H13' : 'M-36 0H-21M-36 7.3H-17M-36 14.4H15'}"/>
    ${ink(c.strength ?? '-', 0, 0, 15, '#060608')}</g>`
}

// Agenda numerals have a fine white inset instead of the solid cost font.
const agendaPaths: Record<number, string> = {
  1: 'M-4-5L1-9V9',
  2: 'M-9-6Q-9-9-6-9H6Q9-9 9-6V-3Q9 0 6 0H-6Q-9 0-9 3V9H9',
  3: 'M-9-6Q-9-9-6-9H6Q9-9 9-6V-3Q9 0 6 0H-5.5M6 0Q9 0 9 3V6Q9 9 6 9H-6Q-9 9-9 6',
  4: 'M5 9V-9L-9 3H9',
}
function agendaInk(n: number, x: number, y: number, rim: string) {
  const d = agendaPaths[n]
  if (!d) throw Error('Unknown agenda figure ' + n)
  return `<g transform="translate(${x} ${y})" fill="none" stroke-linecap="round" stroke-linejoin="round">
    ${rim}
    <path d="${d}" stroke="#101013" stroke-width="5"/>
    <path d="${d}" stroke="#fff" stroke-width="1.95"/></g>`
}

function agenda(c: Card, older: boolean) {
  const crown = '<circle r="24" stroke="#fafafa" stroke-width="1"/><circle r="22" stroke="#b8b8bc" stroke-width=".55"/>'
  const cells = '<path stroke="#373438" stroke-opacity=".65" stroke-width=".7" ' +
    'd="M-14-6.5V-22L0-30 14-22V-6.5L28 1.5V17L14 25 0 17 -14 25 -28 17V1.5ZM-14-6.5L-8-3M14-6.5L8-3M0 10V17"/>'
  return agendaInk(c.advancement!, 265, older ? 33 : 34, crown) +
    agendaInk(c.points!, older ? 35.7 : 37, 190.5, cells)
}

function identity(c: Card) {
  const deck = ink(c.minSize, 0, 0, 9.6, '#121216')
  const limit = ink(c.limit!, 0, 0, 9.6)
  if (c.side === 'corp') return `
    <radialGradient id="minimum">${stops(['#fafafa', '#c2c3c3', '#85868e'])}</radialGradient>
    <radialGradient id="limit">${stops(['#636568', '#47474c', '#36363c'])}</radialGradient>
    <g transform="translate(33.4 289.1)"><circle r="15.1" stroke="white" stroke-width=".85" fill="url(#minimum)"/>${deck}</g>
    <g transform="translate(265 289.1)"><circle r="15.1" stroke="white" stroke-width=".85" fill="url(#limit)"/>${limit}</g>`
  const colors = c.faction === 'shaper' ? ['#31ad38', '#003206']
    : c.faction === 'anarch' ? ['#ef9050', '#4e1b04'] : ['#6cbffa', '#032640']
  const plate = 'M-14-4L-5-12H16V3L7 11H-14Z'
  return `
    <radialGradient id="link">${stops(colors)}</radialGradient>
    <linearGradient id="minimum" x2="0" y2="1">${stops(['#fff', '#aaa9ad'])}</linearGradient>
    <linearGradient id="limit" x2="0" y2="1">${stops(['#68686d', '#27272b'])}</linearGradient>
    <path d="M12.4 28.5L27 14.1H68.1V41L53.8 55.3H12.4Z" stroke="#131215" stroke-width="1.05" fill="url(#link)"/>
    <path d="M50 25.9H47.6V19.6H58V26H57 M54 24H56V31H45.4V24H46.6M50 25.9H54 M49.3 24H54" stroke="white" stroke-width=".7" fill="none"/>
    ${ink(c.link, 31.2, 39.3, 19)}${chip(c.memory ?? 4, true)}
    <g transform="translate(32 393.6)"><path d="${plate}" stroke="#101015" stroke-width="1" fill="url(#minimum)"/>${deck}</g>
    <g transform="translate(268 393.6)"><path d="${plate}" transform="scale(-1 1)" stroke="#101015" stroke-width="1" fill="url(#limit)"/>${limit}</g>`
}

export function reprintLines(c: Card, code: string) {
  const older = code.startsWith('28')
  const trim = reprintTrim(c, code)
  if (c.type === 'identity') return fit(trim + identity(c))
  if (c.type === 'agenda') return fit(trim + agenda(c, older))
  const cost = c.side === 'runner' ? dial(c.cost, older ? 41.5 : 42.25, older ? 39.25 : 40.25)
    : c.type === 'operation' ? dial(c.cost, 37.75, 36)
    : rez(c.cost!, c.type === 'upgrade' ? 31.1 : 31.6,
      code === '28004' ? 28.5 : older || c.type === 'upgrade' ? 29.5 : 30.5)
  return fit(trim + cost + (c.trash === null ? '' : trash(c.trash, older)) +
    (c.type === 'program' ? chip(c.memory!, false) : '') +
    (c.type === 'program' || c.type === 'ice' ? strength(c, older) : ''))
}
