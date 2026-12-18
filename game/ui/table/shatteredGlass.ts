import { design, frame, ink, line, out, pose } from './accentPaths.ts'
import type { Layer } from './playAccent.ts'

// A single pane splits at the leading knuckles in the print. The two
// halves fly in different directions, revealing the original raised fist.
const rest = 'none', edge = '#ccfcff'
function pane(): Layer {
  const crack = 'M-23-54l17 12 5 8 4-10 13-5 6-6 M48-35L23-36 17-31-1-34-29-30-47-19 M44-7L19-25 5-26-1-34-4-19-26 4 M-4-19L1-4 12 6'
  return {
    background: 'radial-gradient(ellipse 55% 22% at 50% 32%, #0a4063ee, #0c2a4bcf 65%, transparent)',
    art: [
      ink('M29-55L4-55-44-11-29-18Z M42-55L39-55-18-5Z', '#a2ecff62'),
      line(crack, '#061b36', 2), line(crack, edge, .72),
      line('M23-36l6-3 8 1M-29-30l5 1 13 17M-6-42l-8-1-4 4v7M5-26l11 15-1 8M17-31l-3-8-6-6', '#a1e6ffb0', .55),
    ],
    frames: [frame(0, 0, rest), frame(.16, 1, rest), frame(.31, 1, rest), frame(.39, 0, rest), frame(1, 0, rest)],
  }
}

function blow(): Layer {
  const rise = pose(0, 12)
  return {
    background: [
      'radial-gradient(ellipse 14% 10% at 51% 23%, #fff4ab3d, #ffad115e 74%, transparent)',
      'radial-gradient(ellipse 23% 14% at 51% 26%, transparent 52%, #ff9b327a 62%, transparent)',
      'radial-gradient(ellipse 51% 22% at 50% 28%, transparent 35%, #011435aa 73%, transparent)',
    ].join(','),
    art: [
      // Broken highlights follow the rim of each knuckle and wrist.
      line('M-6-13L-7-29-10-35-10-40-8-42H-6L-5-44-2-45H0L1-46H4L7-47 9-46 11-41 M13-38L12-34 7-26 7-20', '#ffe89c', 1.05),
      ink('M-8-31L-7 5-6-22Z M4-24L6 3 6-24Z M-13-19L-10 1-12-19Z M9-22L10-6 11-21Z', '#ffb93edc'),
      line('M-18-46l2 2m33 0 4-2M-15-31v1M17-25l3 1M-12-23l-1 2M18-37h2M-20-34l3-1', '#ffe4a9', .77),
    ],
    frames: [
      frame(0, 0, rise), frame(.26, 0, rise, 'ease-in'), frame(.36, 1, rest),
      frame(.66, .92, rest), frame(1, 0, rest),
    ],
  }
}

// Rotate around the point of impact. Fragments nearest the eye sweep
// off the print, catching light on the broken edges as they tumble.
function splinters(left: boolean): Layer {
  const shards = left
    ? 'M-61-11L-13 1-53 11Z M-11-4L-41-13-39-26Z M-49 15L-17 7-38 31Z M-28 28L-13 13-16 25-21 32Z'
    : 'M9-5L42-22 57-12Z M27-1L61-8 49 7Z M13 3L41 10 58 37Z M27 19L42 37 39 48 32 42Z'
  const start = pose(0, -22) + ' scale(.46)'
  const burst = left ? pose(-24, -22, -11) : pose(22, -22, -12)
  const fall = left ? pose(-30, -19, -18) : pose(25, -20, -15)
  return {
    art: [
      ink(shards, '#092750d9', '#5bc5fad9', 1),
      ink(left ? 'M-13 1L-49-5-53 11Z M-11-4L-41-13-33-16Z M-17 7L-42 17-38 31Z M-13 13L-21 32-28 28Z'
        : 'M9-5L42-22 43-12Z M27-1L61-8 49 1Z M13 3L41 10 42 22Z M27 19L42 37 39 48Z', '#62caff9a'),
      ink(left ? 'M-61-11L-13 1-49-5Z M-49 15L-17 7-42 17Z M-58-20L-47-14-54-15Z M-51 22L-57 31-58 27Z M-19-14L-23-18-23-15Z'
        : 'M9-5L57-12 34-10Z M13 3L58 37 40 21Z M27 19L32 42 34 41Z M23-22L16-14 24-17Z M52 11L60 13 54 18Z M44 46L45 53 48 51Z', edge),
      line(left ? 'M-11-4L-26-16 M-13 1L-39 8 M-28 28L-15 15' : 'M9-5L33-17 M27-1L43-4 M13 3L41 10', '#ffdf91', 1),
      line(left ? 'M-48-10L2 1M-52 19L-1 2M-52-4L-33 6M-46-3L-31 5M-44 39L-20 11'
        : 'M-3-1L50-17M0 4L52 35M32 27L32 39M42-4L49 6M45-5L50 3M17 20L28 45', '#b2eeffac', .62),
    ],
    frames: [
      frame(0, 0, start), frame(.29, 0, start), frame(.32, 1, start, out),
      frame(left ? .58 : .66, .96, burst, 'ease-in'), frame(1, 0, fall),
    ],
  }
}

export const shatteredGlass = design(1.9, () => [pane(), blow(), splinters(true), splinters(false)], true)
