import { frame } from './accentPaths.ts'
import type { CardFlight } from './cardFlight.ts'
import { part } from './handPickup.ts'
import { svgNS } from './motionElements.ts'

type Point = readonly [number, number]
type Design = {
  slope: number; kick: number; twist: number; shear: number
  shadow: string; hot: string; core: string; echo: string
  seam: readonly Point[]
}

// One contour describes both masks, their glowing edges and the strike.
// Units are hundredths of a card width, measured from the center of a 100 × 140 print.
const designs = {
  net: {
    slope: -.257, kick: .86, twist: 2, shear: .085,
    shadow: '#f12268', hot: '#ff719e', core: '#ffdbed', echo: '#65ecff',
    seam: [[-37,18],[-37,9],[-16,9],[-16,13],[-7,13],[-7,0],[12,0],[12,-10],[31,-10],[31,-18]],
  },
  meat: {
    slope: -.49, kick: 1.65, twist: 14, shear: 0,
    shadow: '#e12712', hot: '#ff842f', core: '#fff7b7', echo: '#ffb647',
    seam: [[-29,18],[-19,21],[-8,4],[-6,10],[1,-1],[7,3],[19,-18],[22,-11],[33,-24],[39,-24]],
  },
  sabotage: {
    slope: .56, kick: 1.1, twist: -9, shear: 0,
    shadow: '#dc5510', hot: '#ffbd2b', core: '#fff8c3', echo: '#ffd650',
    seam: [[-35,-27],[-32,-30],[-22,-22],[-25,-19],[-8,-6],[-5,-9],[5,-1],[2,2],[20,16],[23,13],[33,21],[30,24]],
  },
} as const satisfies Record<string, Design>

export type CutCause = keyof typeof designs
export const cutDesign = (cause: CutCause) => designs[cause]

function contour({ seam, slope }: Design): Point[] {
  const end = (x: number): Point => [x, x * 1.4 * slope]
  return [end(-64), end(-50), ...seam, end(50), end(64)]
}

const chain = (points: readonly Point[]) => 'M' + points.map(([x, y]) => x + ' ' + y).join('L')
const line = (d: string, color: string, w: number) =>
  `<path d="${d}" fill="none" stroke="${color}" stroke-width="${w}" stroke-linejoin="bevel"/>`
const ink = (d: string, color: string) => `<path d="${d}" fill="${color}"/>`

// Only authored paths and local geometry enter the SVG. No event text or card data.
function vector(container: HTMLElement, art: string) {
  const svg = document.createElementNS(svgNS, 'svg')
  svg.setAttribute('viewBox', '-50 -70 100 140')
  svg.setAttribute('preserveAspectRatio', 'none')
  svg.innerHTML = art
  container.append(svg)
}

// Undo each sleeve's spread and rotation so the break lines up across
// the entire fan. Compute both halves from the same local contour.
export function cutEdges(cause: CutCause, width: number, fan?: { span: number; offset: number; roll: number }) {
  const design = designs[cause]
  let points = contour(design)
  if (fan?.span) {
    const a = fan.roll * Math.PI / 180, cos = Math.cos(a), sin = Math.sin(a)
    points = points.map(([x, y]) => {
      const px = x * (1 + fan.span / width) - 100 * fan.offset / width
      return [px * cos + y * sin, y * cos - px * sin]
    })
  }
  const path = chain(points)
  const glow = line(path, design.shadow + 'a6', 9) + line(path, design.hot + 'b6', 5)
  return (half: HTMLElement, rim: HTMLElement, sign: number) => {
    const edge = points.map(([x, y]) => `${50 + x}% ${50 + y / 1.4 - .18 * sign}%`).join(',')
    const side = sign < 0 ? 0 : 100
    half.style.clipPath = `polygon(${edge}, 100% ${side}%, 0 ${side}%)`
    vector(rim, glow + line(path, cause === 'net' && sign > 0 ? design.echo : design.core, 2))
  }
}

type Sprite = (art: string, frames: Keyframe[], delay: number, ms: number, background?: string) => void

function signal(sprite: Sprite, stroke: string, small: boolean) {
  const { shadow, hot, core, echo } = designs.net
  const drift = (x: number) => `translateX(${small ? x * .35 : x}%)`
  const ghost = chain(contour(designs.net).slice(1, -1).map(([x, y]) => [x + 3, y + 3]))
  sprite(line(ghost, echo, .92) + stroke, [
    frame(0, 0, drift(-18)), frame(.22, 1, drift(0)), frame(.58, .95, 'none'), frame(1, 0, drift(13)),
  ], 20, 140)
  for (const s of [-1, 1]) {
    const strips = ink('M10-8H28V-10H14ZM26-14H50V-12H26ZM42-5H63V-7H55V-8H42ZM54-23H66V-21H54Z', shadow)
      + line('M56-17H76M34-11H45M4-6H19M53-4H59M61-4H66M11-2H23M49-22H56', s > 0 ? core : echo, .9)
      + ink('M23-5H36V-3H23ZM51-13H61V-11H51ZM64-13H67V-11H64ZM60-18H69V-20H60Z', s > 0 ? echo : core)
      + (small ? '' : ink('M13-26H21V-24H13ZM6-26H10V-24H6ZM35-29H52V-27H35ZM27-2H40V1H27ZM47-2H52V0H47Z', hot)
        + line('M17-20H47M25-23H34M53-27H57M-6-12H13M18-10H32M24 0H36M56-6H70', echo, 1.05))
    sprite(`<g transform="scale(${small ? .78 * s : s} ${s})">${strips}</g>`, [
      frame(0, 0, drift(-s * 31)), frame(.23, 1, drift(-s * 9)), frame(.43, 1, drift(0)),
      frame(.44, .92, drift(s * 7)), frame(.66, .8, drift(s * 12)), frame(1, 0, drift(s * 28)),
    ], s > 0 ? 16 : 44, 211)
  }
}

function impact(sprite: Sprite, stroke: string, small: boolean) {
  const { hot, core, echo } = designs.meat
  const cracks = line('M-8 4L-15-8-14-12-24-25M7 3L16 12 12 18 23 29M-18 21L-28 35M19-18L13-32', hot, 1)
  sprite(cracks + stroke, [
    frame(0, 0, 'scale(.02)'), frame(.4, 1, 'scale(1)'), frame(.62, 1, 'scale(1)'), frame(1, 0, 'scale(1.1)'),
  ], 19, 123)
  // With a 55 ms stagger, the next lower trail starts just as this
  // wave fades. Retire its animation separately without delaying the cut.
  const wave = 197 / 230
  sprite('', [
    frame(0, 0, 'scale(.1)'), frame(.16 * wave, .95, 'scale(.35)', 'ease-out'),
    frame(.66 * wave, .6, 'scale(1.24)'), frame(wave, 0, 'scale(1.68)'), frame(1, 0, 'scale(1.68)'),
  ], 40, 230, 'radial-gradient(ellipse 51% 30%,transparent 35%,#e54b170a 53%,#ff6a2988 83%,#ffce7ace 89%,#fff0bb 91%,#ec450c57 93%,transparent 98%)')
  const flash = ink('M-42 9L-10-4-27-18-2-6 10-14 7-3 38-8 13 3 22 15 1 6-19 15-9 7Z', '#fa5d19c7')
    + ink('M-36 6L-8-1-10-6 0-3 24-6 5 1 13 7-1 3-14 5-10 2Z', core)
  sprite(flash, [
    frame(0, 0, 'scale(.27)'), frame(.24, 1, 'scale(.9)'), frame(1, 0, 'scale(1.12)'),
  ], 37, 115, 'radial-gradient(ellipse 34% 16%,#fffad8,#ff951ce6 38%,#f64a1e77 70%,transparent)')
  if (small) return
  const shards = ink('M16-2L58-12 50-8ZM19 5L62 13 57 10ZM-9 2L-54 9-40 4ZM-18-9L-53-26-42-23ZM11 11L29 33 27 25ZM-10 14L-34 34-22 28Z', hot)
    + line('M20-1L49-8M24 4L57 10M47 3l7 1M-38 8l-21 5M-20-12l-9-6M-49-11l-12-3M-26-21l-4-4M35-22l4-2M27 27l4 4M-32 28l-4 3', core, .8)
    + ink('M39 7L48 2 55 8 52 12ZM26-18L38-26 36-15ZM18 20L28 23 28 29 21 27ZM-37-15L-47-19-43-8ZM-48 18L-37 16-46 25-53 22ZM-25 33l-4 6 8-2Z', '#371728')
    + line('M39 7L48 2 54 8M26-18L31-21M26-18L36-15M18 20L28 23M-37-15L-43-8-46-16M-48 18L-37 16-46 25M-21 37l-4-4', echo, 1.05)
  sprite(shards, [
    frame(0, 0, 'scale(.14)'), frame(.16, 1, 'scale(.42)', 'ease-out'),
    frame(.59, .93, 'scale(1.29)'), frame(1, 0, 'translateY(10%) scale(1.5)'),
  ], 45, 230)
}

function fuse(sprite: Sprite, stroke: string, small: boolean) {
  const { slope, core, echo } = designs.sabotage
  const angle = Math.atan(1.4 * slope) * 180 / Math.PI
  let stripes = ''
  for (let x = -65; x < 67; x += 10) stripes += `M${x} 3h5l-4 4h-5Z`
  const tape = ink('M-78 2H69L79 8H-68Z', '#100d10ef') + ink(stripes, echo)
  sprite(`<g transform="rotate(${angle})">${tape}</g>` + stroke, [
    frame(0, 0, 'scale(.72)'), frame(.24, 1, 'none'), frame(.67, .92, 'none'), frame(1, 0, 'none'),
  ], 0, 171)
  const charge = ink('M-19-1L-3-3 0-22 4-4 22-2 4 2-2 24-4 4Z', '#ff9226c4')
    + ink('M-12 0L-2-2 1-13 2-2 13-1 2 1 0 13-2 3Z', core)
    + ink('M1-9L7-24 7-19ZM7 7L12 22 10 20ZM-4-8L-11-19-10-14ZM-5 9L-14 25-13 20Z', echo)
    + line('M15 15l2 2M-4-25v-5M12-10l4-4M-8 21l-3 6M-7 14l-2 2M3 22l1 7', core, .8)
  for (let i = 0; i < 3; i++) {
    if (small && i === 1) continue
    const x = (i - 1) * 32
    const pop = (scale: number) => `translate(${x}%,${x * slope}%) rotate(${angle}deg) scale(${scale})`
    sprite(charge, [frame(0, 0, pop(.08)), frame(.24, 1, pop(.96), 'ease-out'), frame(1, 0, pop(1.6))],
      26 + i * 38, 151, 'radial-gradient(ellipse 15% 14%,#fff9c5,#ff9528ad 55%,transparent)')
  }
}

const strikes = { net: signal, meat: impact, sabotage: fuse }

export function drawCut(cause: CutCause, origin: HTMLElement, fx: CardFlight['fx'],
  width: number, height: number, start: number, multiple: boolean) {
  const design = designs[cause]
  const path = chain(contour(design))
  const stroke = line(path, '#160c26c7', 6.8) + line(path, design.shadow + 'ab', 5.9)
    + line(path, design.hot, 2.6) + line(path, design.core, .98)
  origin.dataset.cause = cause
  strikes[cause]((art, frames, delay, ms, background) => {
    const el = part(origin, 'cutSprite', 0, 0)
    el.style.width = width + 'px'
    el.style.height = height + 'px'
    if (background) el.style.background = background
    if (art) vector(el, art)
    fx(el, frames, ms, start + delay)
  }, stroke, multiple && width < height)
}
