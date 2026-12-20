import type { Card } from '../catalog.ts'
import type { PrintField, PrintFrame } from './printFrame.ts'

// FFG's later scans have a slightly tighter crop. System Core uses
// both crops, even within a single faction.
const earlyReprints = new Set([
  '25002', '25003', '25004', '25010', '25014', '25025', '25027', '25028',
  '25039', '25041', '25048', '25050', '25051', '25053', '25057', '25058',
  '25060', '25064', '25065',
])

// The designer's credit sits inside the rules panel on these printings.
const designers: Record<string, PrintFrame['credit']> = {
  '10022': { box: [34, 353, 233, 32], size: 12.4, name: 'Designed by 2013 World Champion\nJens Erickson' },
  '11008': { box: [34, 372, 232, 14], size: 10, name: 'Designed by 2014 World Champion Dan D’Argenio.' },
  '23001': { box: [36, 354, 226, 13], size: 9.3, name: 'Designed by 2017 European Champion Mike Sheehan' },
  '23013': { box: [24, 365, 209, 13], size: 9.3, name: 'Designed by 2017 Gen Con Champion Sam Suied' },
}

// The two Terminal Directive branch symbols are printed beside the title.
const beforeSymbol: Record<string, number> = {
  '14018': 210, '14019': 210, '14020': 140, '14021': 140,
  '14024': 170, '14025': 170, '14026': 143, '14027': 143,
}

// Keep the replacement text inside the panel, even where a printed letter
// reaches its edge. The wider mask removes that letter and its antialiasing.
function inset(field: PrintField, pad: number): PrintField {
  const [x, y, w, h] = field.box
  const mask = field.mask ?? `M${x} ${y}h${w}v${h}h-${w}Z`
  return { ...field, mask, box: [x + pad, y, w - 2 * pad, h] }
}

export function runnerFrame(c: Card, code: string): PrintFrame {
  const credit = designers[code]
  const campaign = code.startsWith('14')
  const early = code < '06061' || code === '07044' || campaign || code.startsWith('23') || earlyReprints.has(code)
  const title = (x: number, y: number, end: number, h: number): PrintField =>
    inset({ box: [x, y, (beforeSymbol[code] ?? end) - x, h], size: 14, smallCaps: true }, 3)
  const type = (x: number, y: number, w: number, h: number): PrintField =>
    inset({ box: [x, y, w, h], size: 11 }, 3)
  const body = (x: number, y: number, w: number, bottom: number, mask?: string): PrintField =>
    inset({ box: [x, y, w, bottom - y], size: 13, mask }, 4)
  switch (c.type) {
    case 'identity': {
      const end = c.faction === 'apex' ? 253 : c.faction === 'neutral_runner' ? 281 : 264
      return {
        title: title(code === '08063' ? 93 : 97, early ? 13 : 9, end, 17),
        subtitle: inset({ box: [139, early ? 37 : 33, 143, 10], size: 9, smallCaps: true }, 3),
        type: type(43, 311, 196, 16),
        // The deckbuilding values project into the lower right corner.
        rules: body(49, 336, 196, 412, 'M47 335H266V356H246V412H47Z'),
      }
    }
    case 'event': {
      // This Magnum Opus prize card has art to the edges and a low title.
      if (code === '23100') return {
        title: title(68, 275, 284, 17),
        type: type(35, 300, 237, 15),
        rules: body(34, 315, 239, 399),
      }
      return {
        title: title(early ? 65 : 63, campaign ? 14 : early ? 11 : 7, code === '11007' ? 288 : 285, 19),
        type: type(26, 262, 229, 16),
        credit,
        rules: credit ? body(32, 287, 239, credit.box[1])
          : body(32, 287, 229, 393, 'M32 287H271V385L263 393H32Z'),
      }
    }
    case 'hardware': {
      const low = code === '25048'
      const bottom = code === '07044' || code === '02044' ? 383 : code === '09032' || code === '09047' ? 387 : 386
      return {
        title: title(54, campaign || low ? 213 : early ? 212 : 211, 282, 16),
        type: type(36, low ? 248 : 246, 223, 16),
        rules: body(38, 271, 231, bottom),
      }
    }
    case 'program':
      return {
        title: title(11, early ? 195 : 193, 232, code === '11084' ? 16 : 15),
        type: type(25, 224, 234, 16),
        // Leave the strength badge and the beveled right edge visible.
        rules: body(34, 250, 234, 371, 'M30 249H265L271 259V387H65Q52 372 30 371Z'),
      }
    case 'resource': {
      return {
        title: title(early ? 69 : 67, campaign ? 15 : early ? 12 : 8, 296, 16),
        type: { ...type(16, 205, 206, 15), mask: 'M15 204H200L233 208V221H15Z' },
        credit,
        rules: campaign ? body(5, 229, 238, 379) : body(19, 229, 222, credit?.box[1] ?? 379),
      }
    }
    default: throw Error('Unknown Runner frame ' + code)
  }
}
