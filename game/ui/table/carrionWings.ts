import { design, frame, ink, line, pair, pose } from './accentPaths.ts'
import type { Layer } from './playAccent.ts'

const coat = '#10101a', petrol = '#315261', bone = '#efce95', red = '#ff513b'

// The dealer's high collar becomes two stooping vultures. The birds hold
// their ground as the price plunges. No flapping or bounce.
function vulture(side: number): Layer {
  const lean = (x: number, y: number, angle: number) =>
    pose(side * x, y, angle * side) + ` scaleX(${side})`
  const enter = lean(33, -17, -17), watch = lean(49, -10, -2)
  return {
    art: [
      // Folded primaries, shoulder and ragged neck ruff.
      ink('M-13 -32L-1 -24Q8 -21 11 -12L19 -2 15 -4 18 7 14 5 14 21 11 16 7 37 5 32 -1 48 -9 40Z', coat, '#87a09d', .9),
      ink('M-2 -21L10 -11 6 -13 13 -4 8 -7 12 15 6 1 6 26 1 13 -2 35Z', petrol),
      ink('M-3 -17L7 -9 1 -11 8 4 0 -4 3 19 -4 7Z', coat),
      // A long bare neck doubles back over the shoulder.
      ink('M1 -14Q-1 -35 14 -39L20 -38Q26 -36 29 -26L34 -17 37 -15 32 -6 27 -9 21 -11 18 -18L18 -26Q15 -32 12 -26L11 -20 14 -9Z', '#632131', '#ee8562', .86),
      ink('M2 -22Q6 -40 19 -37L12 -34 20 -35 26 -29 19 -31Q12 -35 6 -24Z M19 -26L26 -27 33 -16 22 -22Z', '#c45140'),
      ink('M7 -16Q8 -36 21 -29L20 -22 18 -27Q14 -32 11 -23L14 -10Z M20 -22L33 -16 31 -8 27 -10 25 -16Z', coat),
      ink('M-3 -25L5 -19 4 -23 12 -15 18 -12 14 -11 20 -4 11 -8 14 -3 4 -13Z', '#af997f', coat, 1),
      ink('M0 -21L16 -7 9 -15 11 -11Z M25 -18L31 -16 27 -15Z', bone),
      // Pale hooked bill with a split black cutting edge.
      ink('M32 -16L39 -11Q43 -5 35 2L36 -5 27 -10Z', bone, coat, 1),
      ink('M28 -10L38 -8 35 0 36 -6Z M33 -13L36 -11 33 -11Z', coat),
      ink('M26 -17L31 -16 28 -14Z', red),
    ],
    frames: [
      frame(0, 0, enter, 'ease-out'), frame(.32, 1, watch, 'ease-in-out'),
      frame(.76, 1, lean(49, -5, 5), 'ease-in'), frame(1, 0, lean(46, -2, 8)),
    ],
  }
}

function plunge(side: number): Layer {
  const fall = (y: number, height: number) => pose(64 * side, y) + ` scale(${side},${height})`
  const start = fall(1, .22), end = fall(1, 1)
  const trend = 'M-5 -3L2 13 6 8 10 30 16 24 23 48'
  return {
    art: [
      ink('M-18 -8L2 13 6 8 10 30 16 24 23 48 -18 48Z', '#711625a6'),
      line('M-17 19H20 M-17 31H20 M-17 43H20 M-8 0V51 M3 0V51 M14 0V51', '#d493884d', .72),
      line(trend, '#260f1b', 3.4), line(trend, red, 1.5),
      ink('M17 44L24 52 25 41 22 45Z', red),
    ],
    frames: [
      frame(0, 0, start), frame(.23, 0, start, 'ease-in'), frame(.55, 1, end),
      frame(.76, .96, end, 'ease-in'), frame(1, 0, fall(8, 1)),
    ],
  }
}

export const carrionWings = design(1.84, () => [...pair(plunge), ...pair(vulture)])
