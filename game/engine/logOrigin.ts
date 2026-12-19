import type { CardCause, EffectCause, CardAction, Side } from '../types.ts'
import type { Viewer } from './projection.ts'
import type { LogRef } from './transcript.ts'

// Caption references are local to a seat. A concealed
// cause has no stable handle that could be correlated with a later reveal.
export type PrivateCard = {
  visible: Omit<Extract<CardCause, { kind: 'card' }>, 'playAt'>
  audience?: Side | 'omni'
  play?: LogRef
  action?: CardAction
}
export type ActionOrigin = PrivateCard | { entry: LogRef; action?: CardAction }
export type LogOrigin = ActionOrigin | { rule: string; action?: CardAction } | PrivateCard[]
export const ruleOrigin = (rule: string): LogOrigin => ({ rule })
export function cardOrigin({ id, face }: { id: string; face?: number }, audience?: Side | 'omni', slot?: string): PrivateCard {
  return { visible: { kind: 'card', id, ...(slot && { uid: slot }), ...(face && { face }) }, audience }
}

export function originAction(origin?: LogOrigin): CardAction | undefined {
  if (Array.isArray(origin) && origin.length === 1) return originAction(origin[0])
  if (origin && 'action' in origin && !('audience' in origin && origin.audience)) return origin.action
}

export function projectOrigin(origin: LogOrigin, viewer: Viewer): EffectCause {
  if (Array.isArray(origin)) {
    const sources: CardCause[] = []
    let hidden = false
    for (const card of origin) {
      const cause = projectCard(card, viewer)
      if (cause.kind === 'hidden') hidden = true
      else sources.push(cause)
    }
    if (hidden) sources.push({ kind: 'hidden' })
    return sources.length === 1 ? sources[0] : { kind: 'sources', sources }
  }
  if ('rule' in origin) return { kind: 'rule', rule: origin.rule }
  if ('entry' in origin) {
    const at = origin.entry[viewer]
    if (!at) throw Error('Missing local cause reference')
    return { kind: 'entry', at }
  }
  return projectCard(origin, viewer)
}

function projectCard(origin: PrivateCard, viewer: Viewer): CardCause {
  if (origin.audience && viewer !== origin.audience && viewer !== 'omni') return { kind: 'hidden' }
  const playAt = origin.play?.[viewer]
  if (playAt) return { ...origin.visible, playAt }
  return origin.visible
}
