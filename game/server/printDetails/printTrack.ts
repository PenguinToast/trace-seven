import type { Card } from '../../catalog.ts'
import { runnerRegistration } from './runnerRegistration.ts'
import { corpRegistration } from './corpRegistration.ts'

// The middle socket anchors the five lights. Vertical tracks fill from
// bottom to top. The printed influence value belongs to the design, never
// to a donor frame. No track and a track of five empty sockets differ.
function trackPosition(c: Card, code: string) {
  if (code === '23100') return { x: 284.1, y: 366.8, step: 16.1 }
  if (code === '23101') return { x: 281.5, y: 352.7, step: 12.56 }
  if (c.side === 'runner') {
    const { x, y, sx, sy } = runnerRegistration(c, code)
    return { x: x + sx * 285.76, y: y + sy * 338.7, step: sy * 16.4 }
  }
  const { x, y, sx, sy } = corpRegistration(code)
  return c.type === 'ice'
    ? { x: x + sx * 283, y: y + sy * 333.64, step: sy * 16.14 }
    : { x: x + sx * 82.05, y: y + sy * 397.88, step: sx * 16.24 }
}

const light = '<radialGradient id="pipOn" fx=".74" fy=".29">' +
  '<stop stop-color="#fff"/><stop offset=".17" stop-color="#dbf3ff"/>' +
  '<stop offset=".57" stop-color="#9acbed"/><stop offset=".85" stop-color="#456b9e"/>' +
  '<stop offset="1" stop-color="#293758"/></radialGradient>'
const hole = '<radialGradient id="pipOff" fx=".36" fy=".63">' +
  '<stop stop-color="#0f1117"/><stop offset=".29" stop-color="#14181f"/>' +
  '<stop offset=".43" stop-color="#525969"/><stop offset="1" stop-color="#272b33"/></radialGradient>'
const ring = '<linearGradient id="pipMetal" x2=".86" y2=".5">' +
  '<stop stop-color="#14131d"/><stop offset=".6" stop-color="#484755"/>' +
  '<stop offset="1" stop-color="#c7c6c6"/></linearGradient>'

function lamp(on: boolean, ice: boolean) {
  const socket = ice && !on ? '#373842' : '#070915'
  const outer = ice ? '#cccbd3' : 'url(#pipMetal)'
  return '<g id="' + (on ? 'lit' : 'dark') + '">' +
    '<circle r="4.5" fill="' + socket + '" stroke="' + outer + '" stroke-width=".65"/>' +
    '<circle r="' + (on ? '3.35' : '2.45') + '" fill="url(#pip' + (on ? 'On' : 'Off') + ')"' +
    (ice && !on ? ' stroke="#bdbac1" stroke-width=".4"' : '') + '/></g>'
}

// Shared strips of anodized metal. Stops follow the printed highlights.
// The lightly translucent fills carry some of the print texture through.
const shades: Record<string, string> = {
  anarch: 'a3766e 802c33 d0c2b8', criminal: '707d94 36404d c7d1da',
  shaper: '797e80 474038 d7d7c9', neutral_runner: '898b91 666462 d8d7d6',
  adam: '767767 413925 cbc89d', sunny_lebeau: '736681 301333 c6bbc5',
  apex: '94979e a3a1a9 d7d7d8',
  haas_bioroid: '635b72 463e54 695e70', jinteki: '683739 561b1a 71302c',
  nbn: '655248 4e381d 69522f', weyland_consortium: '424640 21211f 35352e',
  neutral_corp: '6c6c6c 414141 686765',
}
function metal(faction: string) {
  const [start, shadow, end] = shades[faction].split(' ')
  return '<linearGradient id="trackAlloy"><stop stop-color="#' + start +
    '"/><stop offset=".39" stop-color="#' + shadow + '"/><stop offset="1" stop-color="#' + end + '"/></linearGradient>'
}
function edge(d: string, color: string, width: number, opacity = 1) {
  return `<path fill="none" stroke="${color}" stroke-width="${width}" opacity="${opacity}" d="${d}"/>`
}
const wire = 'M-42 16V8H-34L-32 0H-16L-10 7.6H8M0 0H16V7.6H32V0M8 0V16M32 7.6V16'
const runner =
  '<path fill="#1a1722" fill-opacity=".74" d="M-16 6H35V10.5H-13Z"/>' +
  '<path fill="url(#trackAlloy)" fill-opacity=".82" stroke="#24212a" stroke-width=".65" d="M-32-7H32a7.3 7.3 0 0 1 0 14.6H-32a7.3 7.3 0 0 1 0-14.6Z"/>' +
  edge('M-39.3.3A7.3 7.3 0 0 1-32-7.5H32A7.6 7.6 0 0 1 39.6 0', '#fff', .46, .72) +
  edge('M-39 .3A7 7 0 0 0-32 7.2H32A6.9 6.9 0 0 0 38.9.3', '#fff', .4, .52) +
  edge(wire, '#171520', 2, .78) + edge(wire, '#9a9aa4', 1.2, .76) +
  '<g transform="translate(.43 -.44)">' + edge(wire, '#fff', .38, .8) + '</g>'

const positions = [-32, -16, 0, 16, 32]
const horizontal =
  '<linearGradient id="trackRim" x2="0" y2="1"><stop stop-color="#efeff6"/>' +
  '<stop offset=".28" stop-color="#89838b"/><stop offset=".81" stop-color="#3a3940"/>' +
  '<stop offset="1" stop-color="#dedbe4"/></linearGradient>' +
  '<rect x="-45" y="-9.5" width="90" height="18.3" rx="9" fill="url(#trackRim)" stroke="#161320" stroke-width=".38"/>' +
  '<rect x="-43.8" y="-8.3" width="87.6" height="16" rx="8" fill="url(#trackAlloy)" stroke="#15141d" stroke-width=".9"/>' +
  // The five contacts reach the lower rail. Recesses stay visible between them.
  '<path fill="#090710" fill-opacity=".58" d="' + positions.map(x => `M${x - 3.4} 2h6.8v5h-6.8Z`).join('') + '"/>' +
  edge('M-40 0H32', '#141220', 2.65) + edge('M-40-.36H32', '#787683', .9)
const vertical =
  '<path stroke="#ece8df" stroke-width=".67" fill="#191621" fill-opacity=".79" d="' +
  [-24, -8, 8, 24].map(x => `M${x - 3} 1.9h6v6h-6Z`).join('') + '"/>' +
  edge('M-40 0H32', '#cecbd1', 3.45) + edge('M-40 0H32', '#383741', 1.4) +
  edge('M-40-1.4H32', '#fff', .46)

export function printTrack(c: Card, code: string) {
  if (c.type === 'identity' || c.influence === null) return ''
  const n = c.influence
  if (!Number.isInteger(n) || n < 0 || n > 5) throw Error('Invalid printed influence: ' + code)
  const corp = c.side === 'corp', ice = c.type === 'ice'
  const prize = code === '23100' || code === '23101'
  const { x, y, step } = trackPosition(c, code)
  return '<g transform="translate(' + x.toFixed(2) + ' ' + y.toFixed(2) + ')' +
    (corp && !ice && !prize ? '' : ' rotate(-90)') + ' scale(' + (step / 16).toFixed(4) + ')">' +
    '<defs>' + (ice ? '' : ring + (prize ? '' : metal(c.faction))) + (n ? light + lamp(true, ice) : '') +
    (n < 5 ? hole + lamp(false, ice) : '') + '</defs>' + (prize ? '' : ice ? vertical : corp ? horizontal : runner) +
    positions.map((x, i) => '<use x="' + x + '" href="#' + (i < n ? 'lit' : 'dark') + '"/>').join('') +
    '</g>'
}
