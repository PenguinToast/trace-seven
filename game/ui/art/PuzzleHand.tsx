import { Fragment, useId, type ReactNode } from 'react'
import { painting } from './painting.ts'
import { LightTrail } from './LightTrail.tsx'
import { behind, homeArt } from './sources.ts'
import { PuzzleKey, PuzzleSocket } from './PuzzleKey.tsx'
import * as styles from './puzzleHand.module.css'

// All measurements are in the original 1672 × 941 painting. The fingers
// guide the key up to the socket, then open for the final turn.
const scene = painting(1672, 940)
type Bounds = readonly [x: number, y: number, width: number, height: number]

// Keep paths in painting coordinates. Only the small, already painted
// rectangle moves on the compositor, never a group inside the SVG.
function Piece({ bounds, motion, pivot, children }: {
  bounds: Bounds
  motion?: string
  pivot?: [number, number]
  children: ReactNode
}) {
  const [x, y, w, h] = bounds
  const transformOrigin = pivot && (pivot[0] - x) * 100 / w + '% ' + (pivot[1] - y) * 100 / h + '%'
  return <div className={motion} style={{ ...scene.box(x, y, w, h), transformOrigin }}>
    <svg viewBox={bounds.join(' ')} preserveAspectRatio="none">{children}</svg>
  </div>
}

const box = `M596 239L604 230 906 45Q911 43 920 45L1229 103Q1235 104 1236 112
  L1244 394 1250 527 1065 749 1054 749 657 646Z`
const index = `M1510 133Q1483 154 1434 151L1415 161Q1370 195 1326 190
  Q1282 186 1292 154L1355 101 1404 72 1412 72 1490 39 1514 70Z`
const thumb = `M1511 375L1490 472Q1463 461 1416 439L1370 417 1299 366
  Q1252 338 1266 301Q1283 259 1366 286L1430 321 1458 344Z`
const palm = `M1470 58L1497 32Q1517 22 1530 31L1543 34 1651 95
  1691 107Q1707 108 1717 127L1784 225Q1859 322 1938 326V553
  Q1829 525 1740 577Q1660 617 1598 582Q1558 561 1518 504
  L1490 476 1438 448 1420 321 1450 211Q1457 180 1480 177L1546 164 1517 142 1482 132Z`

// These are separate, interlocking pieces. Under each slider is a stepped
// brass well. The lit edge stays behind as the piece moves along its rail.
const plates = [
  [styles.bolt, [892, 278, 170, 228], 'M896 282L1048 309 1055 495 1008 489 1003 374 899 357Z'],
  [styles.cap, [851, 210, 214, 80], 'M855 263L915 214 1057 240 1020 278 922 261 903 278 856 269Z'],
  [styles.catchPlate, [748, 444, 121, 178], 'M752 533L791 541 783 448 845 458 861 605 854 610 758 585Z'],
  [styles.tumbler, [648, 329, 70, 174], 'M652 337L660 333 693 340 710 470 707 491 669 485Z'],
] as const

// The short path runs under the key, then light crosses the lid and
// comes down the front. Keep the crest inside the luminous channel.
const channels = [
  'M1025 89L967 128 1011 136 962 176 810 152 719 214 814 233 770 265 781 376 971 411 979 524 882 505 893 632 781 605',
  'M1121 289L1159 292 1163 379 1116 423 1122 582 1174 527 1172 483 1240 415',
]

const reflection = [570, 730, 1020, 252] as const

export function PuzzleHand() {
  const id = useId()
  const ref = (name: string) => 'url(#' + id + name + ')'
  const cut = (part: string, d: string, picture = 'boxArt') => <>
    <clipPath id={id + part}><path d={d} /></clipPath>
    <use href={'#' + id + picture} clipPath={ref(part)} />
  </>
  return <div className={styles.puzzleHand} aria-hidden="true">
    <svg viewBox={scene.viewBox} preserveAspectRatio="none">
      <defs>
        <image id={id + 'boxArt'} href={homeArt.puzzles.painting} width="1672" height="941" />
        <image id={id + 'hand'} href={behind.pincer} x="1178" width="760" height="680" />
        <radialGradient id={id + 'light'}>
          <stop stopColor="#fffcc2" /><stop offset=".23" stopColor="#ffca4c" stopOpacity=".8" />
          <stop offset=".56" stopColor="#ff8e15" stopOpacity=".34" /><stop offset="1" stopColor="#ff6b08" stopOpacity="0" />
        </radialGradient>
        <linearGradient id={id + 'well'} x2=".18" y2="1">
          <stop stopColor="#170d09" /><stop offset=".12" stopColor="#7d3607" />
          <stop offset=".25" stopColor="#ffb522" /><stop offset=".72" stopColor="#ffda55" />
          <stop offset="1" stopColor="#b64600" />
        </linearGradient>
      </defs>
      <image href={behind.workbench} width="1672" height="940" preserveAspectRatio="none" />
    </svg>
    <div className={styles.grain} style={scene.box(...reflection)}>
      <div className={styles.level}>
        <div className={styles.reflection} style={scene.sample(...reflection)} />
      </div>
    </div>
    <Piece bounds={[700, 740, 730, 194]} motion={styles.pool}>
      <ellipse cx="1065" cy="837" rx="356" ry="77" fill={ref('light')} transform="rotate(-6 1065 837)" />
    </Piece>
    <div className={styles.float}>
      <Piece bounds={[590, 40, 666, 714]}>
        {cut('box', box)}
        {/* Continue the bevel where the loose key originally crossed the case. */}
        <path d="M1199 228L1217 216 1219 288 1200 305Z" fill="#6e3007" stroke="#2a1404" strokeWidth="2" />
        <path d="M1219 211L1237 197 1240 282 1220 298Z" fill="#421e08" stroke="#140d07" strokeWidth="2" />
        <path d="M1200 231L1215 219 1217 285M1222 291L1238 278" fill="none" stroke="#dd7713" strokeWidth="2" />
      </Piece>
      <Piece bounds={[700, 70, 560, 580]}>
        <g strokeLinejoin="round" strokeLinecap="round">
          {channels.map((d, i) => <LightTrail key={d} className={i === 0 ? styles.maze : styles.charge} sections={i === 0 ? 16 : 8}>
            <path d={d} pathLength="100" stroke="#ffb016" strokeWidth={i === 0 ? 30 : 22} opacity=".36" />
            <path d={d} pathLength="100" stroke="#ffed80" strokeWidth={i === 0 ? 18 : 11} />
            <path d={d} pathLength="100" stroke="#fffedf" strokeWidth={i === 0 ? 5 : 3} />
          </LightTrail>)}
        </g>
      </Piece>
      {plates.map(([motion, bounds, d], i) => <Fragment key={motion}>
        <Piece bounds={bounds}>
          <path d={d} fill={ref('well')} stroke="#251407" strokeWidth="3" />
        </Piece>
        <Piece bounds={bounds} motion={motion}>
          <path d={d} transform="translate(2 7)" fill="#381906" stroke="#1a1007" strokeWidth="3" />
          {cut('plate' + i, d)}
        </Piece>
      </Fragment>)}
      <Piece bounds={[975, 108, 318, 290]} motion={styles.socket}>
        <ellipse cx="1134" cy="253" rx="159" ry="145" fill={ref('light')} />
      </Piece>
      <Piece bounds={[1030, 157, 154, 185]}><PuzzleSocket art={'#' + id + 'boxArt'} /></Piece>
      <div className={styles.insert}>
        <Piece bounds={[1198, 170, 136, 122]} motion={styles.turn} pivot={[1295, 285]}>
          <PuzzleKey art={'#' + id + 'boxArt'} />
        </Piece>
        <div className={styles.withdraw}>
          <Piece bounds={[1416, 20, 526, 600]}>{cut('palm', palm, 'hand')}</Piece>
          <Piece bounds={[1280, 36, 238, 164]} motion={styles.index} pivot={[1496, 94]}>
            {cut('finger', index, 'hand')}
          </Piece>
          <Piece bounds={[1248, 256, 266, 220]} motion={styles.thumb} pivot={[1456, 394]}>
            {cut('thumb', thumb, 'hand')}
          </Piece>
          <Piece bounds={[1132, 99, 298, 290]} motion={styles.bounce}>
            <ellipse cx="1281" cy="244" rx="149" ry="145" fill={ref('light')} />
          </Piece>
        </div>
      </div>
      {/* The tooth goes inside the socket, behind its front lip. */}
      <Piece bounds={[1074, 244, 42, 122]}>{cut('lip', 'M1080 247L1107 251 1112 331 1077 362Z')}</Piece>
    </div>
  </div>
}
