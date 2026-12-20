import type { Card } from '../catalog.ts'
import type { PrintField, PrintFrame } from './printFrame.ts'

type Box = PrintField['box']
const title = (box: Box, size = 13.4, reversed = false): PrintField =>
  ({ box, size, smallCaps: true, reversed })
const type = (box: Box): PrintField => ({ box, size: 11.2 })
const rules = (box: Box): PrintField => ({ box, size: 13 })

// Reteki's booster prints have one registration throughout. The ice and
// asset reverses use dark title bars. Echo keeps both of its pale strips.
export function rebootCorpFrame(c: Card, code: string): PrintFrame & { flip?: PrintField } {
  const reverse = code.includes('/')
  switch (c.type) {
    case 'identity':
      return {
        title: title([59, 22, 193, 21], 15),
        subtitle: title([22, 48, 175, 15], 10.7),
        type: type([36, 311, 245, 16]),
        rules: rules([60, 338, 231, 75]),
      }
    case 'agenda':
      return {
        title: title([24, 19, 222, 17]),
        type: type([33, 266, 204, 15]),
        rules: rules([39, 292, 219, 96]),
        ...(code === '53007' && {
          flip: { ...title([215, 243, 76, 13], 9.2, true), align: 'center' as const },
        }),
      }
    case 'operation':
      return {
        title: title([77, 14, 216, 18]),
        type: type([31, 249, 236, 15]),
        rules: rules([37, 274, 227, 106]),
      }
    case 'asset':
    case 'upgrade': {
      const asset = c.type === 'asset'
      return {
        title: title([27, 212, asset ? 260 : 197, 17], 13.4, reverse),
        type: type([asset ? 34 : 39, 241, 226, 15]),
        rules: rules([asset ? 38 : 44, 267, 210, 110]),
      }
    }
    case 'ice':
      return {
        title: title([73, 14, 207, 19], 13.4, reverse),
        type: { ...type([17, 73, 16, 224]), align: 'right', rotate: -90 },
        rules: rules([66, 57, 201, 153]),
        ...(['51005', '51009', '51011', '51013'].includes(code) && {
          flip: { ...title([47, 222, 14, 81], 9.2, true), align: 'center' as const, rotate: -90 as const },
        }),
      }
    default: throw Error('Unknown Reboot Corp frame ' + code)
  }
}
