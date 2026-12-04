import { useContext, useId, useLayoutEffect, useRef } from 'react'
import { ScenePlaying } from './SceneFrame.tsx'
import { along, drawCoach } from './rail.ts'
import { behind } from './sources.ts'
import { patch } from './atmosphere.tsx'
import * as styles from './monorail.module.css'

// Trace the deck to both tangents of the nearest hairpin. The couplings
// overhang the outside edge slightly so the rigid cars span the curve.
const far = 'M707 514C554 519 433 537 645 549S775 581 650 601'
const near = 'C562 614 490 623 490 642C490 662 576 685 679 711C751 729 823 748 852 752Q935 772 997 831'

export function Monorail() {
  const id = useId(), playing = useContext(ScenePlaying)
  const rail = useRef<SVGPathElement>(null)
  const vehicles = useRef<HTMLCanvasElement>(null)
  const elapsed = useRef(0)
  useLayoutEffect(() => {
    if (!playing) return
    const canvas = vehicles.current!, ctx = canvas.getContext('2d')
    if (!ctx) return
    const track = rail.current!, length = track.getTotalLength()
    const path = new Path2D(far + near)
    const { point, distance } = along(track, y => 5.4 + (y - 514) * .106)
    ctx.setTransform(2, 0, 0, 2, -920, -970)
    const start = performance.now() - elapsed.current
    let frame = 0, last = -100
    const draw = (time: number) => {
      frame = requestAnimationFrame(draw)
      if (time - last < 1000 / 40) return
      last = time
      elapsed.current = time - start
      ctx.clearRect(460, 485, 480, 324)
      // Paint the glint on the same small canvas and clock as the trains.
      ctx.save()
      ctx.globalAlpha = 1
      ctx.strokeStyle = '#fff3bf'
      ctx.lineWidth = 1.75
      ctx.setLineDash([length * .12, length * .88])
      ctx.lineDashOffset = -length * (elapsed.current % 12000) / 12000
      ctx.stroke(path)
      ctx.restore()
      // Two services on the viaduct, with the near one already on the
      // last curve when the welcome screen first appears.
      const gap = (distance + 28) / 2
      const phase = (elapsed.current / 1000 * 6.3 + distance - 12) % gap
      for (const lead of [phase, phase + gap]) {
        for (let i = 8; i >= 0; i--) {
          const s = lead - i * 2.45
          if (s < 0 || s > distance + 2.45) continue
          ctx.globalAlpha = Math.min(1, s / 6)
          drawCoach(ctx, point(s - 2.45), point(s), i, 8)
        }
      }
    }
    draw(performance.now())
    return () => cancelAnimationFrame(frame)
  }, [playing])
  return <svg className={styles.monorail} style={patch(230, 242.5, 240, 162)} viewBox="460 485 480 324" preserveAspectRatio="none">
    <defs>
      <filter id={id + 'soft'}><feGaussianBlur stdDeviation="5" /></filter>
      <mask id={id + 'empty'} maskUnits="userSpaceOnUse" x="442" y="540" width="400" height="222">
        <path fill="white" filter={'url(#' + id + 'soft)'} d="M462 608Q537 586 675 574L760 580
          746 608Q632 623 533 646L801 700 806 754Q551 707 453 663Z" />
      </mask>
      <clipPath id={id + 'front'}>
        <path d="M440 470H953V740L867 743 859 744 845 756 787 793H440Z" />
      </clipPath>
    </defs>
    <image href={behind.viaduct} x="442" y="540" width="400" height="222" mask={'url(#' + id + 'empty)'} />
    <g clipPath={'url(#' + id + 'front)'}>
      <path ref={rail} d={far + near} fill="none" />
      <foreignObject x="460" y="485" width="480" height="324">
        <canvas ref={vehicles} width="960" height="648" />
      </foreignObject>
    </g>
  </svg>
}
