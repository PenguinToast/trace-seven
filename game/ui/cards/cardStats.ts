import { cardCounterKinds, counterOn, type CardCounter } from '../../cardCounters.ts'
import type { Language } from '../i18n/translator.ts'
import { attachmentSuppression, suppressionMessage } from '../../engine/suppression.ts'
import { opaque, english, joinMessages, msg, named, signedValue } from '../../engine/messages.ts'
import { cards } from '../../catalog.ts'
import type { Face } from '../../types.ts'
import { titleMessage } from './names.ts'
import { text } from '../symbols.ts'

export type CardStat = { kind: string; count: number | undefined; description: string; stealthCredit?: true }

// Both kinds spend the same credit counter. Only the projected source
// determines which symbol to show on the card and its signed changes.
export function tokenKind(face: Face, kind: string) {
  return kind === 'credit' && face.recurringCredit ? 'recurringCredit' : kind
}

// Only readers and previews can substitute this printing. The board and
// its actions must continue to use the original, unidentified face.
export function readingFace(face: Face): Face {
  return !face.id && face.seenId ? { uid: face.uid, id: face.seenId } : face
}

export function seenStatus(face: Face, language?: Language) {
  if (face.id || !face.seenId) return
  const status = cards[face.seenId].type === 'agenda' ? msg('Facedown') : msg('Unrezzed')
  return (language?.translate ?? english)(joinMessages([msg('Previously seen'), status]))
}

export const counterNames: Record<string, string> = {
  advancement: 'advancement counter',
  agenda: 'agenda counter',
  credit: 'hosted credit',
  power: 'power counter',
  virus: 'virus counter',
  badPub: 'bad publicity counter',
} satisfies Record<CardCounter, string>

export function suppressionNote(suppressed: NonNullable<Face['suppressed']>, language?: Language) {
  return (language?.translate ?? english)(suppressionMessage(suppressed))
}

// Counters and hosted cards can be public even when the card's title is hidden.
// face.advancement is an agenda's requirement, never its current counter count.
export function cardStats(
  face: Face,
  opts: { strength?: boolean; scored?: boolean; unrezzed?: boolean; hosted?: boolean; inspected?: { stores?: CardCounter }; language?: Language } = {},
): CardStat[] {
  const stats: CardStat[] = []
  const seen = seenStatus(face, opts.language)
  if (seen) stats.push({ kind: 'seen', count: undefined, description: seen })
  const render = opts.language?.translate ?? english
  function counter(kind: string, n: number, name: string) {
    switch (kind) {
      case 'advancement': return named(n === 1 ? '{n} advancement counter' : '{n} advancement counters', { n })
      case 'agenda': return named(n === 1 ? '{n} agenda counter' : '{n} agenda counters', { n })
      case 'credit': return msg(n === 1 ? '{0} hosted credit' : '{0} hosted credits', n)
      case 'power': return named(n === 1 ? '{n} power counter' : '{n} power counters', { n })
      case 'virus': return named(n === 1 ? '{n} virus counter' : '{n} virus counters', { n })
      case 'badPub': return named(n === 1 ? '{n} bad publicity counter' : '{n} bad publicity counters', { n })
      case 'hosted': return msg(n === 1 ? '{0} hosted card' : '{0} hosted cards', n)
      default: return msg('{0} {1}', n, opaque(name + (n === 1 ? '' : 's')))
    }
  }
  const add = (kind: string, count: number, name: string, showZero = false) => {
    if (count > 0 || showZero) stats.push({ kind, count, description: render(counter(kind, count, name)) })
  }
  if (opts.strength && face.strength !== undefined)
    stats.push({ kind: 'strength', count: face.strength, description: render(msg('Strength {0}', face.strength)) })
  const points = face.pointsModifier ?? face.points ?? (opts.scored ? cards[face.id ?? '']?.points : undefined)
  if (points != null) {
    const value = face.pointsModifier || points < 0 ? signedValue(points) : points
    stats.push({ kind: 'points', count: points, description: render(msg(Math.abs(points) === 1 ? '{0} point' : '{0} points', value)) })
  }
  if (face.facedown && face.id)
    stats.push({ kind: 'facedown', count: undefined, description: render(
      opts.unrezzed ? joinMessages([msg('Facedown'), msg('Unrezzed')]) : msg('Facedown'),
    ) })
  else if (!seen && opts.unrezzed && !face.rezzed)
    stats.push({ kind: 'unrezzed', count: undefined, description: render(msg('Unrezzed')) })
  const counters: Face['counters'] = face.counters ?? (face.recurringCredit || opts.inspected?.stores ? {} : undefined)
  if (counters) {
    for (const kind of cardCounterKinds) {
      // Show the balance before the first deposit and after the last
      // payment without moving the controls. On the board, an installed
      // attachment needs a zero beside copies that can still break.
      const showZero = opts.inspected?.stores === kind || (counters[kind] === 0 &&
        (!!opts.inspected || (kind === 'virus' && face.hostedState === 'installed' && opts.hosted)))
      const count = counterOn(face, kind)
      if (kind === 'credit' && (face.recurringCredit || count > 0 || showZero)) {
        const description = face.recurringCredit
          ? (opts.language?.text ?? text)(count + '[recurring-credit]')
          : render(counter(kind, count, counterNames.credit))
        const credit: CardStat = { kind: tokenKind(face, kind), count, description }
        if (face.stealthCredit) {
          credit.stealthCredit = true
          credit.description += ' · ' + render(msg('Stealth'))
        }
        stats.push(credit)
      } else add(kind, count, counterNames[kind], showZero)
    }
    for (const kind of Object.keys(counters).sort()) {
      if (Object.hasOwn(counterNames, kind) || kind === 'hostedBadPub') continue
      const name = kind
        .replace(/([a-z])([A-Z])/g, '$1 $2')
        .replace(/[_-]+/g, ' ')
        .toLowerCase()
      add(kind, counters[kind], name + ' counter')
    }
  }
  if (opts.hosted && face.hosted?.length) add('hosted', face.hosted.length, 'hosted card')
  const attachment = face.hosted?.find(f => f.suppressesHost)
  const disabled = face.suppressed ? suppressionNote(face.suppressed, opts.language)
    : attachment ? render(attachmentSuppression(titleMessage(attachment))) : undefined
  if (disabled) stats.push({ kind: 'suppressed', count: undefined, description: disabled })
  return stats
}
