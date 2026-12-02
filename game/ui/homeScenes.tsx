import { memo, type ReactNode } from 'react'
import { lamp, passing, patch, rain } from './art/atmosphere.tsx'
import type { HomeMode } from './homeActivity.ts'
import './homeDetails.css'

export type HomeScene = HomeMode | 'welcome'
const art = { practice: 'skirmish', lobby: 'multiplayer', heist: 'heist', camp: 'campaign', puzzles: 'puzzles', welcome: 'welcome' }
export const tile = (mode: HomeMode) => '/home-art/' + art[mode] + '-tile.webp'
export const painting = (mode: HomeScene) => mode === 'camp' ? '/cel-cover.webp' : '/home-art/' + art[mode] + '.webp'

// Trace highlights on the original 1672 × 940 illustration. Keep each
// animated region small and aligned with the painting at every crop.
function Detail({ region, effect, children }: {
  region: [number, number, number, number]
  effect: string
  children: ReactNode
}) {
  const [x, y, width, height] = region
  return <div className={'homeDetail ' + effect} style={patch(x / 2, y / 2, width / 2, height / 2)}>
    <svg viewBox={region.join(' ')} fill="none" strokeLinecap="round" strokeLinejoin="round">{children}</svg>
  </div>
}

// These lights ride on the nearest character, in the same coordinates.
export function homeAccessory(mode: HomeScene) {
  if (mode === 'lobby') return <g className="homeImplant" transform="translate(1411 219) rotate(-32)">
    {[0, 13, 26].map(x => <rect key={x} x={x - 4} y="-4" width="8" height="8" rx="1" />)}
  </g>
  if (mode === 'heist') return <g className="homeDetail homeReceiver" fill="none" strokeLinecap="round">
    <path pathLength="100" d="M1517 269 L1521 251 M1525 246 L1547 225" />
  </g>
}

function details(mode: HomeScene) {
  switch (mode) {
    case 'welcome':
      return <>
        {lamp(255, 195, 144, 105, 'amber', 9, -2)}
        {passing(441, 190, 0, -184, 11, -3)}
        <Detail region={[510, 500, 300, 130]} effect="homeMonorail">
          <path pathLength="100" d="M666 600 C845 572 810 558 604 546 S667 514 777 512" />
        </Detail>
        {lamp(435, 212, 39, 28, 'amber', 5.8)}
      </>
    case 'practice':
      return <>
        {rain(317, -35, 300, 207, .96, -9)}
        {rain(524, 281, 231, 229, .82, -9)}
        <Detail region={[1440, 77, 230, 420]} effect="homeArc">
          <path pathLength="100" d="M1660 104 L1614 114 1586 137 1567 146 1542 148 1518 173 1494 193 1500 226 1501 280 1485 306 1465 326 1455 363 1473 378 1495 403 1527 420 1519 445 1500 470" />
        </Detail>
        {lamp(655, 108, 71, 53, 'blue', 4.9, -.8)}
        {lamp(748, 97, 70, 64, 'blue', 4.9, -1.3)}
      </>
    case 'lobby':
      return <>
        {rain(473, -20, 143, 151, 1.25, -2)}
        {lamp(537, 137, 83, 100, 'rose', 6.2, -1)}
        {passing(539, 99, 54, -23, 6.4, -3)}
        {lamp(572, 208, 94, 25, 'rose', 4.3, -2)}
      </>
    case 'heist':
      return <>
        {rain(218, -30, 366, 323, .8, -11)}
        {rain(527, 213, 350, 278, .62, -11)}
        {passing(287, 156, 104, 34, 5.5, -1.8)}
        {lamp(518, 189, 64, 85, 'mint', 4.8)}
        <Detail region={[999, 323, 76, 113]} effect="homeChip">
          <path d="M1018 405 L1051 407" />
        </Detail>
      </>
    case 'camp':
      return <>
        {rain(32, 16, 319, 360, .89, -10)}
        {rain(494, 2, 161, 302, .77, -10)}
        {lamp(84, 148, 218, 170, 'storm', 12, -2)}
        {lamp(569, 28, 31, 31, 'red', 4.1, -1)}
        {lamp(582, 8, 24, 24, 'red', 4.1)}
        <Detail region={[1134, 460, 148, 140]} effect="homeWindows">
          <path d="M1194 482 h3 m17 0 h14 M1173 528 h10 M1231 565 h9" />
          <path d="M1153 501 h1 m23 0 h5 M1215 512 h3 m6 0 h14 M1267 552 h7" />
        </Detail>
        {passing(121, 332, 88, 22, 5.5, -3)}
        {lamp(393, 389, 56, 33, 'red', 4.6)}
      </>
    case 'puzzles':
      return <>
        <Detail region={[600, 0, 660, 680]} effect="homePuzzle">
          <path pathLength="100" d="M783 605 L892 633 881 504 978 522 971 410 780 376 769 263 815 230 719 213 811 152 961 179 1012 137 968 130 1027 88" />
          <path pathLength="100" d="M1238 418 L1170 483 1174 528 1121 582 1115 423 1162 379 1159 294 1126 286" />
        </Detail>
        {lamp(560, 135, 70, 101, 'amber', 5.3)}
        {lamp(550, 418, 249, 52, 'amber', 5.3, -.35)}
      </>
  }
}

export const HomeAtmosphere = memo(function HomeAtmosphere({ mode }: { mode: HomeScene }) {
  return <div className="atmosphere">{details(mode)}</div>
})
