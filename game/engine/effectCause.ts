import { cards } from '../catalog.ts'
import { validOpaqueId, type CardAction, type CardCause, type EffectCause, type EventRef } from '../types.ts'

export const recordedToken = (v: unknown): v is string =>
  typeof v === 'string' && /^[a-zA-Z0-9_.-]{1,128}$/.test(v) && !(v in Object.prototype)

export const validEventRef = (v: unknown): v is EventRef =>
  typeof v === 'number' ? Number.isSafeInteger(v) && v > 0 : validOpaqueId(v)

// Only the public copy and its opaque invocation key travel with a receipt.
export function validCardAction(value: unknown): value is CardAction {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false
  const { kind, key, id, uid } = value as CardAction
  return Object.keys(value).length === 4 && (kind === 'play' || kind === 'ability' || kind === 'subroutine') &&
    typeof key === 'string' && /^[A-Za-z0-9_-]{14}$/.test(key) &&
    typeof id === 'string' && Object.hasOwn(cards, id) && recordedToken(uid)
}

function validCardCause(cause: CardCause) {
  if (!cause || typeof cause !== 'object' || Array.isArray(cause)) return false
  const fields = Object.keys(cause)
  if (cause.kind === 'hidden') return fields.length === 1
  return cause.kind === 'card' && fields.every(k => k === 'kind' || k === 'id' || k === 'uid' || k === 'face' || k === 'playAt' || k === 'playEvent') &&
    typeof cause.id === 'string' && Object.hasOwn(cards, cause.id) &&
    (cause.playAt === undefined || (cause.uid !== undefined && Number.isSafeInteger(cause.playAt) && cause.playAt > 0)) &&
    (cause.playEvent === undefined || (cause.uid !== undefined && validEventRef(cause.playEvent))) &&
    (cause.uid === undefined || recordedToken(cause.uid)) &&
    (cause.face === undefined || (Number.isInteger(cause.face) && cause.face >= 0 && cause.face <= cards[cause.id].faces.length))
}

// Each variant contains only facts disclosed to this viewer. Hidden
// sources disclose neither their print nor how many copies contributed.
export function validEffectCause(value: unknown): value is EffectCause {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false
  const cause = value as EffectCause
  if (cause.kind === 'card' || cause.kind === 'hidden') return validCardCause(cause)
  if (Object.keys(cause).length !== 2) return false
  switch (cause.kind) {
    case 'event': return validEventRef(cause.event)
    case 'entry': return Number.isSafeInteger(cause.at) && cause.at > 0
    case 'rule': return typeof cause.rule === 'string' &&
      /^[a-z][a-z0-9-]{0,127}$/.test(cause.rule) && !(cause.rule in Object.prototype)
    case 'sources': {
      if (!Array.isArray(cause.sources) || cause.sources.length < 2 || cause.sources.length > 512) return false
      let hidden = 0
      for (const source of cause.sources) {
        if (!validCardCause(source) || (source.kind === 'hidden' && ++hidden > 1)) return false
      }
      return true
    }
    default: return false
  }
}
