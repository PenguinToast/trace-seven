import type { Card } from '../../catalog.ts'
import { corpRegistration } from './corpRegistration.ts'

// The trash bin has its own condensed numerals. Trace the counters and
// stems separately from the dial alphabet, in the bin's local coordinates.
const digits = [
  'M.25-8.22C3.7-8.22 4.98-6.52 4.98-3.28V3.45C4.98 6.88 3.48 8.44 .25 8.44S-4.46 6.9-4.46 3.45V-3.28C-4.46-6.69-3.07-8.22 .25-8.22Z' +
    'M.25-5.54Q-.53-5.54-.53-4.14V4.48Q-.53 5.8 .25 5.8T1.03 4.48V-4.14Q1.03-5.54 .25-5.54Z',
  'M-3.67-5.4Q-1.09-5.95 .59-7.93H3.04V8.16H-1.01V-2.04Q-1.01-3.42-2.42-3.42H-3.67Z',
  'M-4.43-2.44V-3.64C-4.43-6.59-3.03-8.16 0-8.16S4.69-6.48 4.69-3.83C4.69-1.45 2.97 1.09 .09 5.5H4.43V8.14H-4.46V5.78' +
    'L-.55-.68C.43-2.33 .84-3.15 .84-4.36Q.84-5.55-.06-5.55T-1-4.06V-2.44Z',
  'M-4.65-2.85V-4.37Q-4.65-8.38-.25-8.38Q4.62-8.38 4.62-4.27Q4.62-1.56 2.71-.63C4.4-.16 4.76 1.17 4.76 3.58' +
    'Q4.76 8.47 0 8.47Q-4.73 8.47-4.73 4.31V1.89H-.74V4.68Q-.74 5.87 0 5.87T.78 4.65V2.68Q.78 .61-.98 .61H-1.78V-1.91' +
    'Q.8-1.91 .8-3.58V-4.4Q.8-5.58-.03-5.58T-.88-4.23V-2.85Z',
  'M-1.55-7.96H3.88V2.72H5.09V5.42H3.88V8.16H-.16V5.42H-4.96V2.85ZM-.16-4.12-1.86 2.72H-.16Z',
  'M4.11-7.93V-5.27H-.82L-.91-2.52Q.07-3.6 1.71-3.6Q4.91-3.6 4.91 .75V3.67Q4.91 8.46 .16 8.46Q-4.6 8.46-4.6 4.1V2.25H-.65' +
    'V4.53Q-.65 5.83 .14 5.83T.92 4.53V.58Q.92-.86 .14-.86T-.65 .36H-4.6L-4.39-7.93Z',
  'M4.85-3.71H1.13V-4.34Q1.13-5.55 .29-5.55T-.49-4.02V-1.48Q.32-2.59 1.87-2.59Q5.03-2.59 5.03 1.13V3.77' +
    'Q5.03 8.48 .26 8.48Q-4.57 8.48-4.57 3.47V-3.27Q-4.57-8.22 .33-8.22Q4.85-8.22 4.85-3.71ZM.29 .25Q-.47 .25-.47 1.5V4.56Q-.47 5.83 .29 5.83T1.06 4.56V1.5Q1.06 .25 .29 .25Z',
  'M-3.69-7.91H3.96V-4.39L1.42 8.1H-2.6L.28-5.07H-3.69Z',
  'M0-8.16Q4.55-8.16 4.55-3.87Q4.55-1.35 2.94-.5Q4.7 .3 4.7 3.69Q4.7 8.56 0 8.56T-4.7 3.69Q-4.7 .3-2.96-.5Q-4.55-1.35-4.55-3.87Q-4.55-8.16 0-8.16Z' +
    'M0-5.52Q-.65-5.52-.65-4V-3Q-.65-1.7 0-1.7T.65-3V-4Q.65-5.52 0-5.52ZM0 .92Q-.76 .92-.76 2.5V4.58Q-.76 5.91 0 5.91T.76 4.58V2.5Q.76 .92 0 .92Z',
]

// Keep the soft printed drop shadow. The short strokes extending into
// the lid and body stop at different places to clear the wider figures.
const body = 'M-11.7-10.98H-6.43V-12.91H6.55V-10.98H11.79V-7.18H10.99L9.96 11.96H-9.94L-10.91-7.18H-11.7Z'
function bin(n: number) {
  const lid = n === 4 ? -4.25 : n === 1 ? -5.9 : -6.45
  const mid = n === 1 ? -3.32 : n === 7 ? -4.47 : n === 2 ? -6.69 : -7.18
  const low = n === 1 ? -3.32 : n === 7 ? -5.03 : n === 2 || n === 4 || n === 8 ? -7.19 : -6.52
  return `<path fill="#fffef9" stroke-width="1.82" stroke-linejoin="round" d="${body}"/>` +
    `<path stroke-width="1.83" d="M-11.68-7.18H${lid}M11.78-7.18H${n === 1 ? 5.89 : 6.84}"/>` +
    `<path stroke-width="1.52" d="M-15.24-.13H-7.39M-17.56 4.82H${mid}M-15.24 7.23H${low}"/>`
}

export function trashCost(c: Card, code: string): string {
  if (c.side !== 'corp' || c.trash === null || code >= '26000') return ''
  const n = c.trash, path = digits[n]
  if (!path) throw Error('Unknown trash cost on ' + code)
  const { x, y, sx, sy } = corpRegistration(code)
  const early = code < '06021'
  // Hired Help's smaller bin sits on the influence rail. The two bins
  // in Double Time are offset slightly from the early crop.
  const place = code === '23101' ? 'translate(279 401.47) scale(.887)'
    : code === '04112' ? 'translate(268.64 362.23)'
    : code === '04114' ? 'translate(273.92 363.99)'
    : c.type === 'ice' ? 'translate(255.92 193.84)'
    : c.type === 'operation' ? 'translate(258.66 364.38)'
    : c.type === 'upgrade' ? (early ? 'translate(273.36 364.17)' : 'translate(273.41 364.41)')
    : early ? 'translate(268.16 362.45)' : 'translate(268.2 362.6)'
  const opacity = c.designer === 'reboot' ? '1' : '.94'
  return `<g transform="translate(${x} ${y}) scale(${sx} ${sy}) ${place}" opacity="${opacity}" fill="none" stroke="#827e6d">` +
    bin(n) + `<path fill="#807d6b" stroke="none" fill-rule="evenodd" d="${path}"/></g>`
}
