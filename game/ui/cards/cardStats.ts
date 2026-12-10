import type { Language } from '../i18n/translator.ts'
import { cardName, english, joinMessages, msg, named } from '../../engine/messages.ts'
import { cards } from '../../catalog.ts'
import type { Face } from '../../types.ts'
import { titleMessage } from './names.ts'

export type CardStat = { kind: string; count: number | undefined; description: string }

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
}
const orderedCounters = Object.entries(counterNames)

const durations = {
  event: 'until this event finishes resolving',
  run: 'while this run targets this server',
  corpTurn: 'until the end of this turn',
  nextCorpTurn: 'through the end of the next Corp turn',
}

export function suppressionNote({ source, until }: NonNullable<Face['suppressed']>, language?: Language) {
  return (language?.translate ?? english)(
    msg('{0} · Abilities disabled {1}', cardName(cards[source]), msg(durations[until])),
  )
}

// Counters and hosted cards can be public even when the card's title is hidden.
// face.advancement is an agenda's requirement, never its current counter count.
export function cardStats(
  face: Face,
  opts: { strength?: boolean; unrezzed?: boolean; hosted?: boolean; language?: Language } = {},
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
      default: return msg('{0} {1}', n, name + (n === 1 ? '' : 's'))
    }
  }
  const add = (kind: string, count: number, name: string, showZero = false) => {
    if (count > 0 || showZero) stats.push({ kind, count, description: render(counter(kind, count, name)) })
  }
  if (opts.strength && face.strength !== undefined)
    stats.push({ kind: 'strength', count: face.strength, description: render(msg('Strength {0}', face.strength)) })
  if (face.facedown && face.id)
    stats.push({ kind: 'facedown', count: undefined, description: render(
      opts.unrezzed ? joinMessages([msg('Facedown'), msg('Unrezzed')]) : msg('Facedown'),
    ) })
  else if (!seen && opts.unrezzed && !face.rezzed)
    stats.push({ kind: 'unrezzed', count: undefined, description: render(msg('Unrezzed')) })
  const counters = face.counters
  if (counters) {
    for (const [kind, name] of orderedCounters) {
      const count = (counters[kind] ?? 0) + (kind === 'badPub' ? counters.hostedBadPub ?? 0 : 0)
      // A spent attachment is still installed. Keep its zero visible
      // beside another copy that can still break a subroutine.
      const showZero = kind === 'virus' && counters.virus === 0 && face.hostedState === 'installed' && opts.hosted
      add(kind, count, name, showZero)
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
    : attachment ? render(msg('{0} · Only printed subroutines remain while hosted', titleMessage(attachment))) : undefined
  if (disabled) stats.push({ kind: 'suppressed', count: undefined, description: disabled })
  return stats
}
