import { design, frame, ink, line, out, pair, pose } from './accentPaths.ts'
import type { Layer } from './playAccent.ts'

const paper = '#ebdaba', vermilion = '#e84227', black = '#1a1720', amber = '#c28b65'

function placard(side: number): Layer {
  const tilt = (x: number, y: number, angle: number) => pose(x * side, y, angle * side)
  const start = tilt(35, 3, -9), high = side < 0 ? -24 : -19
  const beat = side < 0 ? .03 : .14
  return {
    art: [
      ink('M-2 11H2V48H-2Z', amber, black, 1.4),
      ink('M-18 -17L14 -18 17 -16 18 1 16 2 18 2 18 15 4 16 2 15 -15 16 -18 12Z', paper, black, 1.6),
      ink('M-16 -14L15 -16 16 10 -15 14Z', vermilion),
      // A woodcut wildcat with slashed eyes and two white fangs.
      ink('M0 -9L6 -8 13 -14 11 -4 14 -3 10 0 13 1 5 6 3 11H-3L-5 6 -13 1 -10 0 -14 -3 -11 -4 -13 -14 -6 -8Z', black),
      ink('M-9 -5L-3 -3 -5 -1Z M9 -5L3 -3 5 -1Z M-5 2L-2 3 -3 7Z M5 2L2 3 3 7Z', paper),
      ink('M-2 -1H2L0 1Z M-2 8L0 6 2 8Z', vermilion),
      ink('M-15 4L-8 5 -15 6Z M-16-14L-9-13-15-12Z M7 10L16 6 16 9Z M3-14L10-15 8-14Z', paper),
      line('M-12 9L-7 7M7-12L-2-10M11 10L15 9M-16-5L-14-8M-.8 21L-.5 45', black, .7),
    ],
    frames: [
      frame(0, 0, start), frame(beat, 1, start, out),
      frame(beat + .32, 1, tilt(66, high, side < 0 ? 13 : 4)),
      frame(.78, 1, tilt(66, high + 1, side < 0 ? 9 : 7), 'ease-in'), frame(1, 0, start),
    ],
  }
}

function fist(side: number): Layer {
  const punch = (x: number, y: number, angle: number, size = 1) =>
    pose(x * side, y, angle * side) + ` scale(${size * side},${size})`
  const start = punch(46, 29, 27, .58), beat = side < 0 ? .27 : .36
  const high = side < 0 ? 5 : 10
  return {
    art: [
      ink('M-12 43L-8 8 -15 -1 -13 -12 -8 -14 -5 -17 0 -16 3 -15 7 -14 13 -10 13 2 7 10 11 34Z', black, amber, 1.2),
      // Four curled fingers above the folded thumb.
      ink('M-12 -5L-11 -11 -8 -12 -8 -6Z M-6 -6V-13L-4 -15 -2 -14V-6Z M0 -6V-14L5 -12 4 -5Z M6 -3L7 -11 11 -9 10 -1Z', paper),
      ink('M-13 -2L-9 -4H1L2 -1 -1 1 -7 0 -3 3 -1 8 -6 7Z M0 3L4 0 10 2 5 8 1 9Z', paper),
      ink('M-6 10L4 12 -7 17Z M-7 23L0 20 -9 38Z', amber),
      ink('M-11 16L9 12 10 18 -11 22Z', vermilion, black),
      line('M-9 18L5 15', paper),
      ink('M15 7L17 28 14 32Z M-13 23L-17 36 -16 26Z', vermilion),
    ],
    frames: [
      frame(0, 0, start), frame(beat, 0, start, 'ease-in'),
      frame(beat + .09, 1, punch(62, 23, 16, .84), out),
      frame(beat + .23, 1, punch(71, high, 6), 'ease-in-out'),
      frame(.81, 1, punch(71, high + 1, 8), 'ease-in'), frame(1, 0, start),
    ],
  }
}

export const picketLine = design(1.84, () => [...pair(placard), ...pair(fist)])
