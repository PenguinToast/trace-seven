import type { Card } from '../catalog.ts'
import { corpFrame } from './corpPrintFrame.ts'
import { runnerFrame } from './runnerPrintFrame.ts'
import type { PrintField, PrintFrame } from './printFrame.ts'

type Box = PrintField['box']
const title = (box: Box, size = 14): PrintField => ({ box, size, smallCaps: true })
const type = (box: Box): PrintField => ({ box, size: 11.2 })
const rules = (box: Box, mask?: string): PrintField => ({ box, mask, size: 13 })

// Midnight Sun boosters use full-bleed artwork. Both ice cards have a
// rotated title and rules box. Keep the illustrator and set mark uncovered.
function booster(code: string): PrintFrame {
  function strip(box: Box): PrintField {
    return { box, size: 12, align: 'center', reversed: true }
  }
  function ice(top: number, bodyX: number, bottom: number): PrintFrame {
    return {
      title: { ...strip([27, 61, 16, 75]), rotate: -90 },
      // In reading orientation the lower edge is the left margin. Keep
      // the paper over the old ink while insetting both lines of type.
      type: { box: [top, 22, 13, 145], rotate: -90, size: 10, mask: `M${top} 22h13v149h-13Z` },
      rules: { box: [bodyX, 25, bottom - bodyX, 142], rotate: -90, size: 11,
        mask: `M${bodyX - 1} 23H273V41H283V171H${bodyX - 1}Z` },
    }
  }
  switch (code) {
    case '32001': return {
      title: strip([195, 26, 101, 17]), type: type([23, 320, 132, 15]),
      rules: rules([23, 343, 202, 57], 'M23 342H242V388H225V401H23Z'),
    }
    case '32002': return {
      title: strip([226, 26, 70, 17]), type: type([24, 318, 205, 16]),
      rules: rules([68, 342, 157, 60], 'M24 340H241V389H224V401H68V370L47 359H24Z'),
    }
    case '32003': return {
      title: strip([67, 27, 73, 17]), type: type([30, 311, 190, 15]), rules: rules([22, 333, 203, 67], 'M21 332H244V390H225V400H21Z'),
    }
    case '32004': return ice(173, 194, 272)
    case '32005': return ice(195, 215, 272)
    case '32006': return {
      title: strip([142, 25, 152, 18]), type: type([29, 322, 184, 14]),
      rules: rules([30, 344, 200, 55], 'M29 342H251V391H231V400H29Z'),
    }
    case '32007': return {
      title: strip([152, 23, 94, 16]), type: type([68, 326, 125, 17]), rules: rules([68, 347, 174, 56], 'M67 347H263V394H243V404H67Z'),
    }
    default: throw Error('Unknown booster printing ' + code)
  }
}

// The champion names come from the corresponding original printings,
// including Jess Horig's updated credit. The strips inside the rules
// panels have different positions on the six Magnum Opus reprints.
const champions: Record<string, [string, Box]> = {
  '28001': ['23001', [39, 368, 205, 14]],
  '28002': ['23013', [30, 382, 197, 13]],
  '28003': ['23011', [34, 373, 213, 13]],
  '28004': ['23045', [56, 198, 193, 12]],
  '28005': ['23054', [55, 148, 194, 13]],
  '28006': ['23027', [32, 348, 205, 12]],
}

export function reprintFrame(c: Card, code: string): PrintFrame {
  if (code < '26000') return c.side === 'runner' ? runnerFrame(c, code) : corpFrame(c, code)
  if (code.startsWith('32')) return booster(code)
  if (!['26', '28', '31', '33'].includes(code.slice(0, 2))) throw Error('Unknown printing ' + code)
  let credit: PrintFrame['credit']
  if (champions[code]) {
    const [original, box] = champions[code]
    const frame = c.side === 'runner' ? runnerFrame(c, original) : corpFrame(c, original)
    if (!frame.credit) throw Error('Missing champion for ' + code)
    credit = { box, size: 8.25, name: frame.credit.name }
  }
  if (c.type === 'identity') return c.side === 'runner' ? {
    title: title([75, 16, 172, 20]), subtitle: title([91, 40, 133, 12], 10),
    type: type([53, 280, 192, 17]),
    rules: rules([55, 303, 191, 95], code === '31025' ? 'M55 303H246V400H55Z' : undefined),
  } : {
    // Stay inside the sloped ends of both title ribbons.
    title: title([49, 13, 165, 18]),
    subtitle: { ...title([23, 37, 141, 11], 10), mask: 'M23 38H165V47H23Z' },
    type: type([63, 289, 171, 16]), rules: rules([11, 313, 278, 86]),
  }
  if (c.type === 'ice') return {
    credit,
    title: title([64, 11, 230, 20]), type: { ...type([12, 63, 19, 233]), rotate: -90, align: 'right' },
    rules: rules([52, 46, 218, (credit?.box[1] ?? 210) - 46],
      code === '28004' ? 'M52 46H272V198H52Z' : undefined),
  }
  const headings: Record<string, Box> = {
    agenda: [11, 15, 215, 19], asset: [94, 17, 201, 17], event: [76, 12, 200, 21],
    hardware: [93, 21, 200, 18], operation: [85, 19, 209, 18], program: [83, 21, 177, 18],
    resource: [86, 14, 208, 17], upgrade: [87, 20, 208, 18],
  }
  const event = c.type === 'event', runner = c.side === 'runner'
  // Stop the overprint on each side of the original faction divider.
  const [typeY, typeHeight, top] = code === '28001' ? [253, 20, 282]
    : code === '28002' ? [232, 20, 260]
    : code === '28003' ? [225, 17, 252]
    : code === '28006' ? [227, 19, 254]
    : event ? [253, 17, 279] : [230, 17, 256]
  return {
    credit,
    title: title(headings[c.type]),
    type: type([runner ? 25 : 29, typeY, c.type === 'program' ? 225 : 237, typeHeight]),
    rules: c.type === 'program'
      ? rules([26, top + 4, 235, 109], 'M24 258H259L272 270V389H62L39 371H24Z')
      : rules([runner ? 24 : 32, top, runner ? 248 : c.trash !== null ? 225 : 236, (credit?.box[1] ?? 389) - top],
        c.trash !== null ? `M32 ${top}H268V${code === '26127' ? 369 : 363}H258V${credit?.box[1] ?? 389}H32Z` : undefined),
  }
}
