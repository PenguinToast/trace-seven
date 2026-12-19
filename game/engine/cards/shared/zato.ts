import { describeSub } from '../../encounterSubs.ts'
import type { Run } from '../../api.ts'
import { cardAlias, joinMessages, msg } from '../../messages.ts'

export function encounterInstruction({ index, sub }: NonNullable<Run['encounterInstruction']>) {
  return joinMessages([msg('{1} lets the Corp trash this ice to fire #{0}', index + 1, cardAlias('ZATO City Grid')), describeSub(sub).labelMessage])
}
