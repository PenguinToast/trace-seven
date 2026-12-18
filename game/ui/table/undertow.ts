import type { Layer } from './playAccent.ts'
import { design, frame } from './accentPaths.ts'

// Coordinates are printed card widths; trajectories share the highlight on the diver's mask.
export const diveTiming = { play: 800, winSpan: .73 } as const
const smooth = 'cubic-bezier(.24,.62,.16,1)',
  accelerate = 'cubic-bezier(.54,.06,.84,.53)'
type Key<T extends number = number> = [number, T, number, number, number?, number?, string?]
function sprite(svg: string, ...track: [Key<0>, ...Key[], Key<0>]): Layer {
  const frames = track.map(([offset, opacity, x, y, s = 1, r = 0, easing]) =>
    frame(offset, opacity, `translate(${x}%,${y / 1.4}%) rotate(${r}deg) scale(${s})`, easing),
  )
  return { art: [], svg, frames: frames as Layer['frames'] }
}
const path = (d: string, c: string) => `<path d="${d}" fill="${c}"/>`
const stroke = (d: string, c: string, w = 0.4) => `<path d="${d}" fill="none" stroke="${c}" stroke-width="${w}"/>`
const circle = (x: number, y: number, r: number, c: string) => `<circle cx="${x}" cy="${y}" r="${r}" fill="${c}"/>`
const defs = (id: string, colors: string[], radial = false) => {
  const tag = radial ? 'radialGradient' : 'linearGradient'
  return `<defs><${tag} id="${id}" ${radial ? '' : 'x1="0%" x2="100%" y1="0%" y2="45%"'}>${colors.map((c, i) => `<stop offset="${i / (colors.length - 1)}" stop-color="#${c}"/>`).join('')}</${tag}></defs>`
}
const p = (id: string) => 'url(#' + id + ')'
const pearl = '#e2fff3'
const light = defs('lumen', ['ffffff', 'bfffecae', '82ffe750', '43dec32a', '52efff00'], true)
const hot = defs('core', ['fffef9', 'f8fa9faa', 'f3ba6044', 'd463cd22', '515eff00'], true)
const colors = defs('flow', ['1fb49300', '28beebd6', '4d6bec', '40e8c1', 'f3ff9d', 'fdfaeb'])
const sparkle = (x: number, y: number, r: number) =>
  path(
    `M${x} ${y - r}l${0.065 * r} ${r * 0.91} ${r * 0.56} ${0.09 * r} -${r * 0.56} ${0.09 * r} -${0.065 * r} ${r * 0.91} -${0.065 * r} -${r * 0.91} -${r * 0.56} -${0.09 * r} ${r * 0.56} -${0.09 * r}Z`,
    '#fffde8',
  )
// Striations share the long axis of each shard.
const shards = (list: number[][]) =>
  list
    .map(
      ([x, y, w, h, a], i) =>
        `<g transform="translate(${x} ${y}) rotate(${a}) scale(${w / 10} ${h / 30})">` +
        path('M-5 0L-5-21 1-30 5-22 5 0 0 5Z', p('stone')) +
        path('M1-30L5-22 5-4 3-15 4-20Z', i % 3 === 0 ? '#aa74ea' : '#529dd5') +
        path('M1-30L-5-21 -1-18Z', i % 2 ? '#76ede6' : '#5378eb') +
        path('M1-30L-1-18 4-21Z', p('opal')) +
        path('M-5-21L-1-18 0 5 -4-8Z', '#184582ac') +
        path('M-1-18L0 1 1-7Z M-5-21L-1-18 1-30 -1.8-18.9Z', pearl) +
        path('M0-15L4-20 4-17 .5-12Z M-4-8L-1-10 -1-7Z', i % 2 ? '#c86ce4bf' : '#3dfed4af') +
        '</g>',
    )
    .join('')
const rock =
  defs('stone', ['137d81', '0f0c42', '6053ab', '1e437b', '09102b', '2cdeb7']) +
  defs('opal', ['532cb3', '1f8dcd', '56ecab', 'd6ff91'])
const reefShape = () =>
  rock +
  light +
  hot +
  colors +
  circle(-63, -3, 34, p('lumen')) +
  circle(60, 0, 31, p('lumen')) +
  path('M-39-3C-68-14-103 11-73-38C-99-20-104 11-77 24L-53 39 -57 19 -44 8 -19 1Z', '#100f39e6') +
  path('M35-2Q65-4 91-27L93-9 74 14 56 34 53 18 30 5Z', '#071539e0') +
  shards([
    [-75, 12, 12, 43, -21],
    [-58, 8, 9, 39, 18],
    [-64, 7, 12, 56, -3],
    [-52, 1, 8, 27, 53],
    [-61, 5, 8, 24, -18],
    [-66, 8, 11, 32, 30],
    [-70, 13, 8, 30, -19],
    [-82, 9, 7, 25, -35],
    [-69, 10, 11, 30, 154],
    [-65, 12, 7, 41, 165],
    [-74, 13, 7, 21, 185],
    [-72, 9, 8, 22, 116],
    [-77, 8, 9, 19, -110],
    [44, 0, 9, 22, 48],
    [70, 1, 9, 34, 50],
    [81, -3, 7, 30, 21],
    [65, 7, 11, 24, 36],
    [55, 5, 8, 23, 9],
    [79, 0, 7, 31, -159],
    [66, 4, 10, 37, -166],
    [62, 7, 9, 21, 162],
    [69, 1, 8, 24, 125],
    [68, 5, 10, 26, 69],
  ]) +
  path('M-72-48Q-110 34 -35 2Q-113 44-72-48M51 9Q97 12 96-38Q100 12 51 9', p('flow')) +
  stroke('M-78-42Q-114 36-47 10M86-29Q108 3 64 17', '#56e9f6', 0.36) +
  sparkle(-66, -44, 5) +
  sparkle(-78, 14, 4) +
  sparkle(61, 18, 6)
const bubbles = (xs: number[][]) =>
  xs
    .map(
      ([x, y, r]) =>
        circle(x, y, r, '#338ea76f') +
        stroke(`M${x - r} ${y}a${r} ${r} 0 0 1 ${r * 1.8} ${-r * 0.59}`, pearl, 0.34) +
        circle(x - r * 0.43, y - r * 0.42, r * 0.2, pearl),
    )
    .join('')
const spray = () =>
  bubbles([
    [-91, -8, 1.9],
    [-94, -18, 1],
    [-91, -14, 0.58],
    [-83, -32, 3.2],
    [-78, -39, 0.8],
    [-76, 32, 1.9],
    [-81, 26, 0.74],
    [-77, 24, 1.18],
    [-73, 39, 0.87],
    [-55, -35, 1.08],
    [-58, -26, 1.89],
    [90, 20, 2.1],
    [83, 32, 1.42],
    [86, 27, 0.78],
    [94, 24, 0.4],
    [57, 31, 1.04],
    [78, -11, 3],
    [80, -4, 0.69],
    [72, -2, 1.52],
    [73, -17, 0.83],
    [62, -36, 1.82],
    [65, -42, 1],
  ])
const diver =
  path('M-75 8Q-47-9-8-3L1 1Q-46-5-75 8M-43 5L-15 0 -9 2Z', p('flow')) +
  stroke('M-62 6Q-44-4 -17-1M-58 7Q-35 0-17 2M-49-3L-39-4M-36-5L-23-5', p('flow')) +
  circle(-5, 0, 15, p('lumen')) +
  circle(1, 0, 10, p('core')) +
  // suited swimmer, fin kick, gloved leading hand
  path(
    'M-3 0L-6-2 -9-1 -13-1 -18-3 -21-2 -17-.8 -14 .5 -13 1.1 -17 1.6 -20 3 -18 3.6 -13 2.5 -8 2 -6 2.8 -3 2 -1 2.3 4 1.5 7 .1 6-.4 3.5 .5 -.1 1.2Z',
    '#faffdb',
  ) +
  path('M-8-1L-9-3 -14-4 -13-4.8 -8-4 -5-1.8 -5 1Z', pearl) +
  circle(-0.9, -1, 2, pearl) +
  circle(-0.5, -1, 1.2, '#26608d') +
  path('M-1-2L.7-.9 .4 0 -1.6-1Z', '#ffcf63') +
  stroke('M-8-1l-1 2.9M-4 .3l-1 2M-13 .1l4 .7', '#55dcca', 0.65)
const impact = () =>
  circle(0, 0, 23, p('core')) +
  sparkle(0, 0, 20) +
  path('M-74-30Q-43-6 0 0Q46 5 68-39Q49 9 0 2Q-51-6-74-30M-40 9L0-1 52-14 13-1Z', p('flow')) +
  stroke('M-65-21Q13 26 53-14M-40-9Q8 17 43-6', pearl, 0.54) +
  shards([
    [28, -12, 3, 14, 48],
    [42, -24, 5, 15, 42],
    [16, -11, 4, 11, 12],
    [-27, -8, 3, 11, -61],
    [47, 6, 3, 12, 97],
  ]) +
  sparkle(8, -6, 6) +
  sparkle(39, -17, 4)
const cube = (x: number, y: number) =>
  `<g transform="translate(${x} ${y})">` +
  path('M0-8L7-4V4L0 8 -7 4V-4Z', '#251040') +
  path('M-6.55-3.96L0-7.66 6.55-3.96 0-.24Z', '#fff7bb') +
  path('M-6.74-3.6L-.2 .17V7.66L-6.74 3.89Z', p('amber')) +
  path('M6.74-3.6L.2 .17V7.66L6.74 3.89Z', p('ruby')) +
  stroke('M-5.4-1.8L-1.4 .65V5.65L-5.4 3.24Z M5.4-1.8L1.4 .65V5.65L5.4 3.24Z', '#ffe393', 0.28) +
  path('M0-6.3L4-4 0-1.7 -4-4Z', '#f9d26a') +
  '</g>'
const prize =
  defs('amber', ['fff99b', 'ff9845', 'fcdd6d', 'e67d31']) +
  defs('ruby', ['df6669', '6e2962', 'ff9138']) +
  circle(0, 0, 34, p('core')) +
  cube(0, -7) +
  cube(-7, 5) +
  cube(7, 5) +
  sparkle(-6.6, -11, 7) +
  sparkle(14, 1, 4.4)
const ring = () =>
  Array.from(
    { length: 3 },
    (_, i) =>
      `<g transform="rotate(${120 * i})">` +
      path('M-30-2C-29-25 9-34 20-10C7-29-24-22-30-2M-29-13Q-17-31 2-25Q-18-27-29-13', p('flow')) +
      stroke('M-26 6C-31-12-10-30 8-21', '#b9fff6', 0.45) +
      shards([
        [-7, -26, 3, 9, 78],
        [-12, -29, 1.7, 6, 72],
      ]) +
      circle(0, -24, 0.78, '#fff6a2') +
      circle(3, -23, 0.36, pearl) +
      sparkle(-18, -17, 3.5) +
      '</g>',
  ).join('')
const siphon =
  path('M-88-24C-35-4 31 13 68-32C38 15-23 12-88-24M16-14Q47-9 68-33Q46-4 16-14M66-31Q46-12-51-27Q51-17 66-31', p('flow')) +
  stroke('M22-10Q51-9 69-37M-50-19Q43 23 66-34', pearl, 0.38) +
  circle(24, -12, 16, p('core')) +
  sparkle(24, -12, 12)
function reefLayer() {
  const reef = sprite(
    reefShape(),
    [0, 0, 0, -4, 1.065],
    [0.06, 0.34, 0, -3, 1.025, 0, smooth],
    [0.28, 0.92, 0, -3, 0.978],
    [0.42, 1, 0, -2, 1.015, 0, smooth],
    [0.75, 0.98, 0, -1, 1.034],
    [1, 0, 0, -2, 1.075],
  )
  reef.frames.forEach((frame, i) => (frame.transform += ' scaleY(' + [0.07, 0.34, 0.955, 1.025, 1, 0.92][i] + ')'))
  return reef
}

export const undertow = design(
  2.14,
  () => {
    const bubble = sprite(
      spray(),
      [0, 0, 0, 25, 0.97],
      [0.28, 0.74, 2, 10, 0.99],
      [0.71, 0.93, -2, -12, 1.03],
      [1, 0, 0, -28, 1.04],
    )
    const dive = sprite(
      diver,
      [0, 0, -70, -30, 0.41, 1],
      [0.09, 0.93, -55, -33, 0.58, 0, accelerate],
      [0.28, 1, -15, -30, 0.98, 11],
      [0.43, 1, 19, -17, 0.84, 24],
      [0.52, 0, 21, -16, 0.72, 31],
      [1, 0, 21, -16, 0.72, 31],
    )
    const breach = sprite(
      impact(),
      [0, 0, 24, -12, 0.09],
      [0.38, 0, 24, -12, 0.09],
      [0.435, 1, 24, -12, 0.36, 0, smooth],
      [0.68, 0.96, 24, -12, 0.97],
      [1, 0, 24, -12, 1.16],
    )
    return [reefLayer(), bubble, dive, breach]
  },
  true,
)

export const winningDive = design(
  2.14,
  () => {
    const jet = sprite(
      siphon + spray(),
      [0, 0, 0, 9, 0.98],
      [0.14, 1, 0, 4, 0.98, 0, smooth],
      [0.52, 0.85, 0, -1, 1],
      [1, 0, 0, -8, 1.04],
    )
    const lift = (orbit: boolean) =>
      sprite(
        orbit ? ring() : prize,
        [0, 0, 24, -11, 0.02, -93],
        [0.105, 0.1, 24, -11, 0.15, -86],
        [0.21, 0.96, 39, -10, 0.53, -47],
        [0.32, 1, 57, -17, 0.78, -21],
        [0.45, 1, 67, -29, 1.03, orbit ? 37 : 5],
        [0.59, 1, 68, -34, 1, orbit ? 70 : 0],
        [0.82, 1, 68, -36, 1, orbit ? 114 : 0],
        [1, 0, 68, -42, orbit ? 1.17 : 0.96, orbit ? 152 : 3],
      )
    return [reefLayer(), jet, lift(true), lift(false)]
  },
  true,
)
