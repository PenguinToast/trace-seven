import type { Card } from '../../catalog.ts'
import { corpRegistration } from './corpRegistration.ts'

// HB uses the same diagonal circuit board around three different panels.
// The vias and tracks repeat at 15 degrees, every 93.4 print units.
const tracks =
  'M261.5 4.88L267.12 3.38 275.76 8.36 293.18 3.71 302 8.8' +
  'M271.27 12.88L264.89 9.2 257.3 22.35 258.45 26.68 250.96 39.64' +
  'M266.86 20.03L256.25 38.4 245 41.4' +
  'M302 16.12L292.26 10.48 279.18 14 271.27 27.71 304 46.61' +
  'M296.65 34.78L278.48 24.29 280.27 21.17 292.2 17.98 304 24.78' +
  'M292.68 25.12L308 33.96' +
  'M297.39 54.8L296.37 50.94 293.79 49.46 291.08 39.14' +
  'M296.69 64.3L289.49 60.14 284.26 40.6 266.23 30.19 258.27 43.98 247 46.99' +
  'M268.52 38.55L279.35 44.8 285.89 69.18 276.11 86.13 258.83 76.15 246 79.58' +
  'M281.35 52.25L264.98 42.8 261.57 48.71 247 52.62' +
  'M247 57.9L267.48 52.41 276.55 57.65 279.87 70.04 275.36 77.85 258.87 68.33 245 72.05' +
  'M266.28 59.25L246 64.68M272.55 69.08L261.12 62.48 245 66.8' +
  'M292.8 70.61L277.94 96.34 280.03 104.1 272.49 117.18 273.92 122.53' +
  'M301.7 65.6L289.5 86.74 298.74 92.07 321.7 85.92' +
  'M309 60.5L295.65 83.61 300.78 86.57 322 80.9' +
  'M313.1 64.26L305 78.23 307.38 79.6 319.22 76.42' +
  'M259.63 82.42L270.58 88.73 274.83 104.57 268.8 115.02' +
  'M239.27 1.68L224-7.14M243.56 11.19L222-1.26'

const pads = [
  [261.5, 4.88], [271.27, 12.88], [266.86, 20.03], [296.65, 34.78],
  [292.68, 25.12], [297.39, 54.8], [296.69, 64.3], [268.52, 38.55],
  [266.28, 59.25], [272.55, 69.08], [292.8, 70.61], [259.63, 82.42],
  [239.27, 1.68], [243.56, 11.19],
].map(([x, y]) => `<circle cx="${x}" cy="${y}" r="2.13"/>`).join('')

const board =
  `<defs><path id="hbTracks" d="${tracks}"/><g id="hbCell" fill="none" stroke-linejoin="round">` +
  '<use href="#hbTracks" stroke="#130d19" stroke-width="2.8" opacity=".66"/>' +
  '<use href="#hbTracks" stroke="currentColor" stroke-width="1.34"/>' +
  '<g fill="#100b16" stroke="currentColor" stroke-width="1.37">' + pads + '</g></g>' +
  '<g id="hbBoard"><use href="#hbCell" x="-24.17" y="-90.21"/><use href="#hbCell"/>' +
  '<use href="#hbCell" x="24.17" y="90.21"/><use href="#hbCell" x="48.34" y="180.42"/></g></defs>'

function strip(id: string, mask: string, offset: string, color: string) {
  return `<clipPath id="${id}"><path d="${mask}"/></clipPath><g clip-path="url(#${id})" color="${color}">` +
    `<use href="#hbBoard" transform="translate(${offset})"/></g>`
}
const asset = strip('hbLeft', 'M0 60L15 66H18.5V172L34 188H71L79 196H132L135 199H20L0 180Z',
  '-270.48 72.35', '#998da1') +
  strip('hbRight', 'M200 0H286Q297 4 300 16V199H269L282.4 188V79L272.4 69V33L258.8 19.4V5.9H207Z',
    '0 0', '#b4a9bb')
const right = (top: number) =>
  strip('hbRight', `M289 ${top}H300V389H289Z`, '3.24 262.14', '#62596b')
const agenda = strip('hbLeft', 'M0 55H7L9 43H41Q18 78 19.5 121L15 136H0Z',
  '-249.7 39.58', '#b6aabb') +
  strip('hbLower', 'M0 136H15V191H11V227H7V239H0Z', '-282.75 96.93', '#62596b') + right(274)
const operation = right(260) +
  strip('hbUpper', 'M289 218L300 214V260H289Z', '36.24 204.84', '#62596b')

export function corpCircuit(c: Card, code: string): string {
  if (code >= '26000' || c.faction !== 'haas_bioroid') return ''
  const ink = c.type === 'asset' ? asset : c.type === 'agenda' ? agenda : c.type === 'operation' ? operation : ''
  if (!ink) return ''
  const { x, y, sx, sy } = corpRegistration(code)
  // A few early printings shift the board slightly behind the bevels.
  const trim = code === '04111' ? '.6 -.53'
    : code === '04052' || code === '04050' ? '-.24 -.52' : '.09 -.32'
  return board + `<g transform="translate(${x} ${y}) scale(${sx} ${sy}) translate(${trim})" opacity=".43">` + ink + '</g>'
}
