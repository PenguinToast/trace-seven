import { design, frame, ink, line, pose } from './accentPaths.ts'
import type { Layer } from './playAccent.ts'

const still = 'none'
function night(): Layer {
  return {
    background: [
      'radial-gradient(ellipse 53% 21% at 49% 31%, #04041587, #08061fe8 66%, transparent)',
      'radial-gradient(ellipse 42% 8% at 56% 44%, #010b18db, transparent)',
    ].join(','),
    art: [],
    frames: [frame(0, 0, still), frame(.18, 1, still), frame(.8, .98, still), frame(1, 0, still)],
  }
}

// Draw two folds of northern lights. The bottom edge of each curtain
// is bright and narrow. Rays stream upwards, thinning into violet.
function curtain(near: boolean, mat = false): Layer {
  const base = (x: number) => near
    ? -16 - .14 * x + 3 * Math.sin(.14 * x) - 1.8 * Math.sin(.28 * x)
    : -39 - .11 * x - 4 * Math.sin(.12 * x) + 1.6 * Math.cos(.3 * x)
  const ranges = mat ? [[-46, 46]] : near ? [[-90, 13], [29, 90]] : [[-90, 90]]
  const curl = (x: number) => Math.sin(Math.max(0, Math.abs(x) - 48) * .068) ** 2
  const y = (x: number) => +(base(x) + curl(x) * (near ? 26 : 13)).toFixed(2)
  const depth = (x: number) => (1 + curl(x)) * Math.min(1, (90 - Math.abs(x)) / 15)
  const curve = (dy: number) => ranges.map(([a, b]) => {
    let points = ''
    for (let x = a; x <= b; x++) points += `${x} ${+(y(x) - dy).toFixed(2)} `
    return 'M' + points
  }).join('')
  // Outside the illustration each fold hangs lower, opens up into a
  // deep column of light and finally narrows to a point in the dark.
  const fold = (width: number) => ranges.map(([a, b]) => {
    const point = (x: number, dy: number) => `${x} ${+(y(x) + dy * depth(x)).toFixed(2)} `
    let points = ''
    for (let x = a; x < b; x += 2) points += point(x, -.88 * width)
    points += point(b, -.88 * width)
    for (let x = b; x > a; x -= 2) points += point(x, .14 * width)
    return 'M' + points + point(a, .14 * width) + 'Z'
  }).join('')
  let rays = ''
  for (const [a, b] of ranges) for (let x = a; x < b; x++) {
    const height = 12 + 5 * Math.sin(.6 * x) + 6 * Math.sin(4 * x)
    const rise = Math.min(y(x) + (Math.abs(x) > 55 ? 66 : 52), height * depth(x))
    rays += `M${x} ${y(x)}l-1 ${(-rise).toFixed(1)}L${x + .5} ${y(x + .5)}Z`
  }
  const drift = near ? pose(2, .9) : pose(-2, 1)
  return {
    background: near
      ? 'radial-gradient(ellipse 32% 8% at 37% 35%, #ad48f28c, transparent)'
      : 'radial-gradient(ellipse 46% 8% at 53% 18%, #8e36ed9e, transparent)',
    art: [
      ...Array.from({ length: 23 }, (_, i) => {
        const width = 12 * (.835 ** i)
        const color = i < 4 ? '#b443e81c' : i < 11 ? '#42ebbd20' : '#9cff9b2c'
        return mat ? line(curve(width * .36), color, width) : ink(fold(width), color)
      }),
      ink(rays, '#92ffd82b'),
    ],
    frames: [
      frame(0, 0, drift), frame(near ? .24 : .04, 0, drift),
      frame(near ? .62 : .42, near ? .82 : 1, still, 'ease-in'),
      frame(1, 0, near ? pose(-2, -1) : pose(2, -.7)),
    ],
  }
}

function cold(): Layer {
  const start = pose(4, -3)
  return {
    background: 'radial-gradient(ellipse 39% 5% at 49% 47%, #90ebc77d, transparent)',
    art: [
      ink('M35-13L6-4 23-8Z M13-16L-28-2-14-6Z M-13-24L-46-12-37-16Z M43-29L24-22 29-25Z', '#dbefff35'),
      line('M13-38h.48M39-43h.5M21-47h.7M-13-18h.6M-6-44h.6M-31-41h.7M-24-22h.6M-9-34h.7M31-35h.6M-39-18h.6M37-11h.8M18-23h.5', '#d2fff9', .55),
      line('M-33-28l2-1M-15-10l2-1M34-17l2-1M3-16l1-.6M14-6l2-1M-5-25l1-.5M-39-9l3-1.4', '#dbecff97', .45),
    ],
    frames: [frame(0, 0, start), frame(.42, .8, pose(1, -.5)), frame(.72, 1, pose(-2, .6)), frame(1, 0, pose(-4, 1))],
  }
}

// Put the hood in front of the moving sky. Pick out the lit seam of
// the coat, the glasses and the barrel while leaving the face in shadow.
function rim(): Layer {
  const snow = cold()
  const edge = 'M5-32.5L10-34Q13-37 15.3-38.4Q15.8-45.6 18.5-45.9Q21.1-46 23-38.7L25.8-37.4Q29-32.4 30-28'
  return {
    background: snow.background,
    art: [
      ...snow.art,
      line(edge, '#60fbd940', 2),
      ink('M15.3-38.4Q15.8-45.6 18.5-45.9Q21.1-46 23-38.7L19.5-35.3Z', '#070d1b'),
      ink('M19-45.7Q21.2-45.5 23-38.7L21-37.2 21.4-40Z M24-38L26-37 29.6-29 26-35Z', '#375068'),
      line(edge, '#7edada', .54),
      line('M18-45.9Q20-46.7 22-41.2M23.1-38.6L25.6-37.5M30-28v1.5l-1 1M-3-28.6L1.7-31.4', '#cdfff2', .43),
      ink('M16.9-41.9l3.3-.4-2.5.8Z M23-38l2 6-.6-4Z M9-29L13-31.7 13-30.8Z M25-20L27-5 25.2-14Z', '#98d2de'),
      line('M-68-28h.6M-79-10h.7M-62-42h.8M-59 12h1M-83 4h.55M71-54h.95M56-34h.6M81-29h1M66 7h.56M62-25h.72M73-18h.45', '#d8fcff', .67),
    ],
    frames: [frame(0, 0, still), frame(.31, 1, still), frame(.79, 1, still), frame(1, 0, still)],
  }
}

export const polarNight = design(1.9, () => [night(), curtain(false), curtain(true), rim()], true)

// Nothing interrupts the near curtain when the lights fill the mat.
export const polarSky = design(1, () => [night(), curtain(false, true), curtain(true, true), cold()], true)
