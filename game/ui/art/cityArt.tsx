import type { CSSProperties } from 'react'

// Coordinates on the half-size painting. Keep each moving surface local to
// its subject. The original, uninterrupted painting stays behind the layers.
export function box(x: number, y: number, w: number, h: number): CSSProperties {
  return { left: x / 7.68 + '%', top: y / 5.12 + '%', width: w / 7.68 + '%', height: h / 5.12 + '%' }
}

function layer(name: string, x: number, y: number, w: number, h: number) {
  return <div className={'cityLayer ' + name} style={{
    ...box(x, y, w, h),
    backgroundSize: 76800 / w + '% ' + 51200 / h + '%',
    backgroundPosition: 100 * x / (768 - w) + '% ' + 100 * y / (512 - h) + '%',
  }} />
}

export function glow(x: number, y: number, w: number, h: number, color: string, seconds: number) {
  return <div className="cityGlow" style={{ ...box(x - w / 2, y - h / 2, w, h), color,
    animationDuration: seconds + 's', animationDelay: -(x % 7) + 's' }} />
}

// Interleaved strips move the reflections already in this painting.
// The soft perimeter stops the current at the banks.
export function water(x: number, y: number, w: number, h: number) {
  return <>{layer('cityRipple', x, y, w, h)}{layer('cityRipple cityEbb', x, y, w, h)}</>
}

export function traffic(d: string, color: string, time: number, span = 14) {
  return <svg className="cityTraffic" viewBox="0 0 768 512" preserveAspectRatio="none" style={{ color }}>
    <path d={d} pathLength={100} strokeDasharray={span + ' ' + (100 - span)} style={{ animationDuration: time + 's' }} />
  </svg>
}
