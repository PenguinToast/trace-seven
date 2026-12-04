import { Trolley, Earring } from '../art/StoryProps.tsx'
import { Sky, glass, lightShaft } from '../art/Weather.tsx'
import { puddle } from '../art/Reflections.tsx'
import { memo } from 'react'
import { illustrations } from '../../story/index.ts'
import { lamp, passing, patch, rain } from '../art/atmosphere.tsx'
import * as styles from '../art/atmosphere.module.css'

// Moving traces run in a small, stationary, feathered aperture. Tile the
// signal twice and move by exactly one period for a continuous loop.
const voice =
  'M0 28l2 -1 2 2 2 -1 2 0 1 -4 1.5 9 2 -14 1.5 18 2 -12 1 5 2 -3 1 2' +
  'L25 28l2 -1 1 3 2 -6 2 6 2 -3 1 4 2 -7 1 11 2 -17 1.5 23 2 -32 1.5 35 2 -41 1 49 2 -38 2 22 2 -14 1 10 2 -7 1 4 1 -2' +
  'L65 28l1 -1 1 2 2 -3 1 4 2 -5 2 4 3 -1 2 0 1 -3 1 5 2 -4 1 2 3 0 2 1 2 -3 2 5 1 -6 2 13 1 -18 2 20 1.5 -29 2 34 1.5 -22 2 10 2 -9 1 6 2 -4 2 2L120 28'
const pulse =
  'M0 28h6l2 -3 2 3h4l2 4 2 -22 2 35 2 -17h5q4 -11 8 0h11l2 -3 2 3h4l2 4 2 -22 2 35 2 -17h5q4 -11 8 0h11l2 -3 2 3h4l2 4 2 -22 2 35 2 -17h5q4 -11 8 0h5'

function scope(
  x: number,
  y: number,
  w: number,
  h: number,
  type: 'voice' | 'pulse' | 'ice',
  tilt = 0,
  phase = 0,
) {
  const d = type === 'pulse' ? pulse : voice
  return (
    <div
      className={styles.celScope} data-signal={type}
      style={{ ...patch(x, y, w, h), transform: 'rotate(' + tilt + 'deg)' }}
    >
      <div className={styles.celSweep} style={{ animationDelay: phase + 's' }}>
        <svg viewBox="0 0 240 56" preserveAspectRatio="none" fill="none" strokeLinejoin="round">
          {[0, 120].map((x) => (
            <g key={x} transform={'translate(' + x + ')'}>
              <path d={d} stroke="currentColor" strokeWidth={6} opacity=".12" />
              <path d={d} stroke="currentColor" strokeWidth={2.6} opacity=".5" />
              <path d={d} stroke="#b7ffff" strokeWidth={1} />
            </g>
          ))}
        </svg>
      </div>
    </div>
  )
}

function steam(x: number, y: number, delay: number) {
  return (
    <div className={styles.celSteam} style={{ ...patch(x - 11, y - 40, 22, 40), animationDelay: delay + 's' }}>
      <svg viewBox="0 0 22 40" preserveAspectRatio="none" fill="#fffad9">
        <path d="M11 40 C17 28 0 28 6 19 S24 14 17 1 C27 13 10 17 8 21 C5 28 17 30 11 40 Z" />
      </svg>
    </div>
  )
}

function details(art: number) {
  switch (art) {
    case illustrations.radio:
      return (
        <>
          {glass(496, 0, 334, 156)}
          {steam(568, 379, -1)}
          {scope(572, 211, 66, 49, 'voice', -5)}
          {lamp(605, 53, 106, 116, 'storm', 13, -2)}
          {passing(564, 169, 45, -10, 4, -2)}
        </>
      )
    case illustrations.desk:
      return (
        <>
          {glass(25, 50, 320, 158)}
          {puddle(157, 352, 144, 79)}
          {lamp(122, 49, 65, 78, 'red', 4)}
          {lamp(815, 75, 66, 89, 'red', 4)}
          {lamp(149, 125, 90, 125, 'storm', 13, -3)}
          {passing(214, 246, 82, -14, 6, -2)}
          {passing(298, 239, -78, 11, 5, -4)}
          {lamp(216, 310, 48, 44, 'blue', 5.1)}
        </>
      )
    case illustrations.roof:
      return (
        <>
          <Sky place="roof" />
          {rain(0, 37, 313, 180, 0.98, -7)}
          {rain(325, 112, 352, 160, 0.81, -7)}
          {rain(152, 181, 336, 144, 0.69, -7)}
          {lamp(184, 38, 229, 160, 'storm', 11, -1)}
          {puddle(528, 357, 162, 109, true)}
          {puddle(779, 366, 53, 101, true)}
          {lamp(810, 31, 63, 64, 'red', 3.4)}
          {lamp(808, 268, 42, 36, 'red', 4.7)}
          {passing(196, 292, 92, 24, 5, -3)}
          {passing(288, 313, -90, -24, 6, -2)}
        </>
      )
    case illustrations.windows:
      return (
        <>
          {lightShaft(390, 110, 152, 131)}
          {scope(143, 146, 135, 82, 'ice')}
          {scope(565, 146, 115, 82, 'ice', 0, -1.35)}
          {lamp(503, 179, 110, 67, 'amber', 5)}
          {lamp(316, 46, 62, 38, 'amber', 8, -4)}
          {lamp(97, 134, 77, 56, 'amber', 6.5)}
          {lamp(712, 273, 72, 66, 'amber', 8, -3)}
        </>
      )
    case illustrations.clinic:
      return (
        <>
          {glass(168, 0, 174, 178)}
          {scope(747, 246, 44, 21, 'pulse', -3)}
          {lamp(275, 39, 97, 91, 'storm', 18, -2)}
          {lamp(670, 214, 42, 63, 'blue', 4.5)}
        </>
      )
    case illustrations.storm:
      return (
        <>
          {rain(622, 40, 255, 190, 0.57, -9)}
          {rain(130, 59, 203, 127, 0.52, 4)}
          {rain(287, 125, 301, 192, 0.63, 6)}
          {rain(578, 211, 231, 185, 0.78, 4)}
          {lamp(730, 69, 255, 187, 'storm', 9.3)}
          {lamp(511, 233, 55, 43, 'red', 2, -1)}
          {lamp(531, 233, 52, 43, 'red', 2)}
          {puddle(496, 304, 50, 162, true)}
          {puddle(637, 412, 94, 54, true)}
          {lamp(533, 380, 36, 118, 'red', 2)}
        </>
      )
    case illustrations.bench:
      return (
        <>
          {lightShaft(284, 0, 234, 209)}
          {puddle(420, 404, 124, 66)}
          {scope(394, 209, 132, 61, 'voice')}
          {lamp(432, 161, 96, 44, 'blue', 3)}
          {lamp(580, 273, 52, 35, 'red', 4.9, -2)}
        </>
      )
    case illustrations.stop:
      return (
        <>
          <Trolley />
          {lightShaft(121, 40, 234, 250)}
          {puddle(157, 321, 72, 44)}
          {steam(353, 252, 0)}
          {steam(433, 253, -2)}
          {lamp(301, 96, 178, 152, 'amber', 8)}
        </>
      )
    case illustrations.poster:
      return (
        <>
          {lightShaft(242, -40, 146, 233)}
          {passing(441, 276, 55, -13, 5.7, -2)}
          {lamp(360, 126, 89, 143, 'amber', 7)}
          {lamp(477, 78, 128, 115, 'amber', 6.6, -2)}
        </>
      )
    case illustrations.blink:
      return <>{lightShaft(0, 35, 286, 308)}{lamp(731, 207, 75, 51, 'amber', 7.2)}</>
    case illustrations.beads:
      return <><Earring />{lightShaft(330, -32, 245, 184)}{lamp(576, 413, 31, 25, 'red', 3.8)}</>
    case illustrations.link:
      return (
        <>
          <Sky place="link" />
          {glass(63, 42, 235, 193)}
          {scope(51, 284, 72, 44, 'voice', 5)}
          {lamp(157, 78, 139, 122, 'storm', 11, -1)}
          {lamp(697, 155, 60, 25, 'blue', 2.4)}
          {lamp(704, 93, 54, 37, 'amber', 4.9)}
        </>
      )
    case illustrations.live:
      return (
        <>
          {glass(589, 223, 141, 65)}
          {lightShaft(438, 0, 326, 259)}
          {puddle(610, 390, 113, 79)}
          {lamp(592, 338, 71, 53, 'red', 6.5)}
          {lamp(524, 271, 35, 30, 'red', 6.5, -1)}
        </>
      )
    case illustrations.handover:
      return (
        <>
          {glass(32, -12, 192, 103)}
          {glass(448, -30, 221, 111)}
          {steam(676, 98, -2.1)}
          {lamp(113, 46, 109, 69, 'red', 3)}
          {lamp(402, 29, 125, 72, 'blue', 3, -1.5)}
          {lamp(572, 51, 108, 85, 'red', 3, -0.35)}
          {lamp(488, 251, 29, 21, 'amber', 4.1)}
        </>
      )
  }
}

export const Atmosphere = memo(function Atmosphere({ art }: { art: number }) {
  const scene = details(art)
  return scene ? (
    <div aria-hidden="true" className={styles.atmosphere}>
      {scene}
    </div>
  ) : null
})
