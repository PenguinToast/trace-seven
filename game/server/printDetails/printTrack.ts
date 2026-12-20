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

// Leave the original faction tint under the bevels.
function edge(d: string, color: string, width: number, opacity = 1) {
  return `<path fill="none" stroke="${color}" stroke-width="${width}" opacity="${opacity}" d="${d}"/>`
}
const wire = 'M-43 13V9H-35L-32 0H-16L-10 7.6H8M0 0H16V7.6H32V0M8 0V14M32 7.6V14'
const runner = edge('M-37 5.1A7.1 7.1 0 0 1-32-7.1H32A7.1 7.1 0 0 1 34 6.8', '#201d28', .7, .7) +
  edge(wire, '#191720', 1.4, .6) + '<g transform="translate(.5 -.45)">' +
  edge(wire, '#fff', .63, .58) + '</g>'
const horizontal = edge('M-38-8.4H36a8.4 8.4 0 0 1 0 16.8H-38', '#171521', .8, .85) +
  edge('M-38-9.3H36a9.3 9.3 0 0 1 0 18.6H-38', '#fff', .55, .6) +
  edge('M-32 0H32', '#141220', 2.65) + edge('M-32 0H32', '#787683', .9)
const vertical = edge('M-32 0H32', '#cccbd1', 2.65) + edge('M-32 0H32', '#4a4950', .9)

export function printTrack(c: Card, code: string) {
  if (c.type === 'identity' || c.influence === null) return ''
  const n = c.influence
  if (!Number.isInteger(n) || n < 0 || n > 5) throw Error('Invalid printed influence: ' + code)
  const corp = c.side === 'corp', ice = c.type === 'ice'
  const prize = code === '23100' || code === '23101'
  const { x, y, step } = trackPosition(c, code)
  return '<g transform="translate(' + x.toFixed(2) + ' ' + y.toFixed(2) + ')' +
    (corp && !ice && !prize ? '' : ' rotate(-90)') + ' scale(' + (step / 16).toFixed(4) + ')">' +
    '<defs>' + (ice ? '' : ring) + (n ? light + lamp(true, ice) : '') +
    (n < 5 ? hole + lamp(false, ice) : '') + '</defs>' + (prize ? '' : ice ? vertical : corp ? horizontal : runner) +
    [-32, -16, 0, 16, 32].map((x, i) => '<use x="' + x + '" href="#' + (i < n ? 'lit' : 'dark') + '"/>').join('') +
    '</g>'
}
