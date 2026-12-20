import type { Card } from '../../catalog.ts'
import { corpRegistration } from './corpRegistration.ts'
import { runnerRegistration } from './runnerRegistration.ts'
import { setMark } from './setMarks.ts'

// Copyright years refer to the printing, not the release date of the pack.
// The second date is absent on most Core, Genesis and C&C prints, and on
// some (but not all) Spin prints, even within a single pack.
const years: Record<number, number> = {
  1: 2012, 2: 2012, 3: 2013, 4: 2013, 5: 2014, 6: 2014, 7: 2014,
  8: 2015, 9: 2015, 10: 2015, 11: 2016, 12: 2017, 13: 2016, 14: 2016,
  20: 2017, 21: 2017, 22: 2018, 23: 2018,
}
const earlyDated: Record<number, number[]> = {
  1: [25, 36, 41, 87, 98, 111],
  2: [9, 16, 18, 19, 22, 39, 50, 58, 63, 68, 70, 76, 79, 95, 104, 119, 120],
  3: [5, 7, 8, 9, 11, 16, 17, 19, 20, 24, 26, 32, 40, 41, 42, 43, 44, 48, 51],
}
const spinUndated = [2, 3, 21, 24, 31, 32, 37, 41, 42, 43, 52, 54, 58, 60, 73, 74, 75, 83, 85, 89, 97, 99, 101, 102, 107, 109, 113, 117, 119, 120]

// Number of copies in the original Core box, indexed by position minus one.
// These small squares next to the set symbol are distinct from influence.
const coreCopies = '12333122222322121233332122222212132332221232221233333133223223221213331222223311222222333321132123222233233233323'

type Placement = [start: number, mark: number, center: number]
const footers: Record<string, Placement> = {
  event: [30.3, 232.1, 402], hardware: [72.4, 225.8, 404],
  program: [80.1, 225.8, 402.3], resource: [12.5, 218, 401.6],
  asset: [128, 266.2, 401.5], operation: [128, 264.5, 402.3],
  agenda: [129.7, 268, 401.3], upgrade: [129.7, 266.2, 401.6],
}
function placement(c: Card, set: number): Placement {
  if (c.type === 'ice') return [206.1, set === 14 ? 339 : 348.1, 281.6]
  if (c.type !== 'identity') return footers[c.type]
  if (c.side === 'runner') return [set === 13 ? 75.2 : 82, 340.6, 284.6]
  if (set < 3) return [140.1, 273.7, 284.6]
  return [141.5, set === 11 ? 272.7 : set === 3 ? 369.5 : set === 7 ? 375 : 373.3, 284.6]
}

// Sampled upper and lower foil tones for the two ends of each footer.
// Only replace the ink itself and its fringe; keep the span between them.
const tones: Record<string, Record<string, string>> = {
  agenda: {
    haas_bioroid: '4a4f4a 575755 4d4e4b 4d4f49',
    jinteki: '2f2e29 555147 2f2e24 494b3e',
    nbn: '4d4f4d 5a5b56 4f514d 4c4d4c',
    neutral: '4e4e4c 565857 50504e 4e504f',
    weyland_consortium: '383937 444945 373b39 383a37',
  },
  asset: {
    haas_bioroid: '060606 49453e 0c0d08 39352c',
    jinteki: '16140e 48433e 10100c 3a3431',
    nbn: '060604 4a4741 0b0c09 373330',
    neutral: '050704 49453d 0c0c0b 38352e',
    weyland_consortium: '141410 4a423b 13100b 3c3630',
  },
  event: {
    adam: '231d16 211d15 28211a 191309',
    anarch: '3f201b 2e120d 3e2119 2b0a06',
    apex: '1f1f1d 52171c 1f1f1d 430a0b',
    criminal: '0d141a 131c22 333d3f 132b34',
    neutral: '5f5f5d 83827e 636260 81807e',
    shaper: '303e2d 2c5327 394732 2d5b27',
    sunny_lebeau: '12110f 1b1a18 131414 090b08',
  },
  hardware: {
    adam: '261f18 42352c 251f19 372d24',
    anarch: '240a03 432017 280b05 3a1712',
    apex: '300908 5a1b1e 1c0102 340703',
    criminal: '01050a 152834 010106 030d13',
    neutral: '4d4d4d 777978 3c3c3b 565857',
    shaper: '0f2912 274528 112a15 19381d',
    sunny_lebeau: '1a1e1d 2f3535 1a1d1c 272d2d',
  },
  ice: {
    haas_bioroid: '202528 2e3336 2e323a 303338',
    jinteki: '151716 2e2e2e 242321 242423',
    nbn: '292d29 353a34 2f302d 2e332d',
    neutral: '1b1f22 303434 2a2e2f 262b2a',
    weyland_consortium: '202928 2f3533 2a3634 2d3333',
  },
  operation: {
    haas_bioroid: '282725 4c4e4d 282725 444442',
    jinteki: '4d4e41 646357 4e5043 5b594f',
    nbn: '2c2e28 4c4e4d 2e2e2f 414641',
    neutral: '2d2d2b 4d4f4e 2f302e 454746',
    weyland_consortium: '302f30 4f4f4d 312f2d 444743',
  },
  program: {
    adam: '2a2823 2d2e2b 352d22 332619',
    anarch: '2e2f2a 37342c 423d3a 383c34',
    apex: '271717 2a201d 321816 2f1913',
    criminal: '142c3d 163746 264052 1d3b49',
    neutral: '2e2d2b 3a3935 3f3e3a 3c3b37',
    shaper: '2e302b 343634 41423d 3d3b37',
    sunny_lebeau: '0e100f 1c1e1b 0e0f11 0b0d0c',
  },
  resource: {
    adam: '676460 777673 746f66 827b72',
    anarch: '8b6547 99755a 6b584c 796352',
    apex: '616160 747371 696866 7a7977',
    criminal: '25394f 414d62 143b4a 1a4b5a',
    neutral: '63625e 76726f 676664 757573',
    shaper: '6a7662 7c8873 5f6756 67725a',
    sunny_lebeau: '656563 777674 71706e 7d7c7a',
  },
  upgrade: {
    haas_bioroid: '0e0f09 3c3a30 0d0e05 2f2f27',
    jinteki: '4e4d40 666659 4d4e44 5d5a4e',
    nbn: '0f0f0a 3f3930 0d0f09 2e2f26',
    neutral: '0c0c0a 42413d 0c0d08 2e2d29',
    weyland_consortium: '0f0f09 403936 100e0a 312d29',
  },
}

function ribbon(id: string, from: number, to: number, a: string, b: string) {
  const width = to - from + 6
  const box = `x="${from - 3}" y="-6" width="${width}" height="12"`
  return `<linearGradient id="${id}" x2="0" y2="1">` +
    `<stop stop-color="#${a}" stop-opacity="0"/><stop offset=".095" stop-color="#${a}"/>` +
    `<stop offset=".895" stop-color="#${b}"/><stop offset="1" stop-color="#${b}" stop-opacity="0"/></linearGradient>` +
    fade(id, box, 3.5 / width) +
    `<rect ${box} fill="url(#${id})" mask="url(#${id}Mask)"/>`
}

function fade(id: string, box: string, fraction: number, vertical = false) {
  return `<linearGradient id="${id}Ends" ${vertical ? 'x2="0" y2="1"' : ''}>` +
    `<stop/><stop offset="${fraction.toFixed(4)}" stop-color="white"/>` +
    `<stop offset="${(1 - fraction).toFixed(4)}" stop-color="white"/><stop offset="1"/></linearGradient>` +
    `<mask id="${id}Mask" maskUnits="userSpaceOnUse" ${box}><rect ${box} fill="url(#${id}Ends)"/></mask>`
}

// The identity rail is translucent over a different illustration on every
// print. Continue the nearest clean strip of the fitted, graded plate beneath
// *both* credits, instead of flattening the changing highlights to a solid.
function identityRail(top: number, end: number, trim: ReturnType<typeof corpRegistration>) {
  const { x, y, sx, sy } = trim
  const h = end - top
  const box = `x="278.5" y="${top}" width="12.2" height="${h}"`
  return fade('railWidth', box, .11) + fade('railHeight', box, 5 / h, true) +
    '<g mask="url(#railWidthMask)"><g mask="url(#railHeightMask)">' +
    `<svg ${box} viewBox="${x + 290.6 * sx} ${y + top * sy} ${6 * sx} ${h * sy}" preserveAspectRatio="none">` +
    '<use href="#plate"/></svg>' + `<rect ${box} opacity=".14"/></g></g>`
}

function ink(label: string, x: number, length: number, promo = false) {
  const color = promo ? 'fill="#161415"' :
    'fill="#fff" stroke="#241f1d" stroke-width=".55" stroke-opacity=".5" paint-order="stroke"'
  return `<text x="${x}" y="${promo ? 1.7 : 2.6}" font-family="Arial,sans-serif" font-size="${promo ? 5.4 : 8.1}" textLength="${length}" lengthAdjust="spacingAndGlyphs" ${color}>${label}</text>`
}

// The two full-bleed Champion prints have a dark medallion on pale
// paper, alongside the artist, and no collector number.
function champion(code: string, notice: string) {
  const runner = code === '23100'
  const start = runner ? 158.5 : 141
  const stamp = runner ? 41 : 22.6
  const tone = runner ? 'eae9ea' : 'eeebe7'
  return `<g transform="translate(0 ${runner ? 409 : 410})">` +
    ribbon('legalPaper', start - 2, start + 108, tone, tone) + ink(notice, start, 106, true) +
    `<g transform="translate(${stamp} ${runner ? -.6 : .1})">` + ribbon('legalStamp', -5, 5, tone, tone) +
    '<circle cy="-1.1" r="3.9" fill="#272525"/>' +
    '<path d="M-3 3h6l.8 1.5h-7.6Z" fill="#272525"/>' +
    '<g transform="translate(0 -1.1) scale(.57)">' + setMark(1, 1) + '</g></g></g>'
}

export function legalCredits(c: Card, code: string): string {
  if (code >= '26000') return ''
  const set = Number(code.slice(0, 2))
  const n = Number(code.slice(2, 5)) // Reverse faces share the front's number.
  const year = years[set]
  if (!year) throw Error('Missing print year: ' + code)
  const dated = set < 4 ? earlyDated[set].includes(n) : set !== 4 || !spinUndated.includes(n)
  const notice = `© ${year} Wizards of the Coast LLC. © ${dated ? year + ' ' : ''}FFG`
  if (code === '23100' || code === '23101') return champion(code, notice)

  const width = dated ? 119.6 : 105.4
  const trim = c.side === 'runner' ? runnerRegistration(c, code) : corpRegistration(code)
  const [start, mark, center] = placement(c, set)
  const id = c.type === 'identity'
  const turn = id || c.type === 'ice' ? `translate(${center} 419) rotate(-90)` : `translate(0 ${center})`
  // The supplied Core scans of Cyberfeeder and Anonymous Tip use
  // preview numbering, with neither an expansion mark nor copy squares.
  const preview = code === '01005' || code === '01083'
  // Revised Core lists Weyland before Jinteki and NBN in the database.
  // On the printed cards Weyland comes last, at positions 108–123.
  const offset = set === 20 && n >= 77 && n <= 123 ? (n < 93 ? 31 : -16) : 0
  const number = code === '14010' ? 'C6.3' : code === '14011' ? 'C7.3' : String(preview ? n + 2 : n + offset)
  const slot = code === '01005' ? 245.5 : code === '01083' ? 275.4 :
    id && c.side === 'corp' && mark > 350 ? 383 : mark + (set === 13 && c.type === 'ice' ? 10 : 6.4)
  const length = number.length * 4.2
  const copies = set === 1 && !preview ? Number(coreCopies[n - 1]) : 0
  let dots = ''
  for (let i = 0; i < copies; i++) {
    dots += `<rect x="-12" y="${1.6 - i * 2.35}" width="1.8" height="1.8"/>`
  }
  const color = set === 14 ? '#fadd34' : set === 10 && id && c.side === 'corp' ? '#141211' : '#fff'
  const die = preview ? '' : `<g transform="translate(${mark} 0)" fill="${color}">${dots}${setMark(set, n)}</g>`
  const end = slot + length + 2
  let rail = '', backing = ''
  if (id) {
    rail = identityRail(415 - end, 425 - start, trim)
  } else {
    const [a, b, l, r] = (tones[c.type][c.faction] ?? tones[c.type].neutral).split(' ')
    backing = ribbon('legalFoil', start - 2, start + width + 2, a, b) +
      ribbon('legalMark', preview ? slot - 2 : mark - (copies ? 14 : 7), end, l, r)
  }
  return `<g transform="translate(${trim.x} ${trim.y}) scale(${trim.sx} ${trim.sy})">` + rail +
    `<g transform="${turn}">` + backing + ink(notice, start, width) + die + ink(number, slot, length) + '</g></g>'
}
