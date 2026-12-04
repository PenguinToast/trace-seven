import * as styles from './rain.module.css'
import { painting } from './painting.ts'

// Tile each depth three times so drops that straddle the join stay intact.
// The nearer drops make a longer streak and cross the frame more quickly.
function layer(count: number, length: number) {
  const strokes = Array.from({ length: count }, (_, i) =>
    'M' + ((i * 157 + count) % 409) + ' ' + ((i * i * 47 + i * 83) % 151) + 'v' + (length + i % 7)).join('')
  return [-302, -151, 0].map(y => <path key={y} d={strokes} transform={'translate(0 ' + y + ')'} />)
}

const depths = [
  { drops: layer(164, 2), width: .26, opacity: .22, duration: 1 },
  { drops: layer(48, 8), width: .4, opacity: .28, duration: .51 },
]

export function Shower({ seconds = .94, weight = 1 }) {
  return <g stroke="#d5eeff" strokeLinecap="round" fill="none">
    {depths.map(({ drops, width, opacity, duration }) =>
      <g key={duration} className={styles.rain} style={{ animationDuration: seconds * duration + 's' }}
        opacity={opacity} strokeWidth={width * weight}>{drops}</g>)}
  </g>
}

// Outside a nested SVG, move each static sheet in CSS. The lower half starts
// in view, then the identical upper half takes its place over one cycle.
export function RainSheets({ seconds, weight }: { seconds: number; weight: number }) {
  return <>{depths.map(({ drops, width, opacity, duration }) =>
    <div key={duration} className={styles.sheet} style={{ animationDuration: seconds * duration + 's', opacity }}>
      <svg viewBox="0 -151 360 302" preserveAspectRatio="none" fill="none"
        stroke="#d5eeff" strokeLinecap="round" strokeWidth={width * weight}>{drops}</svg>
    </div>)}</>
}

const ring = <path d="M-5 0Q-4-.93 1-.75M5 0Q5 .88-1 .8L-3 .67" fill="none" stroke="#e4f9ff" strokeWidth=".42" />
type Patch = { x: number; y: number; w: number; h: number; count: number }

// Impact rings flatten and shrink with distance from the camera.
function impacts({ x, y, w, h, count }: Patch) {
  return Array.from({ length: count }, (_, i) => {
    const depth = (i * 17 % 13) / 13
    return {
      x: x + w * (i * 137 % 219) / 219, y: y + h * depth, scale: .58 + depth,
      timing: { animationDelay: -i * .79 + 's', animationDuration: 1.1 + i % 4 * .21 + 's' },
    }
  })
}

export function RainRings(patch: Patch) {
  return <>{impacts(patch).map(({ x, y, scale, timing }, i) =>
    <g key={i} transform={`translate(${x} ${y}) scale(${scale})`}>
      <g className={styles.impact} style={timing}>{ring}</g>
    </g>)}</>
}

export function PuddleDrops({ w, h }: { w: number; h: number }) {
  const { box } = painting(w, h)
  const drops = impacts({ x: w * .11, y: h * .22, w: w * .78, h: h * .56, count: 8 })
  return <>{drops.map(({ x, y, scale, timing }, i) =>
    <span key={i} className={styles.impact} style={{ ...box(x - 6 * scale, y - 2 * scale, 12 * scale, 4 * scale), ...timing }}>
      <svg viewBox="-6 -2 12 4" preserveAspectRatio="none">{ring}</svg>
    </span>)}</>
}
