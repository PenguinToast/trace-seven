import { upfrontModes } from '../../engine/cards/modeLabels.ts'
import type { Message } from '../../engine/messages.ts'
import type { Action } from '../../types.ts'

type Row = { one: Action; both: Action }
export type UpfrontPair = { condition: Message; choices: [Row, Row] }

// Never synthesize move keys. If an older or filtered menu doesn't have
// exactly the four legal answers, leave every original option visible.
export function upfrontPair(source: string | undefined, actions: Action[]): UpfrontPair | undefined {
  if (!source || !Object.hasOwn(upfrontModes, source) || actions.length !== 4 ||
    actions.some(a => a.kind !== 'choice' || a.pickPurpose !== 'mode')) return
  const { condition, choices } = upfrontModes[source as keyof typeof upfrontModes]
  const [a, b] = choices.map(({ first, both }) => {
    const one = actions.find(a => a.mode === first)
    const pair = actions.find(a => a.mode === both)
    return one && pair && { one, both: pair }
  })
  if (a && b) return { condition, choices: [a, b] }
}
