import { circle, design, frame, ink, line, out, pair, pose } from './accentPaths.ts'
import type { Layer } from './playAccent.ts'

const pink = '#ee338e', lilac = '#a551fc', teal = '#4ae4ee', violet = '#411967'

// The second stroke emerges higher and a beat later, like a long
// diagonal slash of paint behind the card. The drips always fall down.
function stroke(sign: number): Layer {
  const first = sign < 0
  const paint = first ? pink : lilac, fleck = first ? lilac : pink
  const sweep = (x: number, y: number, width: number) =>
    pose(sign * x, y - sign * 12) + ` scaleX(${sign * width})`
  const start = sweep(38, sign * 10, .35), end = sweep(51, 0, 1)
  return {
    art: [
      ink('M-10 -21L12 -31 8 -24 22 -26 19 -20Q37 -26 29 -12L36 -15 29 -5Q38 8 26 16L30 21 17 17 6 24 -6 21Z', violet),
      ink('M-8 -15L13 -25 9 -19Q25 -24 23 -12L32 -15 26 -6Q34 12 18 10Q15 10 16 30Q16 35 13 31L12 15Q7 19 7 40Q5 45 4 39L3 20 -8 25Z', paint),
      ink(circle(29, -25, 2.7) + circle(35, -19, 1) + circle(21, -34, 1.5) + circle(24, 24, 2), paint),
      ink('M-7 -9L24 -30 13 -18 -4 4 M-4 8L38 -6 31 0 -3 16 M1 19L32 6 26 11Z', fleck),
      ink(circle(33, 17, 1.4) + circle(25, 31, 1.1) + circle(11, -37, 1.8), fleck),
      ink('M4 -20L31 -41 17 -26 36 -39 19 -22Z M6 15L30 4 20 11Z', '#ff7bc3'),
      line('M27 -25L37 -34M9 14V35M19 6V24M23 3V18', paint, .8),
    ],
    frames: [
      frame(0, 0, start), frame(first ? .02 : .17, 0, start, out),
      frame(first ? .28 : .42, 1, end), frame(.73, 1, end, 'ease-in'),
      frame(1, 0, sweep(53, 4, 1)),
    ],
  }
}

function tag(sign: number): Layer {
  const first = sign < 0
  const start = pose(sign * 48, -sign * 12 + 4, -23) + ' scaleX(.28)'
  const end = pose(sign * 68, -sign * 12 - 3, -8)
  // Uneven paint-marker crown and looping signature, with offset cyan ink.
  const glyph = first ? 'M-8 9L-13 -9 -4 0 0 -15 5 -2 14 -12 9 7 M-12 12Q0 5 14 8'
    : 'M-12 7C19 -29 -9 -19 -6 4S15 -3 12 -8 2 -5 -1 5L12 1 7 12M-13 16L17 6'
  return {
    art: [
      line(glyph, '#230f42', 5),
      ink('M-12 16L14 10 8 14 -8 17Z M-16 -15L-12 -12 -15 -12Z M8 -17L15 -22 12 -18Z', teal),
      line(glyph, first ? '#fff0fe' : '#aceaff', 2.5),
      ink(circle(1, -20, 1.3) + circle(4, -22, .6) + circle(-12, 20, .8), '#fff3ff'),
    ],
    frames: [
      frame(0, 0, start), frame(first ? .14 : .28, 0, start, out),
      frame(first ? .37 : .53, 1, end),
      frame(.77, 1, end), frame(1, 0, end),
    ],
  }
}

export const sprayPaint = design(1.84, () => [...pair(stroke), ...pair(tag)])
