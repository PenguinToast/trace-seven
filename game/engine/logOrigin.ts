import type { CardCause, EffectCause, Side } from '../types.ts'
import type { Viewer } from './projection.ts'
import type { LogRef } from './transcript.ts'

// Private to the engine. A reference never crosses seats and a concealed
// cause has no stable handle that could be correlated with a later reveal.
type PrivateCard = { visible: CardCause; audience?: Side | 'omni' }
export type LogOrigin = PrivateCard | { rule: string } | { entry: LogRef } | PrivateCard[]
export const ruleOrigin = (rule: string): LogOrigin => ({ rule })
export function cardOrigin({ id, face }: { id: string; face?: number }, audience?: Side | 'omni', slot?: string): PrivateCard {
  return { visible: { kind: 'card', id, ...(slot && { uid: slot }), ...(face && { face }) }, audience }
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
  return !origin.audience || viewer === origin.audience || viewer === 'omni'
    ? origin.visible : { kind: 'hidden' }
}
