import { cards, type Card } from '../../catalog.ts'
import { baseDesign } from '../../reboot.ts'

// Preserve the scanned ink wherever the two editions print the same value.
export const scannedDesign = (c: Card) => c.designer === 'reboot' ? cards[baseDesign(c.id)] : c

// Centered outlines of the extended numerals on FFG's printed dials.
// Height is 28 at 750 × 1050. Counters use the even-odd fill rule.
const digits: Record<string, string> = {
  0: 'M-10-14H10Q16-14 16-8V8Q16 14 10 14H-10Q-16 14-16 8V-8Q-16-14-10-14Z M-10.3-9.5V9.5H10.3V-9.5Z',
  1: 'M-6.3-11.9 6.3-14V14H.4V-8.9H-6.3Z',
  2: 'M-13.7-4.2V-8.8Q-13.7-14-8-14H8Q14-14 14-9V-6.6Q14-3.3 10.2-1L-6.5 9.5H9.6V6.1L15 7V14H-15V11.8Q-15 8.4-11.6 6.2L8-5.7V-9.5H-8.2V-3.4Z',
  3: 'M-14.6-6.2V-8.7Q-14.6-14-8.5-14H7.5Q13.9-14 13.9-8.9V-5.5Q13.9-1.3 8.7-.5 15-.2 15 5.1V8.7Q15 14 8.6 14H-8.9Q-15 14-15 8.7V6.6L-9.3 5.6V9.5H7.3Q9.2 9.5 9.2 7.4V4.3Q9.2 2 6.5 2H-3V-2.4H5.9Q8-2.4 8-4.5V-7.5Q8-9.5 5.9-9.5H-8.9V-5.3Z',
  4: 'M-17.2 3.3 3.3-14H10.7V3.4H17.2V8.1H10.7V14H4.6V8.1H-17.2Z M4.6 3.4V-9.5L-10.8 3.4Z',
  5: 'M-14.4-14H10.6L10-9.4H-9.4L-9.9-3.5Q-4.2-4.2 2.5-4.2C11.3-4.2 15.1-1.2 15.1 5S11.3 14 2.9 14H-9.5Q-15.1 14-15.1 10V8.4L-9.4 7.4V9.5H2.7Q9.1 9.5 9.1 5.1T2.4.4Q-6 .4-15.1 1.6Z',
  6: 'M10-14V-9.4H7C-.5-9.4-6.7-8.4-8.6-3.2Q-2.1-4.1 4.6-4.1C12.6-4.1 15.5-1.7 15.5 4.6S13.2 14 6.2 14H-6.1C-13.2 14-15.5 11.5-15.5 4.5-15.5-8.7-7.5-14 5.6-14Z M-9.5 1.1V5Q-9.5 9.5-5.6 9.5H5.6Q9.5 9.5 9.5 5T4.9.5Q-4.8.5-9.5 1.1Z',
  7: 'M-16-14H16V-9.9L1.5 14H-5.5L9-9.4H-9.6V-3.7L-16-4.8Z',
  8: 'M-9.2-14H9.2Q15.3-14 15.3-8.4V-5.8Q15.3-1 10.2-.5 16 0 16 5.1V8.4Q16 14 9.6 14H-9.6Q-16 14-16 8.4V5.1Q-16 0-10.2-.5-15.3-1-15.3-5.8V-8.4Q-15.3-14-9.2-14Z M-7.3-9.5Q-9.5-9.5-9.5-7.5V-4.8Q-9.5-2.7-7.3-2.7H7.3Q9.5-2.7 9.5-4.8V-7.5Q9.5-9.5 7.3-9.5Z M-7.9 1.9Q-10.2 1.9-10.2 4V7.5Q-10.2 9.5-7.9 9.5H7.9Q10.2 9.5 10.2 7.5V4Q10.2 1.9 7.9 1.9Z',
  9: 'M-10 14V9.4H-7C.5 9.4 6.7 8.4 8.6 3.2Q2.1 4.1-4.6 4.1C-12.6 4.1-15.5 1.7-15.5-4.6S-13.2-14-6.2-14H6.1C13.2-14 15.5-11.5 15.5-4.5 15.5 8.7 7.5 14-5.6 14Z M9.5-1.1V-5Q9.5-9.5 5.6-9.5H-5.6Q-9.5-9.5-9.5-5T-4.9-.5Q4.8-.5 9.5-1.1Z',
  X: 'M-17.8-14H-9.6L-.2-4.4 8.9-14H16.1L3.4-.9 18 14H9.7L-.9 3-11 14H-18L-4.6-.6Z',
}

export function costPath(digit: string): string {
  const path = digits[digit]
  if (!path) throw Error('Unknown printed numeral: ' + digit)
  return path
}

// Draw in the dial's 750 × 1050 coordinates, after its gold and white
// rims. The narrow dark stroke covers the soft fringes of the old ink.
function numeral(digit: string, x: number, y: number, scale = 1): string {
  const path = costPath(digit)
  return `<path transform="translate(${+x.toFixed(2)} ${y}) scale(${scale} ${+(scale * 1.012).toFixed(3)})"` +
    ` fill="#fffefd" fill-rule="evenodd" stroke="#242428" stroke-width="3.7" stroke-linejoin="round" paint-order="stroke fill" d="${path}"/>`
}

export function runnerCost(c: Card, code: string): string {
  if (c.side !== 'runner' || c.type === 'identity' || code >= '26000') return ''
  // On the full-bleed event the dial shrinks more than its numeral.
  if (code === '23100') return numeral(String(c.cost), 82.16, 90.75, 1.17)
  if (c.cost === 18) return numeral('1', 61.4, 91.5) + numeral('8', 95.7, 91.5)
  if (c.cost === 12) return numeral('1', 66.1, 91.5) + numeral('2', 93.8, 91.5)
  if (c.cost === 11) return numeral('1', 64.6, 91.5) + numeral('1', 90.7, 91.5)

  // The text has unequal side bearings. The first packs and the prize
  // cards also position it slightly differently within the same bezel.
  const x = c.cost === null ? 84.2 : [83, 80.9, 83.15, 82.6, 83.2, 84.3, 83.2, 83.2, 83, 83.25][c.cost]
  if (x === undefined) throw Error('Unknown printed cost: ' + code)
  const digit = String(c.cost ?? 'X')
  if (code === '23001' || code === '23013') return numeral(digit, code === '23001' ? 84.3 : 83.3, 89.9)
  if (code === '02003' || code === '02006') return numeral(digit, x + 1.9, 92.45)
  if (code < '06013' || code === '06014' || code === '06020' || code === '07044')
    return numeral(digit, x + (c.cost === 1 ? 1.3 : 1), 91.45)
  if (code <= '06040') return numeral(digit, x + .35, code < '06033' ? 91.5 : 92.4)
  return numeral(digit, x, 91.6)
}
