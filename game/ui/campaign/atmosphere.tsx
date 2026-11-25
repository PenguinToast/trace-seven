import { memo, type CSSProperties } from 'react'
import { illustrations } from '../../story/index.ts'
import './atmosphere.css'

// Plot on the paintings at half resolution. These local patches track the crop
// of the parent cel, and don't need per-frame canvas or full-screen blending.
function patch(x: number, y: number, w: number, h: number): CSSProperties {
  return { left: x / 8.36 + '%', top: y / 4.7 + '%', width: w / 8.36 + '%', height: h / 4.7 + '%' }
}

function lamp(
  x: number,
  y: number,
  w: number,
  h: number,
  light: 'red' | 'amber' | 'blue' | 'storm',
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
      className={'celScope ' + type}
      style={{ ...patch(x, y, w, h), transform: 'rotate(' + tilt + 'deg)' }}
    >
      <div className="celSweep" style={{ animationDelay: phase + 's' }}>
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

// Two copies of one pen stroke field slide behind the crop. Offset repeat
// lengths and speeds by location to keep a sense of depth.
const drops = Array.from(
  { length: 63 },
  (_, i) => `M${(i * 127) % 220} ${(i * i * 13) % 120}v${9 + (i % 16)}`,
).join('')
function rain(x: number, y: number, w: number, h: number, seconds: number, angle: number) {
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

function passing(x: number, y: number, dx: number, dy: number, seconds: number, delay: number) {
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

function steam(x: number, y: number, delay: number) {
  return (
    <div className="celSteam" style={{ ...patch(x - 11, y - 40, 22, 40), animationDelay: delay + 's' }}>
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
          {scope(572, 211, 66, 49, 'voice', -5)}
          {lamp(605, 53, 106, 116, 'storm', 13, -2)}
          {passing(564, 169, 45, -10, 4, -2)}
        </>
      )
    case illustrations.desk:
      return (
        <>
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
          {rain(0, 37, 313, 180, 0.98, -7)}
          {rain(325, 112, 352, 160, 0.81, -7)}
          {rain(152, 181, 336, 144, 0.69, -7)}
          {lamp(184, 38, 229, 160, 'storm', 11, -1)}
          {lamp(810, 31, 63, 64, 'red', 3.4)}
          {lamp(808, 268, 42, 36, 'red', 4.7)}
          {passing(196, 292, 92, 24, 5, -3)}
          {passing(288, 313, -90, -24, 6, -2)}
        </>
      )
    case illustrations.windows:
      return (
        <>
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
          {lamp(533, 343, 36, 120, 'red', 2)}
        </>
      )
    case illustrations.bench:
      return (
        <>
          {scope(394, 209, 132, 61, 'voice')}
          {lamp(432, 161, 96, 44, 'blue', 3)}
          {lamp(580, 273, 52, 35, 'red', 4.9, -2)}
        </>
      )
    case illustrations.stop:
      return (
        <>
          {steam(353, 252, 0)}
          {steam(433, 253, -2)}
          {lamp(301, 96, 178, 152, 'amber', 8)}
        </>
      )
    case illustrations.poster:
      return (
        <>
          {lamp(360, 126, 89, 143, 'amber', 7)}
          {lamp(477, 78, 128, 115, 'amber', 6.6, -2)}
        </>
      )
    case illustrations.link:
      return (
        <>
          {scope(51, 284, 72, 44, 'voice', 5)}
          {lamp(157, 78, 139, 122, 'storm', 11, -1)}
          {lamp(697, 155, 60, 25, 'blue', 2.4)}
          {lamp(704, 93, 54, 37, 'amber', 4.9)}
        </>
      )
    case illustrations.live:
      return (
        <>
          {lamp(592, 338, 71, 53, 'red', 6.5)}
          {lamp(524, 271, 35, 30, 'red', 6.5, -1)}
        </>
      )
    case illustrations.handover:
      return (
        <>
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
    <div aria-hidden="true" className="atmosphere">
      {scene}
    </div>
  ) : null
})
