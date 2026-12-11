type Point = { x: number; y: number; h: number }
type Cubic = [x1: number, y1: number, x2: number, y2: number, x3: number, y3: number]

// Use the same control points for the painted line and the train. Sampling
// SVG arc length required a browser geometry query per pixel each time
// the scene resumed. Build each fixed route once, on first playback.
export function track(x: number, y: number, curves: Cubic[], height: (y: number) => number) {
  let samples: ReturnType<typeof along> | undefined
  return {
    d: `M${x} ${y}` + curves.map(c => 'C' + c.join(' ')).join(''),
    samples: () => samples ??= along(x, y, curves, height),
  }
}

function along(x0: number, y0: number, curves: Cubic[], height: (y: number) => number) {
  const rail: Point[] = [{ x: x0, y: y0, h: height(y0) }]
  // Integrate distance in car heights. The far bends are foreshortened,
  // especially where the train is moving straight towards the viewer.
  let last = rail[0], distance = 0, length = 0
  for (const [x1, y1, x2, y2, x3, y3] of curves) {
    for (let i = 1; i <= 128; i++) {
      const t = i / 128, u = 1 - t
      const x = u * u * u * x0 + 3 * u * u * t * x1 + 3 * u * t * t * x2 + t * t * t * x3
      const y = u * u * u * y0 + 3 * u * u * t * y1 + 3 * u * t * t * y2 + t * t * t * y3
      const dx = x - last.x, dy = y - last.y
      length += Math.hypot(dx, dy)
      const step = Math.hypot(dx, 2.8 * dy) / height(last.y + dy / 2)
      while (rail.length / 20 <= distance + step) {
        const f = (rail.length / 20 - distance) / step
        rail.push({ x: last.x + dx * f, y: last.y + dy * f, h: height(last.y + dy * f) })
      }
      distance += step
      last = { x, y, h: height(y) }
    }
    x0 = x3
    y0 = y3
  }
  const point = (s: number) => {
    const at = Math.max(0, Math.min(rail.length - 2, s * 20))
    const i = Math.floor(at), a = rail[i], b = rail[i + 1], f = at - i
    return { x: a.x + (b.x - a.x) * f, y: a.y + (b.y - a.y) * f, h: a.h + (b.h - a.h) * f }
  }
  return { point, distance, length }
}

// Model each rigid carriage between two couplings. On the hairpin the
// passenger windows turn edge-on and the roof and windscreen come into view.
export function drawCoach(ctx: CanvasRenderingContext2D, a: Point, b: Point, index: number, last: number, dusk = false) {
  const dx = b.x - a.x, dy = b.y - a.y, h = (a.h + b.h) / 2
  const length = Math.hypot(dx, dy * 2.8)
  if (length < .2) return
  const side = dx < 0 ? -1 : 1
  const w = -dy * 2.8 / length * h * .41, v = dx / length * h * .14
  const cab = index === 0, end = index === last
  const front = cab ? .59 : .975, back = end ? .32 : .025
  const sunny = side > 0
  const enamel = ctx.createLinearGradient(a.x, a.y, a.x + dy * h / length * side, a.y - h)
  enamel.addColorStop(0, dusk ? '#473544' : sunny ? '#8e6250' : '#394750')
  enamel.addColorStop(.27, dusk ? '#82515a' : sunny ? '#ffc7a3' : '#929297')
  enamel.addColorStop(.76, dusk ? '#a46969' : sunny ? '#ffe9d7' : '#b4babc')
  enamel.addColorStop(1, dusk ? '#d7a59b' : '#fff3ce')
  const face = (fill: string | CanvasGradient, ...points: [number, number, number][]) => {
    ctx.beginPath()
    for (const [t, z, across] of points) {
      ctx.lineTo(a.x + dx * t + w * across, a.y + dy * t - z * (a.h + (b.h - a.h) * t) + v * across)
    }
    ctx.closePath()
    ctx.fillStyle = fill
    ctx.fill()
  }
  const strip = (fill: string | CanvasGradient, start: number, stop: number, top: number, bottom: number) =>
    face(fill, [start, top, side], [stop, top, side], [stop, bottom, side], [start, bottom, side])
  face('#45292199', [0, 0, -1], [1.04, 0, -1], [1.04, -.08, 1], [0, -.08, 1])
  face('#463b32', [back, .83, 1], [front, .83, 1], [front, .83, -1], [back, .83, -1])
  strip('#403b37', back - .02, front + .02, .83, .08)
  face(enamel, [0, .19, side], [back, .89, side], [front, .89, side],
    [1, .22, side], [.94, .06, side], [.045, .06, side])
  const glass = dusk ? '#462b36' : sunny ? '#522b23' : '#2b353d'
  strip(glass, back + .035, front - .035, .76, .32)
  const panes = cab || end ? 5 : 8
  const width = (front - back - .1) / panes
  for (let i = 0; i < panes; i++) {
    const x = back + .05 + width * i
    const seat = (index * 3 + i * 7 + i * i) % 11
    strip(seat ? '#f9ad58' : '#b57145', x, x + width * .83, .67, .4)
    strip(seat ? '#ffda87' : '#da9351', x, x + width * .83, .67, .6)
    if (h > 11 && seat < 7) {
      const top = .54 + seat * .012, mid = x + width * (.34 + .055 * (seat % 4))
      face('#75402f', [x, .4, side], [mid - width * .31, .47, side], [mid - width * .15, .49, side],
        [mid - width * .18, top - .025, side], [mid, top, side], [mid + width * .17, top - .025, side],
        [mid + width * .14, .49, side], [mid + width * .32, .46, side], [x + width * .83, .4, side])
    }
  }
  strip(sunny ? '#d98543' : '#d4985c', back, front, .28, .215)
  strip('#453832', back, front, .11, .06)
  face(dusk ? '#af8388' : sunny ? '#fff1d2' : '#fae3bd', [back, .89, -1], [front, .89, -1], [front, .89, 1], [back, .89, 1])
  face(dusk ? '#79545f' : '#bcaba0', [back + .08, .91, -.38], [front - .07, .91, -.38], [front - .07, .91, .06], [back + .08, .91, .06])
  strip(dusk ? '#ecaaa4' : '#fff4d2', back, front, .89, .84)
  if (!cab) face('#51483e', [front, .89, -1], [front, .89, 1], [1, .13, 1], [1, .13, -1])
  if (cab || end) {
    const tip = cab ? 1 : 0, start = cab ? front : back
    const visor = tip * .79 + start * .21
    const brow = tip * .24 + start * .76, chin = tip * .95 + start * .05
    face(enamel, [start, .89, -1], [start, .89, 1], [brow, .84, .96], [chin, .32, .84],
      [chin, .32, -.84], [brow, .84, -.96])
    face(enamel, [start, .89, side], [brow, .84, .96 * side], [chin, .32, .84 * side],
      [tip, .16, .68 * side], [chin, .09, .66 * side], [start, .06, side])
    face(glass, [start, .76, side], [visor, .32, .87 * side], [start, .32, side])
    face('#20303a', [brow, .81, -.78], [brow, .81, .78], [visor, .41, .71], [visor, .41, -.71])
    face('#53616a', [brow, .81, -.72], [brow, .81, -.26], [visor, .41, .05], [visor, .41, -.39])
    face(enamel, [chin, .32, -.84], [chin, .32, .84], [tip, .16, .68], [tip, .16, -.68])
    face('#4b4744', [tip, .16, -.68], [tip, .16, .68], [chin, .04, .6], [chin, .04, -.6])
    const x = a.x + dx * tip, y = a.y + dy * tip - .19 * h
    const glow = ctx.createRadialGradient(x, y, 0, x, y, h * .82)
    glow.addColorStop(0, cab ? '#ffca6ed1' : '#ff452598')
    glow.addColorStop(1, '#ff823600')
    ctx.fillStyle = glow
    ctx.fillRect(x - h, y - h, 2 * h, 2 * h)
    ctx.fillStyle = cab ? '#fffde1' : '#ff6636'
    ctx.beginPath()
    ctx.ellipse(x, y, .13 * h, .052 * h, 0, 0, Math.PI * 2)
    ctx.fill()
  }
}
