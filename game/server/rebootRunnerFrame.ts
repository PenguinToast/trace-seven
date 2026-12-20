import type { Card } from '../catalog.ts'
import type { PrintField, PrintFrame } from './printFrame.ts'

type Box = PrintField['box']
const title = (box: Box, reversed = false, size = 14): PrintField =>
  ({ box, size, smallCaps: true, reversed })
const type = (box: Box): PrintField => ({ box, size: 11.2 })
const rules = (box: Box): PrintField => ({ box, size: 13 })
const flip = (box: Box): PrintField => ({ ...title(box, true, 8), align: 'center' })

// The front of a reversible booster print names the reverse on a black tab.
// Epiph4ny uses the program frame even though Futureproofing is an event.
export function rebootRunnerFrame(c: Card, code: string): PrintFrame & { flip?: PrintField } {
  const reverse = code.includes('/')
  switch (code === '51025/1' ? 'program' : c.type) {
    case 'identity': {
      // The Horde's second print has the full list of effects below the screen.
      const tall = code === '51015'
      return {
        title: title([101, 13, c.faction === 'mako' ? 146 : 160, 18]),
        subtitle: title([143, 36, 151, 13], false, 10),
        type: type([46, tall ? 199 : 311, 196, 16]),
        rules: rules(tall ? [54, 223, 190, 194] : [54, 336, 191, 77]),
      }
    }
    case 'event':
      return {
        title: title([69, 11, 212, 20], reverse),
        type: type([32, 262, 226, 16]),
        // Leave Repurpose's printed dot pattern visible.
        rules: rules([38, 288, 235, code === '51027' ? 75 : 97]),
        ...(['50004', '51025'].includes(code) && { flip: flip([154, 245, 140, 10]) }),
      }
    case 'hardware':
      return {
        title: title([58, 211, 221, 17], reverse),
        type: type([40, 247, 225, 15]),
        rules: rules([46, 272, 227, 112]),
        ...(code === '50009' && { flip: flip([182, 185, 99, 11]) }),
      }
    case 'program':
      return {
        title: title([16, 194, 212, 16], reverse),
        type: type([30, 224, 225, 16]),
        rules: rules([39, 250, 230, 120]),
        ...(['50001', '53024'].includes(code) && { flip: flip([171, 178, 80, 10]) }),
      }
    case 'resource':
      return {
        title: title([72, 12, 218, 17]),
        type: type([19, 205, 223, 16]),
        rules: rules([25, 231, 217, 146]),
      }
    default: throw Error('Unknown Reboot Runner frame ' + code)
  }
}
