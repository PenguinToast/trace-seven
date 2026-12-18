import { cardAnimations, isAnimatedCard, type CardAnimation } from '../../cardAnimations.ts'
import type { Layer, PlayAccent } from './playAccent.ts'

const gold = '#ffc568', ivory = '#fff2be', mint = '#87ffe0', ice = '#a5deff', navy = '#091627'
const out = 'cubic-bezier(.16,.77,.28,1)'

function ink(d: string, fill: string, stroke?: string, width?: number) {
  return { d, fill, stroke, width }
}
function line(d: string, stroke: string, width = 1) {
  return ink(d, 'none', stroke, width)
}
function circle(x: number, y: number, r: number) {
  return `M${x - r} ${y}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 -${2 * r} 0Z`
}
function rect(x: number, y: number, w: number, h: number) {
  return `M${x} ${y}h${w}v${h}h-${w}Z`
}
function star(x: number, y: number, r: number) {
  const w = r * .8 - 1, h = r - 1
  return `M${x} ${y - r}l1 ${h} ${w} 1 -${w} 1 -1 ${h} -1 -${h} -${w} -1 ${w} -1Z`
}
function ticks(inner: number, outer: number, count: number) {
  return Array.from({ length: count }, (_, i) => {
    const a = Math.PI * 2 * i / count
    const point = (r: number) => `${+(r * Math.cos(a)).toFixed(2)} ${+(r * Math.sin(a)).toFixed(2)}`
    return 'M' + point(inner) + 'L' + point(outer)
  }).join('')
}
function frame<T extends number>(offset: number, opacity: T, transform: string, easing = 'linear') {
  return { offset, opacity, transform, easing }
}
function pose(x: number, y: number, angle = 0) {
  return `translate(${x}%,${y}%) rotate(${angle}deg)`
}
function pair(part: (sign: number) => Layer) {
  return [part(-1), part(1)] as const
}

function playingCard(sign: number, back: boolean): Layer {
  const spade = 'M0 -9C-2 -6 -8 -3 -8 1Q-7 7 -1 4Q-1 7 -4 9H4Q1 7 1 4Q7 7 8 1C8 -3 2 -6 0 -9Z'
  const diamond = 'M0 -10L7 0 0 10 -7 0Z'
  const symbol = sign < 0 ? spade : diamond
  const fill = back ? '#0c3b47' : sign < 0 ? navy : '#54182f'
  const edge = back ? mint : gold
  const tilt = (x: number, y: number, angle: number) => pose(sign * x, y, sign * angle)
  const start = tilt(24, 10, -6), end = back ? tilt(53, -16, 12) : tilt(63, 0, 24)
  return {
    art: [
      ink('M-13 -26H13Q16 -26 16 -23V23Q16 26 13 26H-13Q-16 26 -16 23V-23Q-16 -26 -13 -26Z', fill, edge, 1.4),
      line('M-13 -18L-9 -23H9L13 -18V18L9 23H-9L-13 18Z M-11 0L0 -17L11 0 0 17Z', edge, .5),
      ink(back ? 'M0 -8L6 0 0 8 -6 0Z' : symbol, back ? mint : ivory, edge, .65),
      ink(star(-10, -16, 3) + star(10, 16, 3) + star(10, -16, 3) + star(-10, 16, 3), edge),
    ],
    frames: [
      frame(0, 0, start), frame(back ? .03 : .12, 1, start, out),
      frame(back ? .38 : .46, 1, back ? tilt(55, -17, 15) : tilt(64, -1, 26), 'ease-in-out'),
      frame(.61, 1, end), frame(.73, 1, end, 'ease-in'), frame(1, 0, start),
    ],
  }
}

function chip(sign: number): Layer {
  const edge = sign < 0 ? mint : '#ff818e'
  const flip = (x: number, y: number, angle: number, width: number) =>
    pose(x * sign, y + 8 * sign, angle * sign) + ` scaleX(${width})`
  return {
    art: [
      ink(circle(0, 0, 15.8), sign < 0 ? '#09505d' : '#661e38', edge, 1.4),
      line(ticks(12.6, 15.7, 10), ivory, 4), ink(circle(0, 0, 11.2), navy, gold, .95),
      ink('M-4 -5L0 -8 4 -5V5L0 8 -4 5Z', edge), ink('M-1.6 -4L0 -5 1.6 -4V4L0 5 -1.6 4Z', navy),
    ],
    frames: [
      frame(0, 0, flip(41, 14, -49, 1)), frame(.12, 1, flip(56, -1, -26, .6)),
      frame(.2, 1, flip(63, -9, -13, .1), 'ease-out'), frame(.41, 1, flip(70, -15, 13, 1)),
      frame(.66, 1, flip(70, -13, 19, 1), 'ease-in'), frame(.87, .85, flip(63, 3, 31, .12)),
      frame(1, 0, flip(48, 21, 50, .8)),
    ],
  }
}
function glint(sign: number): Layer {
  const peak = (scale: number) => pose(70 * sign, -15 + 8 * sign) + ` scale(${scale})`
  return {
    art: [
      ink(star(10 * sign, -14, 8) + star(-11 * sign, -22, 4), ivory),
      line(`M${-5 * sign} 18q${-6 * sign} 20 ${-20 * sign} 32 M${-11 * sign} 19l${-7 * sign} 14`, gold, 1.1),
    ],
    frames: [
      frame(0, 0, peak(.8)), frame(.29, 0, peak(.8), out), frame(.5, 1, peak(1)),
      frame(.71, 0, peak(1.21)), frame(1, 0, peak(1.21)),
    ],
  }
}

function market(sign: number, trend: boolean): Layer {
  const candle = (x: number, y: number, h: number) => rect(x, y, 4.2, h) + rect(x + 1.6, y - 4, 1, h + 9)
  const arrow = 'M-18 6L-5 -12 1 -8 18 -30M11 -29L18 -30 19 -23'
  const rise = (dx: number, dy: number, height = 1) =>
    pose(sign * 66 + dx, -11 * sign + dy) + ` scaleY(${height})`
  const start = trend ? rise(-3, 5) : rise(-6 * sign, 10, .22)
  const enter = .02 + (trend ? .19 : 0) + (sign > 0 ? .13 : 0)
  const peak = .4 + (trend ? .12 : 0) + (sign > 0 ? .1 : 0)
  return {
    art: trend ? [
      line(arrow, '#efa22480', 4), line(arrow, ivory, 1.5), ink(circle(-5, -12, 2), ivory),
    ] : [
      ink('M-22 -23L-16 -29H20V21L13 28H-22Z', '#0a2141ea', '#93cdff99', .7),
      line('M-22 -19H20M-22 -5H20M-22 9H20M-22 22H18', '#b0eaff45', .65),
      ink(candle(-14, 9, 10) + candle(-7, 1, 8) + candle(7, -8, 17) + candle(14, -14, 7), ice),
      ink(candle(0, 2, 8), gold),
    ],
    frames: [
      frame(0, 0, start), frame(enter, 0, start, out), frame(peak, 1, rise(0, 0)),
      frame(.76, 1, rise(0, 0), 'ease-in'), frame(1, 0, trend ? rise(4, -4) : rise(0, -5)),
    ],
  }
}

function dial(inner: boolean): Layer {
  const turn = (angle: number, scale: number) => `rotate(${inner ? angle : -angle}deg) scale(${scale})`
  return {
    art: inner ? [
      line(circle(0, 0, 60), gold, 1), line(ticks(56, 61, 40), ivory, 2), line(circle(0, 0, 53), ice, 1.4),
    ] : [
      ink(circle(0, 0, 68), navy, gold, 1.2), line(ticks(64, 67, 72), ice, .86), line(ticks(61, 67, 12), ivory, 2.5),
    ],
    frames: [
      frame(0, 0, turn(-145, .76), out), frame(.38, 1, turn(0, 1)),
      frame(.56, 1, turn(12, 1), 'ease-out'), frame(.63, 1, turn(9, 1)),
      frame(.76, 1, turn(9, 1), 'ease-in'), frame(1, 0, turn(35, .77)),
    ],
  }
}
function bolt(sign: number): Layer {
  const slide = (x: number) => pose(x * sign, 0) + ` scaleX(${sign})`
  return {
    art: [
      ink('M-12 -8H-6L-3 -12H10V12H-3L-6 8H-12Z', '#132842', gold, 1.3),
      line('M-8 -5V5M-5 -5V5M-2 -5V5', ice), ink('M5 -6L8 -3V3L5 6 2 3V-3Z', ivory, gold, .85),
    ],
    frames: [
      frame(0, 0, slide(80)), frame(.28, 0, slide(80)), frame(.41, 1, slide(79), 'ease-in'),
      frame(.56, 1, slide(65), 'ease-out'), frame(.65, 1, slide(67)),
      frame(.78, 1, slide(67), 'ease-in'), frame(1, 0, slide(55)),
    ],
  }
}

function design(width: number, draw: () => PlayAccent['layers']) {
  // Only paths and poses survive across matches. DOM nodes belong to a single flight.
  let accent: PlayAccent | undefined
  return () => accent ??= { width, layers: draw() }
}

const designs: Record<CardAnimation, () => PlayAccent> = {
  'High cards': design(1.84, () => [...pair(s => playingCard(s, true)), ...pair(s => playingCard(s, false))]),
  'Chip toss': design(1.84, () => [...pair(chip), ...pair(glint)]),
  'Bull market': design(1.84, () => [...pair(s => market(s, false)), ...pair(s => market(s, true))]),
  'Vault lock': design(1.84, () => [dial(false), dial(true), ...pair(bolt)]),
}

export function playDesign(id: string, name: string | undefined) {
  if (!name || !isAnimatedCard(id)) return
  const choice = cardAnimations[id].find(option => option === name)
  if (choice) return designs[choice]()
}
