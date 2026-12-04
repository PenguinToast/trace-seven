import * as styles from './rain.module.css'

// Tile each depth three times so drops that straddle the join stay intact.
// The nearer drops make a longer streak and cross the frame more quickly.
function layer(count: number, length: number) {
  const strokes = Array.from({ length: count }, (_, i) =>
    'M' + ((i * 157 + count) % 409) + ' ' + ((i * i * 47 + i * 83) % 151) + 'v' + (length + i % 7)).join('')
  return [-302, -151, 0].map(y => <path key={y} d={strokes} transform={'translate(0 ' + y + ')'} />)
}

const fine = layer(164, 2)
const near = layer(48, 8)

export function Shower({ seconds = .94, weight = 1 }) {
  return <g stroke="#d5eeff" strokeLinecap="round" fill="none">
    <g className={styles.rain} style={{ animationDuration: seconds + 's' }}
      opacity=".22" strokeWidth={.26 * weight}>{fine}</g>
    <g className={styles.rain} style={{ animationDuration: seconds * .51 + 's' }}
      opacity=".28" strokeWidth={.4 * weight}>{near}</g>
  </g>
}

// Impact rings flatten and shrink with distance from the camera.
export function RainRings({ x, y, w, h, count }: { x: number; y: number; w: number; h: number; count: number }) {
  return <g fill="none" stroke="#e4f9ff" strokeWidth=".42">
    {Array.from({ length: count }, (_, i) => {
      const depth = (i * 17 % 13) / 13
      const u = x + w * (i * 137 % 219) / 219
      return <g key={i} transform={`translate(${u} ${y + h * depth}) scale(${.58 + depth})`}>
        <g className={styles.impact} style={{ animationDelay: -i * .79 + 's', animationDuration: 1.1 + i % 4 * .21 + 's' }}>
          <path d="M-5 0Q-4-.93 1-.75M5 0Q5 .88-1 .8L-3 .67" />
        </g>
      </g>
    })}
  </g>
}
