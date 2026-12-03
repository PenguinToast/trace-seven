import { districtArt } from './painting.ts'
import * as styles from './cityScene.module.css'
export { water } from './Reflections.tsx'

export const { box } = districtArt

export function glow(x: number, y: number, w: number, h: number, color: string, seconds: number) {
  return <div className={styles.cityGlow} style={{ ...box(x - w / 2, y - h / 2, w, h), color,
    animationDuration: seconds + 's', animationDelay: -(x % 7) + 's' }} />
}

export function traffic(d: string, color: string, time: number, span = 14) {
  return <svg className={styles.cityTraffic} viewBox={districtArt.viewBox} preserveAspectRatio="none" style={{ color }}>
    <path d={d} pathLength={100} strokeDasharray={span + ' ' + (100 - span)} style={{ animationDuration: time + 's' }} />
  </svg>
}
