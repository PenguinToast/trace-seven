import type { Card } from '../../catalog.ts'
import { runnerRegistration } from './runnerRegistration.ts'

// FFG used the same designs for the corner insignia and the much larger
// watermarks in the rules panels. The paths follow those larger outlines.
// The grey-white keyline separates the insignia from the influence rail.
function emblem(ground: string, mark: string, colors: string[]) {
  const stops = colors.map((color, i) =>
    `<stop offset="${i / (colors.length - 1)}" stop-color="#${color}"/>`).join('')
  return `<linearGradient id="emblem" x2="0" y2="1">${stops}</linearGradient>` +
    '<linearGradient id="keyline" x2=".36" y2="1"><stop stop-color="#fff"/>' +
    '<stop offset=".6" stop-color="#f1f2ed"/><stop offset="1" stop-color="#cdd2d7"/></linearGradient>' +
    `<path fill="#f6f5f1" stroke="url(#keyline)" stroke-width="2" stroke-linejoin="round" d="${ground}"/>` +
    `<g fill="url(#emblem)"><path id="runnerInk" fill-rule="evenodd" d="${mark}"/></g>`
}

function criminal(type?: string) {
  const head = 'M-.5-10.55C-5.7-10.5-9.35-6.95-9.15-2.3L-9-1.75Q-8.55-3.18-7.05-3.24L-2.5-1.62H-.5Z'
  const jaw = 'M.48-10.6 1.28-10.9 1.75-9.68 3.96-9.61 4.85-8.27 5.76-8.44 5.4-7.2 6.22-7.84 6.57-7.14 8.88-6.34 9-4.37 8.57-3.04 9.24-1.77 8.17-1.97 8.13-.73 10.02.04C9.53 2.32 7.19 3.53 6.52 7.97Q4.37 10.73 0 11.6Q-4.42 10.7-6.38 8.08L-6.76 5.94-8.89 5.04-9.18 4.13-10.04 3.78-8.59 2.53Q-9.83 1.22-10.2.23L-8.08-.23Q-7.03 2.15-4.51 1.99Q-2.44 1.98-1.62-.28H.48Z'
  const eye = 'M-6.88-2.03-2.68-.64C-3.15 1.92-7.94 1.37-6.88-2.03Z'
  const chips = 'M7.35-8.33 8.05-9.18 9.12-9.24 8.8-8.47Z M7.14-7.82 8.45-8.15 7.26-7.42Z'
  const cuts = 'M1.93-.66 7.04-2.65C8.75 1.13 3.49 2.49 1.93-.66Z M0 .2Q-1.7 1.24-1.77 3.48L0 2.4 1.74 3.48Q1.5 1.13 0 .2Z ' +
    'M.32 7.79 1.95 7.05 2.26 7.32C4.83 6.85 5.37 5.79 4.75 3.85H7.24Q5.88 6.24 5.84 7.59 3.48 10.05.31 10.64Z ' +
    'M-6.63 3.78H-5.2V5.44L-6.15 5.26Z M-4.86 3.78-3.88 4.1V5.97L-4.86 5.5Z M-6.06 5.78Q-4.55 5.84-3.91 6.7V7.33Q-4.75 6.65-5.99 6.49Z ' +
    'M-5.82 6.82-5.23 7.01V8.15L-5.71 7.65Z M-4.98 7.13-3.91 7.84V9L-4.98 8.3Z ' +
    'M-3.56 5.93-2.1 6.68V8.61L-3.56 7.86Z M-3.56 8.23-2.1 8.96V9.93L-3.56 9.23Z ' +
    'M-1.72 6.89-.09 7.7V9.37L-1.72 8.76Z M-1.72 9.13-.09 9.73V10.61L-1.72 10.08Z'
  // Event and hardware badges straddle the dark footer. Program badges
  // sit on pale hexagons instead, keeping the lower jaw lighter.
  const tones = type === 'identity' ? ['293e67', '436298', '364c78']
    : type === 'program' ? ['233858', '364c78', '566897']
    : type === 'resource' ? ['354462', '142134', '253856']
    : ['31466c', '465f93', '182637', '122135', '26374d']
  return emblem(head + eye + jaw + chips + 'M-7-2-1-1V1H-7Z', head + eye + jaw + chips + cuts, tones)
}

function shaper() {
  const diamond = 'M0-11.3 11.3 0 0 11.3-11.3 0Z'
  const cut = 'M0-11.3 7.12-4.2 6.36-3.14 0-8.94-9.48.07-5.26 4.57-6.36 4.96-11.3 0Z ' +
    'M8.82-2.56 11.3 0 0 11.3-3.91 7.4-2.86 6.93 0 9.75 9.64.04 8.01-1.68Z'
  const prism = 'M0-7.4 6.2 3.36H2.84L4.04 2.5H4.73L0-5.57-4.8 2.5H-.56L-1.9 3.36H-6.22Z ' +
    'M-.07-4.67.37-3.95-1.35-2.81Z M1.85-5.67 2.35-5.15 2.01-4.91Z'
  const orbit = 'M-9.05 2.78-8.33 3.49C-10.68 7.82-5.28 6.73 3.35.98L4.01 2.08C-5.7 9.03-13.14 9.57-9.05 2.78Z ' +
    'M-7.75 1-3.34-2.81-4.58-.61-6.9 1.87Z M4.76-.23Q10.15-4.82 8.84-6.74 10.9-5.22 5.4.91Z ' +
    'M6.76-6.92Q8.58-7.34 8.9-6.66Z'
  return emblem(diamond + orbit, cut + prism + orbit, ['73863b', '586e2d', '647a39'])
}

function anarch(type?: string) {
  const eye = 'M-13.5-4Q-7.6-6.97-5.4-6.11L' + (type === 'identity' ? '-7.5-11' : '-5.96-8.62') +
    '-4.32-6.19Q-1.12-5.61 5.28-1.31L9.39-2.83 9.26-2.53 14.12-4.73 10.33-2.64 12.68-3.17 6.51-.32 11.28 3.49 10.74 3.41 11.59 4.12C6.48 5.5 2.94 7.74-1.59 5.64L-3.87 13.14-3.46 9.96-4.17 12-2.86 5.12Q-6.11 3.26-13.5-4Z'
  const cuts = 'M-11.85-3.75Q-8.94-5.64-4.95-4.61L-4.62-3.65-6.26-3.9-5.26-3.49-7.47-3.02-4.55-3.28-4.88-2.55-4.15-2.8-1.61 1.47-2.41 3.47Q-5.06 2.11-4.93-.6-5.75.61-5.43 1.85Z ' +
    'M-3.01-2.98Q.77-1.89 2.48-.74L-.55.65Z M-.75 2.28 3.35.29Q4.83 4.3-1.08 3.88Z ' +
    'M4.88.75 8.76 3.74Q4.38 5.48 2.1 5.07 5.42 3.86 4.88.75Z'
  return emblem(eye, eye + cuts, ['b44029', 'ca4825', 'a82d16', '991c11'])
}

export function runnerIcon(faction: string, x: number, y: number, scale = 1, type?: string): string {
  const icon = faction === 'criminal' ? criminal(type) : faction === 'shaper' ? shaper()
    : faction === 'anarch' ? anarch(type) : minorIcon(faction)
  return icon ? `<g transform="translate(${+x.toFixed(2)} ${+y.toFixed(2)}) scale(${+scale.toFixed(4)})">${icon}</g>` : ''
}

export function runnerBadge(c: Card, code: string): string {
  if (c.side !== 'runner' || c.faction === 'neutral_runner' || c.type === 'identity' || code >= '26000' || code === '23100') return ''
  const { x, y, sx, sy } = runnerRegistration(c, code)
  const cx = c.faction === 'adam' ? 274.9 : 275.8
  const cy = c.faction === 'apex' ? 398.6 : 398
  return runnerIcon(c.faction, x + sx * cx, y + sy * cy, (sx + sy) / 2, c.type)
}

// The small FFG mini-faction marks share the silhouettes printed as watermarks.
function minorIcon(faction: string): string {
  const outline = (d: string, fill: string) =>
    '<path d="' + d + '" fill="white" stroke="white" stroke-width="2.3" stroke-linejoin="round"/>' +
    '<g fill="' + fill + '" color="' + fill + '"><g id="runnerInk"><path d="' + d + '" fill-rule="evenodd"/>'
  if (faction === 'sunny_lebeau') {
    return outline('M-10.2-11.6H10.2V4.6Q10.2 11.7 0 14Q-10.2 11.7-10.2 4.6Z ' +
      'M-8.8-10.2H8.8V4.6Q8.8 10.4 0 12.5Q-8.8 10.4-8.8 4.6Z', '#66676a') +
      '<path d="M-4.9-8.7 4.7-1.5-2 .2-5 3.9-3.3 0-5-3.1-2.4-1.2 0-1.9-4.6-5.3Z ' +
      'M1.9-5.2 5.2-7.9 3.9-3.7Z M.2 1.8 3.8 .2 1 8-1.7 10.1Z"/></g></g>'
  }
  if (faction === 'adam') {
    return '<circle r="7.7" fill="white"/>' + outline(
      'M-10.9 3.9-10.5-3.9-9.1-6.5-8.3-6.1Q-5.8-8.9-3.7-8.8L-3.5-10.3-1.7-9.5-1.2-6.6A7 7 0 0 0-6.6 2.3Z ' +
      'M1.5-6.6 1.7-9.1 3.8-9.3 4.9-10.2 6.7-9.4 6.7-8.7Q11.9-4.7 10.6 3.6L6.5 2.3A7 7 0 0 0 1.5-6.6Z ' +
      'M-8.6 6.1-5.2 4.8A7 7 0 0 0 5.2 4.8L8.5 6.3Q7 8.9 3.9 9.8L3.1 12.1 2.5 10.1-.9 10.6-1.7 14.5-2.5 14-2.8 10.1Q-6.9 9.7-8.6 6.1Z', '#b4a04c') +
      '<path fill="none" stroke="currentColor" stroke-width="1.4" d="M4.7-1A4.8 4.8 0 1 1 3.4-3.4"/></g></g>'
  }
  if (faction === 'apex') {
    // Mirrored pulses with narrow breaks in the outer signals.
    const pulse = 'M0-14C2.7-9.8 2.8-1.9 3.2 0 2.8 3.8 2.4 10.5 0 14L-1 11.8 0 11C1.3 8 1.7 2 1.7 0S1.3-8 0-11L-1-11.8Z ' +
      'M3.6-9.3Q6.5-14.7 8-9L10-7.8 12-9 10.5-6.8 8.3-7 6.1-10.4Z ' +
      'M2.7-5.2 5-8.6 6.2-3.6 7.5-5 9.1-1.3 7.3-3 6.9 .7 5.5 7.6 3 4.7 4.9 5.4 5.3 0 4.5-6.1Z ' +
      'M2 0 6.7-1 11.6 .1 14 .1 9.4 1.3 6 .7 2.1 1Z ' +
      'M9-2 12.4-4.4 17.5-2.2 13.1-2.8Z M9.3 3.4 12.2 5.2 17.5 2.2 12.7 3.4Z ' +
      'M6 1 9 5.2 6.6 3.9Z M4 9 5.9 11.5 8.7 7 11.5 9.8 9 8.7Q6 17.4 4 9Z'
    const half = '<path d="' + pulse + '"/>'
    const signal = half + '<g transform="scale(-1 1)">' + half + '</g>'
    return '<ellipse rx="7.4" ry="10" fill="white"/>' +
      '<g fill="white" stroke="white" stroke-width="2.4" stroke-linejoin="round">' + signal + '</g>' +
      '<g fill="#a0241e"><g id="runnerInk">' + signal + '</g></g>'
  }
  return ''
}

// The etched marks also appear on the paper, offset by different
// amounts under the four nameplates. Lightly lift the diffuse ink
// underneath so a sharper edge doesn't also mean darker paper.
const watermarks: Record<string, [number, number, number[], string, string]> = {
  anarch: [115.5, 7.32, [324.4, 314.8, 296.6, 294.7], 'fff2df', '854414'],
  criminal: [98.5, 5.37, [327.5, 317.6, 318.9, 305.8], 'f5fafc', '255071'],
  shaper: [101.7, 5.36, [327.9, 317.7, 320.6, 307.1], 'fafcef', '647d16'],
  adam: [100.4, 5.06, [326.2, 313.2, 313, 298], 'fffdf7', '927040'],
  sunny_lebeau: [102, 4.61, [321.4, 312, 306.3, 299.1], 'fffdfc', '756456'],
  apex: [102, 4.2, [324.3, 314, 314.7, 301.2], 'f5f4f4', '645e66'],
}

export function runnerStamp(c: Card, code: string) {
  if (code >= '26000' || c.type === 'identity' || !watermarks[c.faction]) return ''
  const [center, scale, offsets, tint, ink] = watermarks[c.faction]
  const i = ['event', 'hardware', 'program', 'resource'].indexOf(c.type)
  const dx = c.faction === 'shaper' ? [-.6, 1, 1.1, -1.1][i] : c.faction === 'apex' && !i ? -2.4 : 0
  const { x, y, sx, sy } = runnerRegistration(c, code)
  const anarch = c.faction === 'anarch'
  // The eye extends beyond the paper cutout. Meet that part of the
  // print gradually, without outlining the edge of the lettering mask.
  const fade = anarch ? `<linearGradient id="eyeFade"><stop offset=".12" stop-color="#${ink}" stop-opacity="0"/>` +
    `<stop offset=".24" stop-color="#${ink}"/></linearGradient>` : ''
  return '<g clip-path="url(#paper)">' +
    `<g transform="translate(${x + sx * (center + dx)} ${y + sy * offsets[i]}) scale(${scale * sx} ${scale * sy})">` +
    `<radialGradient id="wash"><stop offset=".56" stop-color="#${tint}" stop-opacity=".54"/>` +
    `<stop offset="1" stop-color="#${tint}" stop-opacity="0"/></radialGradient>` +
    `<ellipse rx="${anarch ? 11 : 13}" ry="${anarch ? 10 : 14}" fill="url(#wash)"/>` + fade +
    `<use href="#runnerInk" color="#${ink}" fill="${anarch ? 'url(#eyeFade)' : '#' + ink}" opacity=".076"/></g></g>`
}
