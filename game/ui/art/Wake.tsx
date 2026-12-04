import { useContext, useLayoutEffect, useRef, type ReactNode } from 'react'
import { ScenePlaying } from './SceneFrame.tsx'

const boats = {
  river: { stern: [8, 0], speed: 20, size: 1, life: 4, bounds: [270, 146, 360, 366] },
  foil: { stern: [416, 341], speed: -93, size: 2.6, life: 3.3, bounds: [112, 222, 510, 172] },
  harbor: { stern: [39, 21], speed: 464 / 24, size: .64, life: 2.8, bounds: [0, 0, 400, 36] },
}
type Boat = keyof typeof boats
type Crest = { x: number; y: number; nx: number; ny: number; born: number; seed: number; bow?: DOMPoint }

// A small, broken patch of whitewater. Build the texture once, so the
// individual flecks drift with the swell instead of sparkling every frame.
function spray() {
  const brush = document.createElement('canvas')
  brush.width = 80
  brush.height = 48
  const ink = brush.getContext('2d')!
  const haze = ink.createRadialGradient(40, 24, 0, 40, 24, 22)
  haze.addColorStop(0, '#fff2d659')
  haze.addColorStop(1, '#b5ece000')
  ink.fillStyle = haze
  ink.fillRect(0, 0, 80, 48)
  let seed = 115
  const rand = () => (seed = seed * 16807 % 2147483647) / 2147483647
  ink.fillStyle = '#ffefdc'
  for (let i = 0; i < 170; i++) {
    const x = (rand() + rand() - 1) * 40, y = (rand() + rand() - 1) * 24
    ink.globalAlpha = (.28 + rand() * .72) * (1 - Math.abs(y / 24))
    ink.fillRect(x + 40, y + 24, .8 + rand() * 5, .8 + rand() * 2.3)
  }
  return brush
}

// Spray shoots back from a strut, crests, then settles into the wake.
// The coordinates are where the foil cut the water, even as the hull pitches.
function splash(water: CanvasRenderingContext2D, brush: HTMLCanvasElement,
  x: number, y: number, seconds: number, scale: number, seed: number) {
  const u = seconds / .73
  if (u >= 1) return
  const arc = 4 * u * (1 - u)
  const crest = Math.sin(seed * 4.13)
  const w = (15 + u * 21 + crest * 6) * scale
  const h = w * (.69 + .21 * Math.cos(seed * 1.19))
  const left = x - w * .5 - u * scale * 13
  water.globalAlpha = .97 * (1 - u * u)
  water.drawImage(brush, left, y - h * .51 - arc * (8.4 + crest * 6.4) * scale, w, h)
  water.globalAlpha = .94 * (1 - u)
  water.drawImage(brush, left, y - scale * (2.3 + crest), w * 1.42, scale * (5 + u * 6))
}

// Sample the hull in the water's coordinate system. Where the ship turns,
// each crest continues outwards on its original bearing until it dissolves.
export function Wake({ boat, className, clip, children }: {
  boat: Boat; className: string; clip?: string; children: ReactNode
}) {
  const { stern, speed, size, life, bounds: [left, top, width, height] } = boats[boat]
  const playing = useContext(ScenePlaying)
  const group = useRef<SVGGElement>(null)
  // Keep the existing spray frozen with the boat. The hull's CSS clock
  // stops with the scene, so a long pause does not age or erase the wake.
  const trail = useRef<Crest[]>([])
  useLayoutEffect(() => {
    if (!playing) return
    const root = group.current!
    const clock = root.lastElementChild!.getAnimations()[0]
    if (!clock) return
    const hull = root.querySelector<SVGGElement>('[data-waterline]') ?? root.lastElementChild as SVGGElement
    const water = root.querySelector('canvas')!.getContext('2d')
    if (!water) return
    const brush = spray()
    const foam = trail.current
    let frame = 0, last = 0, seed = foam.at(-1)?.seed ?? 0
    water.setTransform(2, 0, 0, 2, -left * 2, -top * 2)
    const tick = (ms: number) => {
      frame = requestAnimationFrame(tick)
      if (ms - last < 32) return
      last = ms
      const t = Number(clock.currentTime) / 1000
      const from = root.getCTM(), to = hull.getCTM()
      if (!from || !to || !from.a) return
      const m = from.inverse().multiply(to)
      const p = new DOMPoint(...stern).matrixTransform(m)
      if (foam.length && foam.at(-1)!.born > t) foam.length = 0
      while (foam.length && t - foam[0].born >= life) foam.shift()
      const near = foam.at(-1)
      const distance = near ? Math.hypot(p.x - near.x, p.y - near.y) : Infinity
      if (distance > size * .62) {
        const bow = boat === 'foil' ? new DOMPoint(501, 345).matrixTransform(m) : undefined
        const nx = -m.b * size, ny = m.a * size
        // Fill long frames at the same density as short ones. On entry
        // extend the incoming tangent, but never bridge the loop boundary.
        const previous = distance > 55 * size ? undefined : near
        if (!previous) foam.length = 0
        const elapsed = previous ? t - previous.born : t < 1 ? life : 0
        const steps = Math.max(1, Math.round(elapsed * 24))
        for (let i = steps - 1; i >= 0; i--) {
          const f = i / steps, age = elapsed * f
          const dx = previous ? (previous.x - p.x) * f : m.a * speed * age
          const dy = previous ? (previous.y - p.y) * f : (bow ? -6.4 : m.b * speed) * age
          foam.push({ x: p.x + dx, y: p.y + dy, nx, ny, born: t - age, seed: ++seed,
            bow: bow && new DOMPoint(bow.x + dx, bow.y + dy) })
        }
      }
      water.clearRect(left, top, width, height)
      water.strokeStyle = '#ffefd2'
      water.lineCap = 'round'
      for (const [i, c] of foam.entries()) {
        const age = (t - c.born) / life
        const scale = Math.hypot(c.nx, c.ny)
        if (c.bow) {
          const seconds = t - c.born
          // When the bow lifts, the rear foil bites deeper. Use the angle
          // (in degrees) at contact so earlier spray keeps its own height.
          const pitch = Math.atan2(c.nx, c.ny) * 180 / Math.PI
          splash(water, brush, c.x, c.y, seconds, (1 + .4 * pitch) * scale / size, c.seed)
          splash(water, brush, c.bow.x, c.bow.y, seconds * 2.1, (.49 - .18 * pitch) * scale / size, c.seed + 5)
        }
        const swell = Math.sin(age * 8 + c.seed * .31)
        const opacity = (1 - age) ** 1.55 * Math.min(1, scale / size)
        for (let bank = -1; bank <= 1; bank++) {
          const wind = Math.sin(c.seed * 14.112 + bank * 3.41 - age * 5)
          const spread = bank * (1.25 + age * 20 + swell * .31) + wind * (.49 + age * 1.35)
          const w = (bank ? 6 : 11) * scale * (1 + age * .45 + wind * .43)
          const h = w * (bank ? .43 : .64)
          water.globalAlpha = opacity * (bank ? .53 : .26) * (.8 + wind * .19)
          const x = c.x + c.nx * spread, y = c.y + c.ny * spread * .58
          water.drawImage(brush, x - w / 2, y - h / 2, w, h)
          // Fine continuous crests give the spray a readable V at a distance.
          const prev = foam[i - 1]
          if (bank && prev && wind > -.82) {
            water.lineWidth = scale * (.56 + .24 * wind)
            water.globalAlpha = opacity * .68
            water.beginPath()
            water.moveTo(x, y)
            water.lineTo(prev.x + prev.nx * spread, prev.y + prev.ny * spread * .58)
            water.stroke()
          }
        }
      }
    }
    frame = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(frame)
  }, [playing, boat])

  return <g ref={group}>
    <foreignObject clipPath={clip} x={left} y={top} width={width} height={height}>
      <canvas width={width * 2} height={height * 2} style={{ width: '100%', height: '100%' }} />
    </foreignObject>
    <g className={className}>{children}</g>
  </g>
}
