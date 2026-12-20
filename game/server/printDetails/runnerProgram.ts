import type { Card } from '../../catalog.ts'
import { costPath, scannedDesign } from './costInk.ts'

// Trace the white ridges of the hexagonal tiles, stopping where a
// foreground tile interrupts one underneath. Keep the translucent
// interiors and the illustration showing through them in the scan.
const ridges =
  // Upper edge, to the right of the memory housing.
  'M266 38L281 48L292 42M286 21V36L300 44L313 36M345 0V13L364 24L384 13V0' +
  'M352 19V37L373 48L378 45M376 27V43L391 52L406 43M470 12L484 21L498 13' +
  'M488 21V36L509 48L530 36V12L510 1' +
  // Left edge, below the credit dial.
  'M76 182V201L55 213L33 201M39 210L55 219V243L34 255L17 245' +
  'M36 217V234L16 246M0 274L16 282V302L0 312M14 249L32 260V283' +
  'M18 298L35 289L56 301V325L35 337L14 325V309M0 337L12 331L32 344V367L11 379L0 373' +
  'M14 385L35 373L55 385V409L35 421L14 409Z M37 425L58 413L79 425V449L62 459M34 450V426L12 413L0 420' +
  // Lower right. Revised Core and subsequent frames omit the upper tiles.
  'M731 336L717 344V368L731 376M732 382L716 373L695 385V409L708 416'
const upperRight = 'M751 46L738 53V77L751 84M735 250L717 260V284L738 296L751 289'

// The memory symbol is a four-pin chip with a clipped corner. Its
// outlined numeral and the dark strength numeral use the cost glyphs.
const chip = '<path fill="#fcfcfb" d="M182 30H242V77H191L182 68Z"/>' +
  '<g stroke="#151419" stroke-width="4" stroke-linejoin="miter">' +
  '<path d="M187 35H222V72H194L187 65Z"/>' +
  '<path stroke-width="4.4" d="M223 42H239M223 50H239M223 58H239M223 66H239"/></g>'

function memory(n: number | null) {
  if (n === null || n < 0 || n > 4) throw Error('Unknown printed memory: ' + n)
  return chip + '<path fill="#fff" stroke="#18171a" stroke-width="8" paint-order="stroke fill"' +
    ' fill-rule="evenodd" transform="translate(204.5 53.5) scale(.625)" d="' + costPath(String(n)) + '"/>'
}

function number(path: string, x: number, y: number, width = 1.25) {
  return '<path fill="#100f11" stroke="#fff" stroke-width="4" fill-rule="evenodd" paint-order="stroke fill"' +
    ` transform="translate(${x} ${y}) scale(${width} 1.26)" d="${path}"/>`
}

function strength(c: Card, code: string) {
  const early = code < '06061'
  const x = early ? 67.55 : 66.5, y = early ? 992.55 : 993
  const n = c.strength
  if (n === 10) return number(costPath('1'), 43.5, y) + number(costPath('0'), 89.3, y)
  if (n === 11) return number(costPath('1'), 42.5, y) + number(costPath('1'), 85.5, y)
  // Darwin shows X. Other programs without a base strength print a dash,
  // placed further right on the original printing of Au Revoir.
  if (n === null) return scannedDesign(c).id === 'darwin' ? number(costPath('X'), x + 1.5, y, 1.17)
    : number('M-13.7-2H13.7V2H-13.7Z', code === '06119' ? 72.5 : x, y - .5)
  const offset = n === 1 ? -2.1 : n === 3 ? -.45 : n === 5 ? 1.4 : 0
  return number(costPath(String(n)), x + offset, y)
}

export function programInk(c: Card, code: string) {
  const printed = scannedDesign(c)
  return '<path fill="none" stroke="#fff" stroke-opacity=".47" stroke-width="2.2" d="' +
    ridges + (code < '20000' ? upperRight : '') + '"/>' +
    (printed.memory !== c.memory ? chip : '') +
    (printed.strength !== c.strength ? '<radialGradient id="breakerPlate">' +
      '<stop offset=".78" stop-color="#f3f8fa"/><stop offset="1" stop-color="#f3f8fa" stop-opacity="0"/>' +
      '</radialGradient><circle cx="67" cy="993" r="45" fill="url(#breakerPlate)"/>' : '') +
    '<g opacity=".93">' + memory(c.memory) + strength(c, code) + '</g>'
}
