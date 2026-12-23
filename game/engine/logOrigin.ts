import type { CardCause, EffectCause, CardAction, Side } from '../types.ts'
import type { Viewer } from './projection.ts'
import type { EventRef } from './transcript.ts'

// Caption references are local to a seat. A concealed
// cause has no stable handle that could be correlated with a later reveal.
export type PrivateCard = {
  visible: Omit<Extract<CardCause, { kind: 'card' }>, 'playAt' | 'playEvent'>
  audience?: Side | 'omni'
  play?: EventRef
  action?: CardAction
}
export type ActionOrigin = PrivateCard | { entry: EventRef; action?: CardAction }
export type LogOrigin = ActionOrigin | { rule: string; action?: CardAction } | PrivateCard[]
export const ruleOrigin = (rule: string): LogOrigin => ({ rule })
export function cardOrigin({ id, face }: { id: string; face?: number }, audience?: Side | 'omni', slot?: string): PrivateCard {
  return { visible: { kind: 'card', id, ...(slot && { uid: slot }), ...(face && { face }) }, audience }
}

export function originAction(origin?: LogOrigin): CardAction | undefined {
  if (Array.isArray(origin) && origin.length === 1) return originAction(origin[0])
  if (origin && 'entry' in origin) return origin.action ?? origin.entry.action
  if (origin && 'action' in origin && !('audience' in origin && origin.audience)) return origin.action
}

export function projectOrigin(origin: LogOrigin, viewer: Viewer, caption = false): EffectCause {
  if (Array.isArray(origin)) {
    const sources: CardCause[] = []
    let hidden = false
    for (const card of origin) {
      const cause = projectCard(card, viewer, caption)
      if (cause.kind === 'hidden') hidden = true
      else sources.push(cause)
    }
    if (hidden) sources.push({ kind: 'hidden' })
    return sources.length === 1 ? sources[0] : { kind: 'sources', sources }
  }
  if ('rule' in origin) return { kind: 'rule', rule: origin.rule }
  if ('entry' in origin) {
    const event = origin.entry.events?.[viewer]
    const at = origin.entry[viewer]
    if (typeof event === 'string' || (event && (!caption || !at))) return { kind: 'event', event }
    if (!at) throw Error('Missing local cause reference')
    return { kind: 'entry', at }
  }
  return projectCard(origin, viewer, caption)
}

function projectCard(origin: PrivateCard, viewer: Viewer, caption: boolean): CardCause {
  if (origin.audience && viewer !== origin.audience && viewer !== 'omni') return { kind: 'hidden' }
  // An invocation can outlive a flip or a change of copy handle. Keep
  // the action on the receipt, but only link this face to its own play.
  const played = origin.play?.action ?? origin.action
  if (played && (played.id !== origin.visible.id || played.uid !== origin.visible.uid))
    return origin.visible
  const playEvent = origin.play?.events?.[viewer]
  if (typeof playEvent === 'string' || (!caption && playEvent)) return { ...origin.visible, playEvent }
  const playAt = origin.play?.[viewer]
  if (playAt) return { ...origin.visible, playAt }
  return origin.visible
}
