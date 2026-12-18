import type { Layer } from './playAccent.ts'
import { design, frame } from './accentPaths.ts'

// Layer-space coordinates match the physical print. Target (34,-14)
// sits at the bright city cluster. Leave both number tokens clear.
export const kineticTiming = { tag: 770, hit: 960, fatalSpan: .7 } as const
type Mode = 'tag' | 'hit' | 'fatal'
const out = 'cubic-bezier(.14,.8,.24,1)'
const inwards = 'cubic-bezier(.55,.03,.85,.57)'
const layer = (svg: string, frames: Layer['frames']): Layer => ({ art: [], svg, frames })
const at = (x = 34, y = -14, scale = 1, angle = 0) => `translate(${x}%,${y / 1.4}%) rotate(${angle}deg) scale(${scale})`
const target = (scale = 1, angle = 0) => at(34, -14, scale, angle)
const defs = (type: 'radial' | 'linear', id: string, stops: string[], attr = '') =>
  `<${type}Gradient id="${id}" ${attr}>${stops.map((c, i) => '<stop offset="' + i / (stops.length - 1) + '" stop-color="' + c + '"/>').join('')}</${type}Gradient>`
const r = (id: string, ...colors: string[]) => defs('radial', id, colors)
const star = (x: number, y: number, l: number, c: string) =>
  `<path fill="${c}" d="M${x - l} ${y} l${0.9 * l} ${-0.1 * l} ${0.1 * l} ${-0.9 * l} ${0.1 * l} ${0.9 * l} ${0.9 * l} ${0.1 * l} ${-0.9 * l} ${0.1 * l} ${-0.1 * l} ${0.9 * l} ${-0.1 * l} ${-0.9 * l}z"/>`
function scatter(first: number, count: number, ground = false) {
  let path = ''
  for (let i = first; i < first + count; ++i) {
    const x = ((i * 73) % 194) - 97,
      y = ((i * i * 39 + i * 13) % 59) - 56
    if ((y < -50 && x > 29) || (y >= -18 && x >= -49 && x < -25)) continue
    const horizon = -35 + 0.004 * (x - 74) ** 2
    if (ground ? y < horizon + 2 || x < 31 || y > 0 || x > 84 : y >= horizon || y > -6 || Math.abs(x) < 35) continue
    const size = [0.18, 0.32, 0.47][i % 3]
    path += `M${x} ${y}l${size} ${size} ${-size} ${size} ${-size} ${-size}z`
  }
  return path
}
function sky(mode: Mode) {
  const hue = mode === 'tag' ? '#97edff' : '#ffd092'
  return layer(
    `
 <defs>
  ${defs('linear', 'kosmos', ['#041a4000', '#142c5908', '#051532ca', '#000b2482', '#071637eb', '#1a346440', '#06274800'])}
  ${defs('linear', 'atmosphere', ['#68eaff00', '#b1f7ff', '#d7f7ff', '#65dfff', '#527bff00'])}
  ${r('midnight', '#244280bf', '#173471bc', '#143e7838', '#22428200')}
  ${r('cities', '#374874', '#162e63b9', '#131d4300')}
  ${r('sunrise', '#fffffe', '#65f9ffad', '#249dff35', '#2376ff00')}
  ${r('obscure', '#090e24', '#090e24', '#090e24e8', '#05052000')}
  ${defs('linear', 'solar', ['#143f75', '#80c6e4', '#233c75', '#54b4fc', '#070a24'], 'x2=".9" y2=".6"')}
  ${r('cannon', '#fff', '#fff5d9', '#ffac4c83', '#fa632500')}
 </defs>
 <ellipse cx="-56" cy="-33" rx="45" ry="23" fill="url(#midnight)"/>
 <path fill="url(#kosmos)" d="M-100 -43Q-53 -58 -19 -55L28 -56 30 -50Q50 -49 100 -42V-28Q28 -41 -21 2L-25 -2 -25 -17 -48 -19 -52 -5Q-83 -7 -100 -13Z"/>
 <path d="M-21 2Q26 -40 101 -33L101 4H-21Z" fill="url(#cities)"/>
 <ellipse rx="31" ry="9" fill="url(#obscure)" transform="translate(11 -27) rotate(29)"/>
 <path d="${scatter(0, 195)}" fill="#abc9ff"/><path d="${scatter(4, 292, true)}" fill="#ffe3ac"/>
 ${star(-62, -39, 2.2, '#c7ebff')}${star(67, -45, 1.5, '#ffd2a8')}${star(-78, -16, 1.4, '#a3baff')}
 <path d="M-21 2Q26 -40 100 -33" fill="none" stroke="url(#atmosphere)" stroke-width="4" opacity=".34"/>
 <path d="M-21 2Q26 -40 100 -33" fill="none" stroke="url(#atmosphere)" stroke-width=".8"/>
 <ellipse cx="0" cy="0" rx="30" ry="8" transform="translate(48 -31) rotate(-8)" fill="url(#sunrise)"/>
 <path d="M-95 -28Q-75 -29 -26 -36M9 -41Q48 -45 96 -38" fill="none" stroke="#5dcdf9b5" stroke-width=".3" stroke-dasharray="14 1 .6 1 .6 1"/>
 <g transform="translate(-10 -37.8) rotate(-34)">
  <path d="M-5 -3h9v6h-9z" fill="#10192c" stroke="#b5d8fa" stroke-width=".42"/>
  ${[-1, 1]
    .map(
      s => `<g transform="scale(${s} 1)">
    <path fill="url(#solar)" stroke="#a3f7ff" stroke-width=".5" d="M3.8 -3.3L24.6 -3.3 26.2 3.7 4.3 3.7Z"/>
    <path d="M4 -.8H25M4 1.5H25.4M6 -3L7 3M8.5 -3L9.5 3M11 -3L12 3M16 -3L17 3M18.5 -3L19.5 3M21 -3L22 3M23.5 -3L24.5 3" stroke="#dbfcffae" stroke-width=".18"/>
    <path d="M13.5 -3.2L14.5 3.3" stroke="#04152b" stroke-width=".7"/>
    <path d="M-3 0V-4L1 -5" stroke="#b5d8fa" stroke-width=".46" fill="none"/>
   </g>`,
    )
    .join('')}
  <circle r="3" fill="#775d4e" stroke="#e2eff6" stroke-width=".3"/>
  <circle r="1.6" fill="#181c32"/>
 </g>
 <circle cx="-10" cy="-38" r="4" fill="url(#${mode === 'tag' ? 'sunrise' : 'cannon'})"/>
 ${star(-10, -38, 2.4, hue)}
 <path fill="none" stroke="${hue}" stroke-width=".29" stroke-dasharray="1.8 .8" d="M-10 -38L34 -14"/>
 `,
    [frame(0, 0), frame(0.105, 1), frame(0.81, 1), frame(1, 0)],
  )
}
function sight(mode: Mode) {
  const scan = at(67, -19, 1.03, 72),
    wait = at(37, -16, 1.14, 27),
    aim = target(0.85)
  const lock = mode === 'tag' ? 0.38 : 0.2
  return layer(
    `
 <circle r="13" fill="#060e1f87" stroke="#031936be" stroke-width="2"/>
 <g fill="none" stroke="#a1f8ff">
   <circle r="13" stroke-width=".64" stroke-dasharray="10 1 1 1 1 1 4.4 1"/>
   <circle r="9.6" stroke-width=".25"/>
   ${[0, 90, 180, 270].map(a => `<path transform="rotate(${a})" d="M-3 -15H3M0 -15V-7M0 -4V-1.4" stroke-width=".52"/>`).join('')}
 </g><circle r=".65" fill="#fff"/>`,
    [
      frame(0, 0, scan),
      frame(0.06, 0, scan, out),
      frame(lock * 0.77, 0.95, wait, inwards),
      frame(lock, 1, aim),
      frame(mode === 'tag' ? 0.77 : 0.28, mode === 'tag' ? 0.52 : 1, aim),
      frame(mode === 'tag' ? 0.95 : 0.34, 0, aim),
      frame(1, 0, aim),
    ],
  )
}
function locked() {
  const pose = target(),
    hot = target(1.34),
    stamp = target(0.94)
  return layer(
    `
 <defs>${r('targetGlow', '#fff', '#ff7463d1', '#ed241856', '#ff112200')}</defs>
 <circle r="13" fill="url(#targetGlow)"/>
 <g fill="none" stroke-width=".8" stroke="#ffc9ab">
 ${[45, 135, 225, 315].map(a => `<path transform="rotate(${a})" d="M-3 -7L0 -4.5L3 -7" stroke="#ff705e"/>`).join('')}
 <path d="M-8 -4V-8H-4M4 -8H8V-4M-8 4V8H-4M8 4V8H4"/>
 <path stroke="#ffeac8" stroke-width=".5" d="M12 0H40L44 -4H47M-11 0H-38"/>
 <circle cx="47" cy="-4" r="1.4"/>
 </g>
 <path fill="#fff" d="M0 -2L2 0 0 2 -2 0Z"/>`,
    [
      frame(0, 0, hot),
      frame(0.29, 0, hot, inwards),
      frame(0.39, 1, stamp, out),
      frame(0.45, 0.64, pose),
      frame(0.52, 1, pose),
      frame(0.82, 1, pose),
      frame(0.96, 0, pose),
      frame(1, 0, pose),
    ],
  )
}
const impacts = (mode: Mode) => (mode === 'hit' ? [0.326, 0.44, 0.554, 0.716] : [0.303, 0.392, 0.481, 0.613])
function barrage(mode: Mode) {
  const start = at(-10, -38, 0.045, 28.6),
    impact = at(34, -14, 1, 28.6),
    fade = at(34, -14, 0.15, 28.6)
  const s = mode === 'hit' ? 0.069 : 0.055
  return layer(
    `
 <defs>${defs('linear', 'wake', ['#fa481000', '#fb502ec6', '#ffac37', '#ffe997'])}
  ${r('rodHeat', '#fff', '#ffe268ce', '#ff76206c', '#ff220400')}</defs>
 <ellipse rx="30" ry="4" cx="-24" fill="url(#rodHeat)"/>
 <path d="M-50 0L-5 -1 0 0 -5 1Z" fill="url(#wake)"/>
 <path d="M-37 0L-4 -.39 1 0 -4 .39Z M-30 -.7l14 -.5 -1 .39Z M-21 1.8l7 .18 -.6 .42Z" fill="#fff8dc"/>
 <ellipse cx="-2" rx="10" ry="4.8" fill="url(#rodHeat)"/>
 <path fill="#fff" d="M1 0L-2 .93 -13 0 -2 -.93Z"/>
 ${star(-1, 0, 3.1, 'white')}`,
    [
      frame(0, 0, start),
      ...impacts(mode).flatMap(t => [
        frame(t - s, 0, start),
        frame(t - s + 0.007, 1, at(-9, -37.45, 0.1, 28.6), inwards),
        frame(t, 1, impact, out),
        frame(t + s * 0.48, 0, fade),
      ]),
      frame(1, 0, fade),
    ],
  )
}
function shards(n: number, wide: boolean) {
  let path = ''
  for (let i = 0; i < n; i++) {
    const a = i * 2.39996,
      d = 0.31 + (0.69 * ((41 * i) % n)) / n
    const x = Math.cos(a) * (wide ? 64 : 31) * d
    const y = Math.sin(a) * (wide ? (Math.sin(a) > 0 ? 13 : 32) : 11) * d
    const w = y < 0 ? 1.4 : 0.45,
      l = 0.05 + (i % 8) * 0.033
    path += ` M${x} ${y}l${w * 0.27} ${w * 0.39} ${-l * x} ${-l * y}Z`
  }
  return path
}
function strikes(mode: Mode) {
  const d = mode === 'hit' ? 1 : 0.77,
    start = target(0.07)
  const hits = impacts(mode).flatMap((t, i) => {
    const size = [0.91, 0.96, 1, 1.35][i],
      until = i === 3 ? 0.22 : 0.098
    return [
      frame(t - 0.006 * d, 0, start),
      frame(t + 0.012 * d, 1, target(0.36), out),
      frame(t + 0.052 * d, 0.9, target(size * 0.83)),
      frame(t + until * d, 0, target(size)),
    ]
  })
  return layer(
    `
 <defs>${r('fire', '#fff', '#fffac9', '#ffbb4bae', '#ff5b234b', '#ff240900')}</defs>
 <ellipse rx="30" ry="11.5" fill="url(#fire)"/>
 <g fill="none" transform="rotate(-12)" stroke="#ffe59a">
  <ellipse rx="26" ry="6.5" stroke-width="1.6" opacity=".32"/>
  <ellipse rx="26" ry="6.5" stroke-width=".48"/>
  <ellipse rx="17" ry="4" stroke-width=".34"/>
 </g>
 <circle r="10" fill="url(#fire)"/><path fill="#fff1c1" d="${shards(36, false)}"/>
 <path fill="#fff" d="M-28 5L-3 0 -12 -7 -2 -2 -1 -11 1 -2 6 -8 3 -1 30 -6 3 0 1.5 2 -2 3Z"/>`,
    [frame(0, 0, start), ...hits, frame(1, 0, target(1.35))],
  )
}
function catastrophe() {
  return layer(
    `
 <defs>
  ${r('thermal', '#fffff2', '#ffe883', '#ff7316ed', '#e622218a', '#bd081900')}
  ${r('airburst', '#fff', '#fffebad0', '#ff801929', '#ff501a00')}
  ${r('bloom', '#fff', '#fffffc', '#fff88ff4', '#ffac27d3', '#ff280000')}
  <radialGradient id="wave"><stop offset="0" stop-color="#ff230500"/>
   <stop offset=".69" stop-color="#ff511300"/><stop offset=".92" stop-color="#ff9c41b5"/>
   <stop offset=".94" stop-color="#fffcc1"/><stop offset="1" stop-color="#ff932c00"/>
  </radialGradient>
 </defs>
 <ellipse rx="65" ry="25" cy="-7" fill="url(#thermal)"/>
 <g transform="rotate(-9)">
  <ellipse rx="62" ry="11.8" fill="url(#wave)"/>
  <ellipse rx="46" ry="7.2" fill="url(#wave)" opacity=".7"/>
  <path d="M-60 0Q-6 -2.5 60 0Q2 2.8 -60 0M-44 3L30 3 -8 4Z" fill="#fff9cf"/>
 </g>
 <ellipse rx="48" ry="23" cy="-7" fill="url(#airburst)"/>
 <path fill="#fff39f" d="${shards(98, true)}"/>
 <path fill="#fff7cd" d="M0 1L-17 -18 -6 -8 -13 -24 -4 -11 -2 -31 1 -9 5 -23 4 -8 14 -26 9 -9 27 -17 12 -4 30 -6 7 2Z"/>
 <ellipse cy="-7" rx="21" ry="19" fill="url(#bloom)"/>
 <path fill="none" stroke="#fff5b2" stroke-width=".45" d="M-38 -8Q-24 -18 -10 -7M-34 -19Q-27 -23 -19 -16M29 -27Q16 -25 8 -11M47 -20Q38 -21 22 -11"/>
 ${star(-38, -8, 2.8, '#fff')}${star(29, -27, 1.7, '#ffb23c')}${star(47, -20, 2.1, '#ffcf88')}`,
    [
      frame(0, 0, target(0.04)),
      frame(0.613, 0, target(0.04)),
      frame(0.641, 1, target(0.42), out),
      frame(0.748, 1, target(0.9)),
      frame(0.841, 0.83, target(0.96)),
      frame(0.99, 0, target()),
      frame(1, 0, target()),
    ],
  )
}
export const orbitalTag = design(2.04, () => [sky('tag'), sight('tag'), locked()], true)
export const orbitalHit = design(2.04, () => [sky('hit'), sight('hit'), barrage('hit'), strikes('hit')], true)
export const orbitalFatal = design(
  2.04,
  () => [sky('fatal'), sight('fatal'), barrage('fatal'), strikes('fatal'), catastrophe()],
  true,
)
