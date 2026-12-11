import { useContext, useId, useLayoutEffect, useRef } from 'react'
import { ScenePlaying } from './SceneFrame.tsx'
import { drawCoach, track } from './rail.ts'
import * as styles from './river.module.css'

// The two views approach the glasshouse from different sides. Start
// behind the utility block, then disappear behind the dome or crane.
const morning = track(492, 296, [[514, 322, 307, 330, 348, 359], [389, 388, 274, 439, 67, 466]],
  y => 6.5 + (y - 296) * .098)
const evening = track(349, 414, [[461, 448, 524, 459, 253, 523]], y => 9 + (y - 414) * .098)

export function RiverRail({ dusk, empty }: { dusk: boolean; empty: string }) {
  const id = useId()
  const playing = useContext(ScenePlaying)
  const canvas = useRef<HTMLCanvasElement>(null)
  const line = useRef<SVGPathElement>(null)
  useLayoutEffect(() => {
    if (!playing) return
    const ctx = canvas.current!.getContext('2d')
    const rail = line.current!, clock = rail.getAnimations()[0]
    if (!ctx || !clock) return
    const { point, distance } = (dusk ? evening : morning).samples()
    ctx.setTransform(2, 0, 0, 2, -160, -520)
    let frame = 0, last = -100
    const tick = (ms: number) => {
      frame = requestAnimationFrame(tick)
      if (ms - last < 30) return
      last = ms
      ctx.clearRect(80, 260, 440, 280)
      const head = (Number(clock.currentTime) * .0038 + distance - (dusk ? 5.1 : 10.6)) % (distance + 14)
      for (let i = 3; i >= 0; i--) {
        const s = head - i * 2.8
        if (s < 0 || s > distance + 2.8) continue
        ctx.globalAlpha = Math.min(.94, s / 4)
        drawCoach(ctx, point(s - 2.8), point(s), i, 3, dusk)
      }
    }
    tick(performance.now())
    return () => cancelAnimationFrame(frame)
  }, [playing, dusk])

  return <g transform="scale(.5)">
    <defs>
      <filter id={id + 'soft'} x="-20%" y="-30%" width="140%" height="160%">
        <feGaussianBlur stdDeviation="2.6" />
      </filter>
      <mask id={id + 'clear'} maskUnits="userSpaceOnUse" x="230" y="328" width="248" height="209">
        <path filter={'url(#' + id + 'soft)'} fill="white" stroke="white" strokeWidth="3"
          d={dusk ? 'M297 474Q389 454 421 445L442 451L427 470L305 508Z' :
            'M258 395Q337 374 351 358L373 361L371 385Q319 412 260 425Z'} />
      </mask>
      <clipPath id={id + 'span'}>
        <path d={dusk ? 'M378 382L387 457L310 463L300 477L306 512H484V382Z' :
          'M106 288H471L499 306V495H111L109 456Z'} />
      </clipPath>
    </defs>
    <g mask={'url(#' + id + 'clear)'} fill="none">
      <image href={empty} width="1536" height="1024" y={dusk ? 30 : 23} />
      <path stroke={dusk ? '#3e3543' : '#263947'} strokeWidth="21"
        d={dusk ? 'M274 516Q511 455 417 438' : 'M239 429Q411 374 354 360'} />
      <path stroke={dusk ? '#615561' : '#43525a'} strokeWidth="3.2"
        d={dusk ? 'M274 511Q501 454 417 437' : 'M239 421Q403 372 352 359'} />
      <path stroke={dusk ? '#826066' : '#b7a187'} strokeWidth="1.2"
        d={dusk ? 'M274 520Q514 458 416 437' : 'M239 431Q409 377 354 360'} />
    </g>
    <g clipPath={'url(#' + id + 'span)'}>
      <path ref={line} className={styles.trackLight} d={dusk ? evening.d : morning.d}
        pathLength="100" fill="none" stroke={dusk ? '#ffd2aa' : '#fff2bf'} strokeWidth="1.5" />
      <foreignObject x="80" y="260" width="440" height="280">
        <canvas ref={canvas} width="880" height="560" className={styles.train} />
      </foreignObject>
    </g>
  </g>
}
