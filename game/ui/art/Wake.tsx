import { useCallback, type ReactNode } from 'react'

const boats = {
  river: { stern: [8, 0], size: 1, life: 4, bounds: [270, 146, 360, 366] },
  foil: { stern: [296, 309], size: 3, life: 2.6, bounds: [112, 222, 510, 172] },
  harbor: { stern: [39, 21], size: .64, life: 2.8, bounds: [0, 0, 400, 36] },
}
type Boat = keyof typeof boats
type Crest = { x: number; y: number; nx: number; ny: number; born: number; seed: number }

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

// Sample the stern in the water's coordinate system. Where the ship turns,
// each crest continues outwards on its original bearing until it dissolves.
export function Wake({ boat, className, clip, children }: {
  boat: Boat; className: string; clip?: string; children: ReactNode
}) {
  const { stern, size, life, bounds: [left, top, width, height] } = boats[boat]
  const trace = useCallback((root: SVGGElement | null) => {
    if (!root) return
    const hull = root.lastElementChild as SVGGElement
    const water = root.querySelector('canvas')!.getContext('2d')
    if (!water) return
    const brush = spray()
    const foam: Crest[] = []
    let frame = 0, last = 0, seed = 0
    water.setTransform(2, 0, 0, 2, -left * 2, -top * 2)
    const tick = (ms: number) => {
      frame = requestAnimationFrame(tick)
      if (ms - last < 32) return
      last = ms
      const t = ms / 1000
      const from = root.getCTM(), to = hull.getCTM()
      if (!from || !to || !from.a) return
      const m = from.inverse().multiply(to)
      const p = new DOMPoint(...stern).matrixTransform(m)
      while (foam.length && t - foam[0].born >= life) foam.shift()
      const near = foam.at(-1)
      const distance = near ? Math.hypot(p.x - near.x, p.y - near.y) : Infinity
      if (distance > 55 * size) foam.length = 0
      if (distance > size * .62) {
        foam.push({ x: p.x, y: p.y, nx: -m.b * size, ny: m.a * size, born: t, seed: ++seed })
      }
      water.clearRect(left, top, width, height)
      if (boat === 'foil') {
        // Turbulence directly under the hull and the forward strut. A
        // shallow wash races aft over the darker painted contact shadow.
        water.save()
        water.transform(m.a, m.b, m.c, m.d, m.e, m.f)
        for (let i = 0; i < 42; i++) {
          const u = ((i * .618 + t * 1.8) % 1)
          const spray = Math.sin(i * 53 + t * 9)
          water.globalAlpha = (.72 + .23 * spray) * Math.sin(Math.PI * u)
          if (i < 30) water.drawImage(brush, 407 - u * 128, 334 - u * 31 + spray * 2.4, 23, 12)
          else water.drawImage(brush, 497 - u * 44, 344 - u + spray, 14, 5)
        }
        water.restore()
      }
      for (const c of foam) {
        const age = (t - c.born) / life
        const scale = Math.hypot(c.nx, c.ny)
        const swell = Math.sin(age * 8 + c.seed * .31)
        const opacity = (1 - age) ** 1.55 * Math.min(1, scale / size)
        for (let bank = -1; bank <= 1; bank++) {
          const wind = Math.sin(c.seed * 14.112 + bank * 3.41 - age * 5)
          const spread = bank * (1.25 + age * 20 + swell * .31) + wind * (.49 + age * 1.35)
          const w = (bank ? 6 : 11) * scale * (1 + age * .45 + wind * .43)
          const h = w * (bank ? .43 : .64)
          water.globalAlpha = opacity * (bank ? .53 : .26) * (.8 + wind * .19)
          water.drawImage(brush, c.x + c.nx * spread - w / 2, c.y + c.ny * spread * .58 - h / 2, w, h)
        }
      }
    }
    const watch = new ResizeObserver(([entry]) => {
      cancelAnimationFrame(frame)
      if (entry.contentRect.width) frame = requestAnimationFrame(tick)
    })
    watch.observe(root.ownerSVGElement!)
    return () => { watch.disconnect(); cancelAnimationFrame(frame) }
  }, [boat])

  return <g ref={trace}>
    <foreignObject clipPath={clip} x={left} y={top} width={width} height={height}>
      <canvas width={width * 2} height={height * 2} style={{ width: '100%', height: '100%' }} />
    </foreignObject>
    <g className={className}>{children}</g>
  </g>
}
