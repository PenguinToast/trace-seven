import { scanFits, printTrim } from './scanFit.ts'
import type { Card } from '../../catalog.ts'

// Signed offsets of the four scan edges from the later 300 × 419
// FFG crop. Registered against shared cost and deckbuilding bezels,
// influence pips and panel edges. Core and Genesis include individual
// trims, and a few mixed batches occur in otherwise identical packs.
function crop(left: number, top: number, right: number, bottom: number) {
  return { x: left, y: top, sx: 1 + (right - left) / 300, sy: 1 + (bottom - top) / 419 }
}
const standard = crop(0, 0, 0, 0)
const early = crop(3.28, 4.56, -0.8, -1.1)
const trims: Record<string, ReturnType<typeof crop>> = {}
function batch(frame: ReturnType<typeof crop>, codes: string) {
  for (const code of codes.split(' ')) trims[code] = frame
}
batch(crop(2.8, 4.46, -0.94, -1.36),
  '02007 02064 02065 02069 03029 03033 03034 03035 03037 03038 03043 03047 03049 03050 03054 ' +
  '03055 04023 04027 04028 04029 04044 04046 04048 04049 04081 05033 05034 ' +
  '05038 05039 05040 05047 05048 06013 06015 06016 06018 06020')
batch(crop(2.74, 4.44, -0.44, -0.72),
  '03032 03040 03041 03042 03044 03048 03051 04001 04005 04006 04007 04008 04009 04061 04062 ' +
  '04064 04066 04067 04068 04069 04082 04084 04086 04087 04088 23001')
batch(crop(2.72, 4.42, 0, -0.58),
  '04004 04063')
batch(crop(2.84, 4.49, -1.03, -1.25),
  '01009 04022 04025 04026 04045 04047 05043 05044 06019')
batch(crop(2.69, 3.89, -1.12, -1.28),
  '02003 02006 06033 06034 06035 06036 06037 06038 06039 06040')
batch(crop(2.75, 4.43, -0.43, -1.24),
  '04103 04104 04105 04108')
batch(crop(2.86, 4.86, -0.8, -0.2),
  '06052 06053 06054 06055 06056 06057 06058 06059 06060')

export function runnerRegistration(c: Card, code: string) {
  if (c.side !== 'runner') throw Error('Not a Runner frame: ' + code)
  if (scanFits.has(code)) return printTrim
  return trims[code] ?? (code < '06061' || code.startsWith('23') ? early : standard)
}
