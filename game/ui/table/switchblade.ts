import { circle, design, frame, ink, line, out, pose } from './accentPaths.ts'
import type { Layer } from './playAccent.ts'

const steel = '#568e98', gunmetal = '#15232c', black = '#06101c', chrome = '#ddfff9'

// The blade slides *behind* the grip. They share the wrist's turn and
// recoil, then line up with the printed knife as the light dies.
const lock = pose(6, -14, 11) + ' scale(1.6)'
function flick(blade: boolean): Layer['frames'] {
  const closed = blade ? ' translateX(-40%)' : ' translateX(0%)'
  return [
    frame(0, 0, pose(-4, -18, 30) + ' scale(.85)' + closed, out),
    frame(.23, 1, pose(-12, -17, -14) + ' scale(1.4)' + closed, 'ease-in'),
    frame(.34, 1, pose(-4, -18, -11) + ' scale(1.52)'),
    frame(.45, 1, pose(9, -14, 14) + ' scale(1.64)', out),
    frame(.55, 1, lock), frame(.75, 1, lock, 'ease-in'),
    frame(1, 0, pose(-4, -18, 30) + ' scale(.85)'),
  ]
}

// The glancing cut at the point and the counter-sweep of the pommel.
// Keep the centres of both arcs open to the figures on the print.
function slash(): Layer {
  const coil = 'translateY(-4%) scale(.65,.72) rotate(-9deg)'
  return {
    background: 'radial-gradient(ellipse 48% 13% at 50% 36%,#071323cc,transparent)',
    art: [
      ink('M34 -50C72 -46 105 -19 75 -3Q83 -32 34 -50 M-57 -42Q-119 -12 -12 2Q-84 -13 -57 -42', '#031522cb'),
      ink('M15 -53C63 -50 100 -31 84 -2C82 -22 71 -40 15 -53 M-56 -42C-100 -22 -74 -3 -3 4Q-91 -13 -56 -42', '#19ebdb69'),
      ink('M26 -51Q99 -41 83 0Q86 -32 26 -51 M-64 -39Q-109 -8 1 4Q-97 -12 -64 -39', '#62f5ed'),
      ink('M41 -47Q96 -36 83 0Q92 -31 41 -47 M-73 -33Q-94 -9 -22 1Q-90 -12 -73 -33', chrome),
      ink('M64 -46Q94 -34 91 -16Q88 -35 64 -46 M-84 -30Q-97 -9 -53 0Q-93 -12 -84 -30', '#7fc2d9'),
      ink('M60 -34Q79 -26 79 -14Q75 -25 60 -34 M-59 -18L-47 -11 -54 -13Z', '#f6c897'),
    ],
    frames: [
      frame(0, 0, coil), frame(.27, 0, coil, 'ease-in'),
      frame(.45, 1, 'none'), frame(.66, .88, 'none', 'ease-out'),
      frame(.9, 0, 'rotate(3deg) scale(.94)'), frame(1, 0, 'none'),
    ],
  }
}

function blade(): Layer {
  return {
    art: [
      // Drop point with a swept upper bevel and a hollow-ground edge.
      ink('M0 -6H30L46 -1Q43 6 19 6H8L6 4H0Z', steel, black, 1),
      ink('M1 -5.6H30L46 -1 25 -3.4 6 -2Z', chrome),
      ink('M25 -3.4L30 -5.6 41 -2Z M5 -2L17 -3 10 4H6Z', '#83cdd0'),
      ink('M8 4L15 0 43 0Q32 5 9 5Z', '#badce1'),
      ink('M16 5L26 0H23L13 5Z M23 5L35 0H28L18 5Z', '#eefcf9'),
      ink('M25 5L34 0 46 -1Q41 4 25 5Z', '#efc398'),
      ink('M7 3L9 4.7H21Q39 4.1 46 -1Q43 6 19 6H8Z', '#fffbed'),
      // Recessed guide, vents and locking pin.
      ink('M5 -3H22L24 -1 39 0 21 .7 18 2H6Z', gunmetal),
      line('M9 1H18L20 0H24 M13 -2H19', steel, .6),
      ink(circle(11, -.6, 1.5) + 'M15 -2l-1 3h1l1-3Z M18 -2l-1 3h1l1-3Z', black),
      ink(circle(11, -.6, .62), chrome),
    ],
    frames: flick(true),
  }
}

function grip(): Layer {
  const ribs = Array.from({ length: 7 }, (_, i) => `M${-38 + i * 4} -4l4 8`).join('')
  return {
    art: [
      ink('M-44 -3L-40 -7H-29L-26 -6H-9L-6 -9H4L7 -6V6L2 10H-2L-7 7H-35L-38 9 -43 7Z', black, steel, .8),
      ink('M-41 -4L-38 -6H-30L-27 -5H-11L-6 4H-37Z', '#243746'),
      line(ribs, '#080f19', 2.7), line(ribs, '#587482', .7),
      line('M-44 -3L-40 -7H-29 M-34 6H-13 M-28 -6H-10', '#83c7c6', .72),
      ink('M-12 -5L-8 -8 -1 -8 2 -6 6 -6 4 3 -3 8 -9 4Z', '#364c59'),
      ink('M-12 -5L-7 -7H1L-3 -5Z M5 -5L7 -7V5L4 7Z M-7 5L1 8H-2Z', '#93d7d9'),
      ink(circle(-3, 0, 5.4), gunmetal, black, 1),
      ink(circle(-3, 0, 3.1), black, steel, .8),
      line('M-8 0a5 5 0 0 1 6-5 M-5 1l4-2 M5 -5V3', chrome),
      line('M-23 -5H-12 M-26 -5H-25', '#74ffdd', 1.3),
    ],
    frames: flick(false),
  }
}

function reflection(): Layer {
  const sweep = (x: number, scale: number) => lock + ` translateX(${x}%) scale(${scale})`
  const heel = sweep(8, .4), tip = sweep(45, .16)
  return {
    background: 'radial-gradient(ellipse 21% 11% at center,#b4fffd99,#16eced44 45%,transparent)',
    art: [
      ink('M-7 5L3 -5H8L-3 5Z M0 5L10 -5H11L1 5Z', '#dcfffa99'),
      ink('M-16 0L-1 -.65 16 0 1 .65Z M-7 -14L.7 0 7 14 -.7 0Z', '#f2ffff'),
    ],
    frames: [
      frame(0, 0, heel), frame(.49, 0, heel), frame(.61, 1, sweep(33, .84)),
      frame(.78, .8, tip), frame(1, 0, tip),
    ],
  }
}

let parts: [Layer, Layer] | undefined
const knife = () => parts ??= [blade(), grip()]
export const switchblade = design(1.88, () => [slash(), ...knife(), reflection()], true)

// The three-agenda ending carries the same knife with its blade locked open.
export function knifePrint() {
  return knife().flatMap(layer => layer.art)
}
