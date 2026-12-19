import type { Card } from '../catalog.ts'

// Match the inks of the same FFG frame in later printings. Never infer a
// profile from the design ID: a reprint may have a different palette or crop.
export function frameGrade(c: Card, code: string) {
  if (code >= '26000' || code === '23100' || code === '23101') return
  return c.type === 'identity' ? identityGrade(c, code)
    : c.side === 'corp' ? corpGrade(c, code) : runnerGrade(c, code)
}

function transfer(ink: number[]) {
  // Cross-channel corrections for hue shifts. Alpha passes through.
  if (ink.length === 12) {
    const rows = [0, 4, 8].map(i => [...ink.slice(i, i + 3), 0, ink[i + 3]].join(' '))
    return '<feColorMatrix values="' + rows.join(' ') + ' 0 0 0 1 0"/>'
  }
  if (ink.length !== 27) throw Error('Invalid frame profile')
  return '<feComponentTransfer>' + ['R', 'G', 'B'].map((ch, i) => {
    const row = ink.slice(i * 9, i * 9 + 9).map(v => +v.toFixed(5))
    return '<feFunc' + ch + ' type="table" tableValues="' + row.join(' ') + '"/>'
  }).join('') + '</feComponentTransfer>'
}

// Feather out towards the printed frame, leaving the portrait entirely
// untouched. Stack narrow strokes to avoid a full-resolution blur.
function portraitMask(path: string) {
  const holes = path.slice(perimeter.length)
  return '<mask id="surface" maskUnits="userSpaceOnUse" x="0" y="0" width="300" height="419">' +
    '<rect width="300" height="419" fill="white"/><path id="holes" d="' + holes + '"/>' +
    [12, 8, 4, 2].map((w, i) => '<use href="#holes" stroke="black" stroke-linejoin="round" stroke-width="' +
      w + '" stroke-opacity="' + [0.2, 0.31, 0.55, 0.8][i] + '"/>').join('') + '</mask>'
}

export function frameScan(c: Card, code: string, src: string) {
  const ink = frameGrade(c, code)
  const image = 'width="300" height="419" preserveAspectRatio="none" href="' + src + '"/>'
  if (!ink) return '<image ' + image
  const path = c.type === 'identity' ? identitySurface(c, code)
    : c.side === 'corp' ? corpSurface(c, code) : runnerSurface(c, code)
  if (!path) throw Error('Missing frame surface: ' + code)
  const filter = '<filter id="ink" x="0" y="0" width="1" height="1" color-interpolation-filters="sRGB">' +
    transfer(ink) + '</filter>'
  if (path === perimeter) return filter + '<image filter="url(#ink)" ' + image
  const feather = c.type === 'identity'
  const surface = feather ? portraitMask(path) : '<clipPath id="surface"><path d="' + path + '"/></clipPath>'
  return '<defs>' + filter + surface + '</defs><image id="scan" ' + image +
    '<use href="#scan" filter="url(#ink)" ' + (feather ? 'mask' : 'clip-path') + '="url(#surface)"/>'
}

// Matched frame, corner badge and lower-panel samples in the two crops.
// Each sRGB channel has nine equally spaced knots, including black and white.
const identityRamps: Record<string, number[]> = {
  anarch: [
    0, 0.095, 0.194, 0.311, 0.453, 0.581, 0.693, 0.84, 1,
    0, 0.115, 0.228, 0.364, 0.47, 0.602, 0.737, 0.858, 1,
    0, 0.137, 0.252, 0.358, 0.477, 0.603, 0.725, 0.848, 1,
  ],
  criminal: [
    0, 0.139, 0.249, 0.369, 0.489, 0.617, 0.736, 0.867, 1,
    0, 0.11, 0.221, 0.345, 0.47, 0.592, 0.721, 0.858, 1,
    0, 0.099, 0.2, 0.319, 0.448, 0.566, 0.688, 0.812, 1,
  ],
  shaper: [
    0, 0.116, 0.224, 0.339, 0.468, 0.599, 0.733, 0.869, 1,
    0, 0.116, 0.227, 0.341, 0.462, 0.597, 0.72, 0.855, 1,
    0, 0.127, 0.238, 0.358, 0.475, 0.597, 0.719, 0.852, 1,
  ],
  haas_bioroid: [
    0, 0.101, 0.205, 0.337, 0.467, 0.597, 0.723, 0.857, 1,
    0, 0.113, 0.229, 0.349, 0.479, 0.604, 0.726, 0.859, 1,
    0, 0.09, 0.195, 0.319, 0.442, 0.575, 0.705, 0.822, 1,
  ],
  jinteki: [
    0, 0.092, 0.188, 0.301, 0.432, 0.561, 0.699, 0.84, 1,
    0, 0.124, 0.241, 0.36, 0.484, 0.609, 0.731, 0.858, 1,
    0, 0.13, 0.25, 0.368, 0.482, 0.602, 0.718, 0.846, 1,
  ],
  nbn: [
    0, 0.09, 0.194, 0.323, 0.453, 0.59, 0.722, 0.84, 1,
    0, 0.111, 0.223, 0.348, 0.478, 0.602, 0.731, 0.862, 1,
    0, 0.139, 0.264, 0.381, 0.487, 0.61, 0.732, 0.856, 1,
  ],
  weyland_consortium: [
    0, 0.107, 0.22, 0.344, 0.454, 0.593, 0.738, 0.868, 1,
    0, 0.104, 0.218, 0.342, 0.454, 0.582, 0.735, 0.86, 1,
    0, 0.11, 0.219, 0.34, 0.449, 0.583, 0.719, 0.847, 1,
  ],
}

function identityGrade(c: Card, code: string): number[] | undefined {
  // The palette changed before the crop did. Nasir still has early ink,
  // The Foundry and Quetzal do not. SYNC's back uses the earlier palette.
  if (code > '06017' && code !== '09001/1') return
  return identityRamps[c.faction]
}

const perimeter = 'M0 0H300V419H0Z'

// Even-odd cutouts protect the illustrations. The large Runner emblems
// behind the portraits already have their own correction in the source.
function identitySurface(c: Card, code: string): string {
  if (!identityGrade(c, code)) return ''
  if (c.side === 'corp') {
    // Follow the angled title strip and bottom rail. The illustration can
    // extend above the title. The central megacorp logos are artwork too.
    // Jinteki's small black-and-white tree needs no chromatic correction.
    const tree = c.faction === 'jinteki' ? 'M15 31a17 17 0 1 0 34 0a17 17 0 1 0 -34 0Z' : ''
    // Revised Core reuses these central emblems. Jinteki's silver
    // medallion already matches, but the red behind it does not.
    if (code === '01093' || code === '01080' || code === '02010') return perimeter
    if (code === '01067') return perimeter + tree + 'M45 180a105 105 0 1 0 210 0a105 105 0 1 0 -210 0Z'
    return perimeter + 'M40 0H261V15H40Z' +
      'M25 69H200L223 44H252L264 33L275 44V284H256L248 292H159L150 299H25Z' + tree
  }

  // Keep the halo, gear, and the faction emblem behind the figure intact.
  // Some holograms and Noise's weapon extend beyond the inner halo.
  const left = code === '05028' ? 'M90 53L5 77V174L37 189V240L66 245'
    : code === '03028' ? 'M89 39L38 78L43 140Q35 201 72 237L48 282'
    : code === '03029' ? 'M90 53Q42 92 40 132L16 148V186L40 204L53 235'
    : code === '01001' ? 'M90 53Q12 133 59 225L5 254V275L39 276L49 290'
    : 'M90 53Q12 135 58 220L49 266'
  // The Anarch brush strokes extend into the right-hand margin.
  const right = c.faction === 'anarch' ? 'L271 180L300 174V99L272 107'
    : code === '05028' ? 'L274 158L298 133L278 76'
    : c.faction === 'shaper' ? 'L270 174L288 151L274 134' : 'L275 131'
  return perimeter + left + 'L51 293H238L260 247' + right + 'L272 50H138L122 35H99Z'
}

// The early prints and the champion cards have a slightly wider crop.
// Boundaries sit on the bevel on the frame side of the illustration.
// Thin translucent elements over art (strength/rez badges, spires and
// the honeycomb in ice) must retain the color of the underlying picture.
function corpSurface(c: Card, code: string): string {
  if (code >= '26000' || code === '23101' || c.side !== 'corp') return ''
  const early = code < '06061' || code.startsWith('14') || code.startsWith('23')
  switch (c.type) {
    case 'asset':
      return early
        ? 'M0 69H28V176L40 188H71L81 198H132L141 205H262L278 191V78L270 68V38L255 22V11H210L197 0H300V419H0Z'
        : 'M0 65H25V174L38 187H69L79 197H130L140 204H261L278 189V76L268 66V34L255 19V7H210L201 0H300V419H0Z'
    case 'agenda':
      // Also leave the sliver of the illustration above the title clear.
      return early
        ? 'M0 0H96V14H235V0H300V69L284 45H49C27 70 20 119 34 159C51 209 105 244 166 244C227 244 282 212 300 161V419H0Z'
        : 'M0 0H95V9H234V0H300V66L283 39H46C24 66 17 118 31 156C48 208 104 243 165 243C226 243 281 209 300 157V419H0Z'
    case 'operation':
      // The artwork extends to both edges and above the right of the header.
      return early
        ? 'M0 0H120V10H300V35H135Q47 51 36 97L17 98L0 108ZM0 285L16 275V234H180Q241 211 300 161V419H0Z'
        : 'M0 0H119V6H300V31H132Q44 48 33 94L16 95L0 104ZM0 284L14 274V233H178Q240 211 300 158V419H0Z'
    case 'upgrade':
      // Sky between the spires and the narrow gap beside the strip is art.
      return early
        ? 'M0 229H21L12 211H225L237 229H300V419H0Z'
        : 'M0 229H18L10 209H224L236 229H300V419H0Z'
    case 'ice':
      return early
        ? 'M0 0H300V419H268V216H51V297H32V353H0Z'
        : 'M0 0H300V419H267V214H49V295H30V353H0Z'
    default: return ''
  }
}

// Each row is an sRGB channel at nine equally spaced input levels. Fit
// to unchanged printing elements, with black and white held fixed.
const early = [
  0, 28, 57, 86, 115, 149, 186, 219, 255,
  0, 32, 60, 89, 121, 154, 186, 220, 255,
  0, 33, 60, 88, 118, 151, 183, 217, 255,
]
const haas = [...early.slice(0, 18), 0, 29, 54, 83, 116, 150, 182, 215, 255]
const jinteki = [0, 29, 55, 81, 110, 147, 186, 219, 255, ...early.slice(9)]
// A few first-year scans have significantly lighter shadows than their peers.
const faded = new Set(['01068', '01096', '01099', '01106', '02072', '02092', '02100'])
const shadows = [
  0, 24, 47, 77, 107, 140, 176, 213, 255,
  0, 22, 44, 79, 115, 148, 181, 214, 255,
  0, 22, 44, 78, 115, 147, 180, 210, 255,
]
// Two neutral ice scans share a cool, dark cast absent from the others.
const neutralIce = [
  0, 37, 79, 116, 146, 174, 212, 244, 255,
  0, 37, 79, 116, 144, 170, 206, 237, 255,
  0, 37, 79, 116, 143, 171, 203, 233, 255,
]

function corpGrade(c: Card, code: string): number[] | undefined {
  if (c.side !== 'corp' || c.type === 'identity' || code === '01109') return
  // Interns has blue highlights and yellow shadows on a neutral frame.
  if (code === '04060') return [
    0, 30, 62, 94, 125, 156, 193, 247, 255,
    0, 32, 64, 96, 128, 160, 193, 238, 255,
    0, 38, 70, 102, 133, 165, 196, 227, 255,
  ].map(x => x / 255)
  if (code === '14010' || code === '14011') return neutralIce.map(x => x / 255)
  // The first Lunar pack mixes print profiles. Most later scans already
  // match the reference within the noise of the JPEGs.
  const half = ['01056', '01057', '01105', '06001', '06002'].includes(code)
    || (code >= '23001' && code <= '23054')
  if (code >= '06000' && !half && code !== '06004' && code !== '06009' && code !== '06010') return
  const curve = faded.has(code) ? shadows
    : c.faction === 'haas_bioroid' ? haas : c.faction === 'jinteki' ? jinteki : early
  return curve.map((x, i) => half ? (x / 255 + (i % 9) / 8) / 2 : x / 255)
}

// Registration is in the same 300 × 419 coordinates as the text plates.
// End a few pixels inside the bezel to allow for differences in trimming.
// The program's floating hexagons overlay art and have no common opaque edge.
function runnerSurface(c: Card, code: string): string {
  if (code === '23100' || code >= '26000') return '' // Full-bleed prize card, no shared frame.
  const loose = code < '06061' || code.startsWith('23') || code === '07044'
  switch (c.type) {
    case 'event':
      return `M0 0H300V419H0V270Q24 249 54 249H203C230 238 251 221 267 204Q269 186 294 157C297 98 264 58 215 ${loose ? 34 : 30}H67Q64 14 41 9H0Z`
    case 'hardware':
      return `M64 0H300V419H0V70H9V217L20 230H51V${loose ? 213 : 210}H294V27L274 ${loose ? 12 : 8}H64Z`
    case 'program':
      return `M0 ${loose ? 195 : 191}H300V419H0Z`
    case 'resource': {
      const low = code === '01029' || code === '01030' || code === '02025'
      return `M68 ${low ? 15 : loose ? 11 : 7}H263V0H300V419H0V172H65V177Q166 179 250 208L263 226V${low ? 32 : loose ? 29 : 25}H68Z`
    }
    default: return ''
  }
}

// Matched on shared, registered paper, rails and badges against later printings.
// Some Core and Genesis images are scans with a different cast from the digital plates.
const inks: Record<string, number[]> = {
  anarch: [
    0.891, 0.133, 0, -0.025,
    -0.007, 0.932, 0.078, -0.009,
    0.029, -0.107, 1.073, -0.009,
  ],
  orangeScan: [
    0, 0.07, 0.159, 0.259, 0.39, 0.538, 0.694, 0.843, 1,
    0, 0.02, 0.169, 0.34, 0.468, 0.607, 0.738, 0.874, 1,
    0, 0.035, 0.182, 0.332, 0.493, 0.608, 0.725, 0.849, 1,
  ],
  orangeEvent: [
    0.961, 0.178, -0.087, -0.042,
    0.055, 1.046, -0.039, -0.058,
    0.011, 0.075, 0.967, -0.055,
  ],
  red: [
    0.903, 0.172, -0.048, -0.022,
    0.09, 0.976, -0.047, -0.018,
    0.096, 0.055, 0.87, -0.023,
  ],
  interface: [
    0, 0.095, 0.22, 0.384, 0.488, 0.647, 0.774, 0.918, 1,
    0, 0.071, 0.229, 0.384, 0.524, 0.673, 0.803, 0.934, 1,
    0, 0.079, 0.238, 0.391, 0.537, 0.662, 0.803, 0.922, 1,
  ],
  orangeProgram: [
    0, 0.106, 0.213, 0.319, 0.431, 0.549, 0.682, 0.856, 1,
    0, 0.109, 0.22, 0.339, 0.461, 0.581, 0.742, 0.867, 0.982,
    0, 0.11, 0.229, 0.362, 0.477, 0.602, 0.723, 0.828, 0.982,
  ],
  criminal: [
    0.977, 0.06, -0.039, -0.002,
    0.078, 1.014, -0.081, -0.015,
    0.156, 0.058, 0.797, -0.021,
  ],
  blueScan: [
    1.472, 0.154, -0.598, -0.041,
    0.148, 1.026, -0.15, -0.03,
    0.286, 0.104, 0.642, -0.044,
  ],
  blueFaded: [
    0, 0.039, 0.111, 0.241, 0.359, 0.512, 0.631, 0.773, 0.997,
    0, 0.078, 0.175, 0.308, 0.452, 0.568, 0.695, 0.829, 0.982,
    0, 0.094, 0.198, 0.317, 0.446, 0.566, 0.674, 0.805, 0.982,
  ],
  lunarBlue: [
    1.059, -0.022, -0.042, 0,
    0.098, 0.968, -0.073, 0,
    0.172, 0.012, 0.814, -0.007,
  ],
  violet: [
    1.235, 0.074, -0.293, -0.017,
    -0.045, 1.026, 0.027, -0.011,
    0.143, 0.092, 0.761, -0.008,
  ],
  blueResource: [
    1.354, 0.103, -0.456, -0.017,
    0.025, 1.038, -0.072, -0.006,
    0.191, 0.142, 0.671, -0.025,
  ],
  shaper: [
    0, 0.118, 0.235, 0.354, 0.473, 0.604, 0.735, 0.868, 1,
    0, 0.113, 0.225, 0.341, 0.465, 0.593, 0.724, 0.856, 1,
    0, 0.129, 0.244, 0.354, 0.472, 0.596, 0.721, 0.851, 1,
  ],
  lime: [
    0.976, 0.02, 0.013, -0.009,
    0.24, 0.811, -0.053, 0,
    0.11, 0.095, 0.786, -0.001,
  ],
  greenScan: [
    0, 0.051, 0.129, 0.259, 0.412, 0.551, 0.708, 0.845, 0.993,
    0, 0.086, 0.18, 0.291, 0.434, 0.578, 0.726, 0.865, 0.982,
    0, 0.082, 0.191, 0.338, 0.464, 0.595, 0.724, 0.84, 0.982,
  ],
  neutral_runner: [
    0, 0.117, 0.23, 0.343, 0.471, 0.598, 0.729, 0.863, 1,
    0, 0.119, 0.232, 0.345, 0.471, 0.598, 0.725, 0.86, 0.996,
    0, 0.114, 0.223, 0.334, 0.46, 0.586, 0.707, 0.841, 0.985,
  ],
  grayScan: [
    0, 0.084, 0.18, 0.301, 0.434, 0.561, 0.71, 0.852, 0.991,
    0, 0.091, 0.193, 0.318, 0.448, 0.567, 0.717, 0.851, 0.983,
    0, 0.077, 0.167, 0.282, 0.414, 0.539, 0.686, 0.824, 0.982,
  ],
}

function runnerGrade(c: Card, code: string): number[] | undefined {
  switch (code) {
    case '02002': case '02021': return inks.orangeScan
    case '02101': return inks.orangeEvent
    case '06013': return inks.red
    case '07044': return inks.interface
    case '02004': case '02061': case '02062': return inks.orangeProgram
    case '02023': case '02044': return inks.blueScan
    case '02084': case '02086': return inks.blueFaded
    case '06015': case '06016': return inks.lunarBlue
    case '01029': case '01030': return inks.violet
    case '02025': return inks.blueResource
    case '01045': case '01046': case '06018': case '06019': return inks.lime
    case '01038': case '01043': case '02088': case '02089': return inks.greenScan
    case '02028': return inks.grayScan
  }
  if (code <= '06020' || code === '23001' || code === '23013') return inks[c.faction]
}
