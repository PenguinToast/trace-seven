import type { Card } from '../catalog.ts'
import type { PrintField, PrintFrame } from './printFrame.ts'

type Box = PrintField['box']

// These lines share the rules panel. Slot Machine uses the designer’s
// current credit from NetrunnerDB, including in its English miniature.
const designers: Record<string, PrintFrame['credit']> = {
  '06061': { box: [61, 173, 205, 27], size: 10.4, name: 'Designed by 2012 World Champion Jeremy\nZwirn' },
  '23011': { box: [42, 365, 208, 13], size: 9.1, name: 'Designed by 2016 Gen Con Champion Dan D’Argenio' },
  '23027': { box: [37, 374, 216, 13], size: 9.3, name: 'Designed by 2015 World Champion Dan D’Argenio' },
  '23045': { box: [65, 188, 201, 14], size: 9.5, name: 'Designed by 2017 World Champion Jess Horig' },
  '23054': { box: [65, 141, 201, 17], size: 9.5, name: 'Designed by 2016 World Champion Chris Dyer' },
}

// The full-bleed printing has no separate title strip. Its attribution
// and influence track run along two edges of the translucent inset.
const hiredHelp: PrintFrame = {
  title: { box: [18, 294, 222, 15], size: 12, smallCaps: true },
  type: { box: [18, 309, 222, 13], size: 9.5 },
  rules: { box: [17, 332, 229, 70], size: 10.7 },
}

export function corpFrame(card: Card, code: string): PrintFrame {
  if (code === '23101') return hiredHelp
  const credit = designers[code]
  // The tighter crop beginning with Up and Over shifts the upper edge by
  // four pixels and the middle by two. The SYNC back uses the earlier crop.
  const inset = code < '06061' || code === '09001/1' || code >= '23' || code.startsWith('14') ? 4 : 0
  const title = (box: Box, size = 13.5): PrintField =>
    ({ box, size, smallCaps: true })
  const type = (box: Box): PrintField => ({ box, size: 11.2 })
  const rules = (box: Box, mask?: string): PrintField =>
    ({ box, mask, size: 13.2 })
  switch (card.type) {
    case 'identity':
      return {
        title: title([54, 17 + inset, 198, 22], 15.5),
        subtitle: title([17, 46 + inset, 181, 14], 10.5),
        type: type([32, 311, 237, 17]),
        rules: rules([58, 337, 228, 75], 'M55 336H289V414H55Z'),
      }
    case 'agenda': {
      const end = credit?.box[1] ?? (card.faction === 'neutral_corp' ? 386 : 388)
      // Cover descenders below the last printed line without widening the
      // bottom-left corner into the faction emblem.
      const paperEnd = end === 388 ? (inset ? 391 : 392) : end
      return {
        title: { ...title([21, 15 + inset, 225, 17]),
          ...(code === '01106' && { mask: 'M21 19H246V36H125V38H109V36H21Z' }) },
        type: type([30, 266, 212, 16]), credit,
        rules: rules([42, 292, 227, end - 293], `M33 291H272V${paperEnd}H${40 + paperEnd - end}L40 ${end}L33 ${end - 13}Z`),
      }
    }
    case 'operation':
      return {
        title: title([74, 10 + inset, 220, 17]),
        type: type([28, 249, 242, 15]),
        rules: card.trash !== null
          ? rules([35, 274, 202, 105], 'M32 272H272V350H239V380H32Z')
          : rules([35, 274, 233, 105], `M32 272H272V${code === '04052' ? 381 : 380}H32Z`),
      }
    case 'asset':
    case 'upgrade': {
      const asset = card.type === 'asset'
      const end = credit?.box[1] ?? (code === '10109' ? 379 : 377)
      const x = asset ? 35 : 39
      const strip = title([23, 210 + inset / 2, asset ? 268 : 199, 17])
      // Long titles finish inside the sloping end of the strip.
      if (code === '01065' || code === '07026' || code === '22033') {
        const y = strip.box[1]
        strip.mask = `M23 ${y}H223L234 ${y + 17}H23Z`
      }
      // NBN's circuit pattern comes closer to the text than other frames.
      const notch = asset ? `H${card.faction === 'nbn' ? 270 : 273}V347H250`
        : `H${code === '12091' ? 276 : 274}V347H263V352H258V363H255`
      return {
        title: strip, credit,
        type: type([asset ? 30 : 34, 241, 230, 16]),
        // Clear long printed lines, but stop short of the trash badge.
        rules: rules([x + 2, 267, 248 - x, end - 268],
          `M${x} 265${notch}V${end}H${x}Z`),
      }
    }
    case 'ice': {
      // Preserve the champion credit between the rules and the artwork.
      const end = credit?.box[1] ?? 210
      const y = 48 + inset
      return {
        title: title([68, 10 + inset, 211, 20]),
        type: { box: [14, 68, 19, 225], size: 11.2, align: 'right', rotate: -90 },
        rules: {
          box: [66, y + 3, card.trash !== null ? 169 : 200, end - y - 4], size: 13,
          mask: `M66 ${y}H270${card.trash !== null ? 'V179H237' : ''}V${end}H58V${y + 12}Z`,
        },
        credit,
      }
    }
    default: throw Error('Unknown historical Corp frame ' + code)
  }
}
