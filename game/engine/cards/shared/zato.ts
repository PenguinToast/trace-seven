import type { Run } from '../../api.ts'
import { joinMessages, msg } from '../../messages.ts'

export function encounterInstruction({ index, sub }: NonNullable<Run['encounterInstruction']>) {
  return joinMessages([msg('ZATO City Grid lets the Corp trash this ice to fire #{0}', index + 1), msg(sub.label)])
}
