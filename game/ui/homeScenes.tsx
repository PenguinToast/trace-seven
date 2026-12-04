import { memo, type ReactNode } from 'react'
import { Monorail } from './art/Monorail.tsx'
import { LightTrail } from './art/LightTrail.tsx'
import { Sky, glass } from './art/Weather.tsx'
import { puddle } from './art/Reflections.tsx'
import { Projection } from './art/Projection.tsx'
import { lamp, passing, patch, rain } from './art/atmosphere.tsx'
import type { HomeScene } from './art/sources.ts'
import * as styles from './homeDetails.module.css'
import * as scene from './art/atmosphere.module.css'

// Trace highlights on the original 1672 × 940 illustration. Keep each
// animated region small and aligned with the painting at every crop.
function Detail({ region, effect, children }: {
  region: [number, number, number, number]
  effect: string
  children: ReactNode
}) {
  const [x, y, width, height] = region
  return <div className={styles.homeDetail + ' ' + effect} style={patch(x / 2, y / 2, width / 2, height / 2)}>
    <svg viewBox={region.join(' ')} fill="none" strokeLinecap="round" strokeLinejoin="round">{children}</svg>
  </div>
}

// These lights ride on the nearest character, in the same coordinates.
export function homeAccessory(mode: HomeScene) {
  if (mode === 'lobby') return <g className={styles.homeImplant} transform="translate(1411 219) rotate(-32)">
    {[0, 13, 26].map(x => <rect key={x} x={x - 4} y="-4" width="8" height="8" rx="1" />)}
  </g>
  if (mode === 'heist') return <LightTrail className={styles.homeReceiver} sections={6}>
    <g stroke="#dcffed" strokeWidth="5" strokeLinecap="round">
      <path pathLength="100" d="M1517 269 L1521 251" />
      <path pathLength="100" d="M1525 246 L1547 225" />
    </g>
  </LightTrail>
}

function details(mode: HomeScene) {
  switch (mode) {
    case 'welcome':
      return <>
        <Sky place="welcome" />
        {lamp(255, 195, 144, 105, 'amber', 9, -2)}
        {passing(441, 190, 0, -184, 11, -3)}
        <Monorail />
        {lamp(435, 212, 39, 28, 'amber', 5.8)}
      </>
    case 'practice':
      return <>
        {rain(317, -35, 300, 207, .96, -9)}
        {rain(524, 281, 231, 229, .82, -9)}
        <Projection screen="ice" />
        {lamp(655, 108, 71, 53, 'blue', 4.9, -.8)}
        {lamp(748, 97, 70, 64, 'blue', 4.9, -1.3)}
      </>
    case 'lobby':
      return <>
        {glass(478, 0, 139, 128)}
        {rain(473, -20, 143, 151, 1.25, -2)}
        {lamp(537, 137, 83, 100, 'rose', 6.2, -1)}
        {passing(539, 99, 54, -23, 6.4, -3)}
        {lamp(572, 208, 94, 25, 'rose', 4.3, -2)}
      </>
    case 'heist':
      return <>
        <Sky place="heist" />
        {rain(218, -30, 366, 323, .8, -11)}
        {rain(527, 213, 350, 278, .62, -11)}
        {puddle(267, 368, 146, 79, true)}
        {lamp(518, 189, 64, 85, 'mint', 4.8)}
        <Detail region={[999, 323, 76, 113]} effect={styles.homeChip}>
          <path d="M1018 405 L1051 407" />
        </Detail>
      </>
    case 'puzzles':
      return <>{glass(0, 0, 268, 206)}{rain(-25, -13, 311, 214, 1.1, -2)}</>
    case 'camp':
      return <>
        <Sky place="camp" />
        {rain(32, 16, 319, 360, .89, -10)}
        {rain(494, 2, 161, 302, .77, -10)}
        {lamp(84, 148, 218, 170, 'storm', 12, -2)}
        {lamp(569, 28, 31, 31, 'red', 4.1, -1)}
        {lamp(582, 8, 24, 24, 'red', 4.1)}
        <Detail region={[1134, 460, 148, 140]} effect={styles.homeWindows}>
          <path d="M1194 482 h3 m17 0 h14 M1173 528 h10 M1231 565 h9" />
          <path d="M1153 501 h1 m23 0 h5 M1215 512 h3 m6 0 h14 M1267 552 h7" />
        </Detail>
        {puddle(100, 357, 96, 72, true)}
        {lamp(393, 389, 56, 33, 'red', 4.6)}
      </>
  }
}

export const HomeAtmosphere = memo(function HomeAtmosphere({ mode }: { mode: HomeScene }) {
  return <div className={scene.atmosphere}>{details(mode)}</div>
})
