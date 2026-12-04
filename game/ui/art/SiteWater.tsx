import * as styles from './siteWater.module.css'
import { RainRings, RainSheets } from './Rain.tsx'
import { siteArt } from './painting.ts'

export function Downpour({ dock }: { dock: boolean }) {
  return <>
    <div className={styles.downpour} style={siteArt.box(0, 0, 360, 151)}><RainSheets /></div>
    <RainRings frame={siteArt} x={140} y={dock ? 102 : 114} w={219} h={dock ? 28 : 16} count={14} />
  </>
}

// Let narrow ribbons of foam accelerate over the lip. Each trace ends in
// the spray above the pool. The next set starts before this one has landed.
export function Spillway({ distant = false }: { distant?: boolean }) {
  const streams = distant
    ? ['M212 84Q209 87 208 103M214 84Q211 89 210 101', 'M266 43Q269 43 269 51M282 43Q284 43 285 55M305 49Q307 50 307 57']
    : ['M130 92Q128 92 124 112L121 118M141 89Q137 90 131 115M168 88Q166 88 163 101',
       'M149 90Q146 90 142 104L138 114M101 94Q99 95 97 103M157 90Q153 91 150 110',
       'M138 93Q136 93 132 108M109 94Q107 94 105 104M164 89Q161 90 158 104']
  return <g fill="none" stroke="#fff9de" strokeLinecap="round" strokeWidth={distant ? .45 : .78}>
    {streams.map((d, i) => <path key={i} d={d} className={styles.runnel}
      style={{ animationDelay: -.53 * i + 's', animationDuration: (distant ? 1.25 : .91) + i * .17 + 's' }} />)}
  </g>
}

// Two overlapping sheets of spray spring from opposite sides of the
// wheel. Separate horizontal drift from the rise and fall under gravity.
export function WheelSpray() {
  return <>
    <g fill="#fff5d3">
      {[0, 1, 2, 3].map(i => <g key={i} transform={i % 2 ? 'translate(142 192) scale(.85 1)' : 'translate(154 197) scale(-1.3 1.5)'}>
        <g className={styles.outward} style={{ animationDelay: -i * .54 + 's' }}>
          <g className={styles.arc}>
            {Array.from({ length: 17 }, (_, k) => <ellipse key={k} cx={(k * 29 + i * 13) % 21}
              cy={-((k * k * 13 + i * 3) % 26)} rx={.22 + k % 4 * .1} ry={.34 + k % 3 * .21} />)}
          </g>
        </g>
      </g>)}
    </g>
    <g stroke="#fff3cc" strokeWidth=".6" fill="none" strokeLinecap="round">
      <path className={styles.runoff} d="M222 94L223 104V117M226 102V128M240 94V120M248 97L249 118M260 121V130M198 121V142M194 127V139" />
    </g>
  </>
}
