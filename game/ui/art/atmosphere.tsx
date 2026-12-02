import type { CSSProperties } from 'react'
import './atmosphere.css'

// Plot on the paintings at half resolution. These local patches track the crop
// of the parent cel, and don't need per-frame canvas or full-screen blending.
export function patch(x: number, y: number, w: number, h: number): CSSProperties {
  return { left: x / 8.36 + '%', top: y / 4.7 + '%', width: w / 8.36 + '%', height: h / 4.7 + '%' }
}

export function lamp(
  x: number,
  y: number,
  w: number,
  h: number,
  light: 'red' | 'amber' | 'blue' | 'storm' | 'mint' | 'rose',
  seconds: number,
  delay = 0,
) {
  return (
    <div
      className={'celLamp ' + light}
      style={{
        ...patch(x - w / 2, y - h / 2, w, h),
        animationDuration: seconds + 's',
        animationDelay: delay + 's',
      }}
    />
  )
}

// Two copies of one pen stroke field slide behind the crop. Offset repeat
// lengths and speeds by location to keep a sense of depth.
const drops = Array.from(
  { length: 63 },
  (_, i) => `M${(i * 127) % 220} ${(i * i * 13) % 120}v${9 + (i % 16)}`,
).join('')
export function rain(x: number, y: number, w: number, h: number, seconds: number, angle: number) {
  return (
    <div className="celRain" style={{ ...patch(x, y, w, h), transform: 'skewX(' + angle + 'deg)' }}>
      <div style={{ animationDuration: seconds + 's' }}>
        <svg viewBox="0 0 220 240" preserveAspectRatio="none" fill="none" stroke="#cdfafb" strokeWidth=".85">
          {[-120, 0, 120].map((y) => (
            <path d={drops} key={y} transform={'translate(0 ' + y + ')'} />
          ))}
        </svg>
      </div>
    </div>
  )
}

export function passing(x: number, y: number, dx: number, dy: number, seconds: number, delay: number) {
  return (
    <div
      className="celHeadlight"
      style={
        {
          ...patch(x - 4, y - 4, 8, 8),
          '--dx': dx * 12.5 + '%',
          '--dy': dy * 12.5 + '%',
          animationDuration: seconds + 's',
          animationDelay: delay + 's',
        } as CSSProperties
      }
    />
  )
}
