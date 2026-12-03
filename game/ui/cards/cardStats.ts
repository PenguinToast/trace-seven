import { cards } from '../../catalog.ts'
import type { Face } from '../../types.ts'
import { title } from './names.ts'

export type CardStat = { kind: string; count: number | undefined; description: string }

const counterNames = {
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

export function suppressionNote({ source, until }: NonNullable<Face['suppressed']>) {
  return cards[source].title + ' · Abilities disabled ' + durations[until]
}

// Counters and hosted cards can be public even when the card's title is hidden.
// face.advancement is an agenda's requirement, never its current counter count.
export function cardStats(
  face: Face,
  opts: { strength?: boolean; unrezzed?: boolean; hosted?: boolean } = {},
): CardStat[] {
  const stats: CardStat[] = []
  const add = (kind: string, count: number, name: string) => {
    if (count > 0) stats.push({ kind, count, description: count + ' ' + name + (count === 1 ? '' : 's') })
  }
  if (opts.strength && face.strength !== undefined)
    stats.push({ kind: 'strength', count: face.strength, description: 'Strength ' + face.strength })
  if (face.facedown && face.id)
    stats.push({ kind: 'facedown', count: undefined, description: opts.unrezzed ? 'Facedown · Unrezzed' : 'Facedown' })
  else if (opts.unrezzed && !face.rezzed)
    stats.push({ kind: 'unrezzed', count: undefined, description: 'Unrezzed' })
  const counters = face.counters
  if (counters) {
    for (const [kind, name] of orderedCounters) {
      const count = (counters[kind] ?? 0) + (kind === 'badPub' ? counters.hostedBadPub ?? 0 : 0)
      // A spent attachment is still installed. Keep its zero visible
      // beside another copy that can still break a subroutine.
      if (kind === 'virus' && counters.virus === 0 && face.hostedState === 'installed' && opts.hosted)
        stats.push({ kind, count, description: '0 virus counters' })
      else add(kind, count, name)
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
  const disabled = face.suppressed ? suppressionNote(face.suppressed)
    : attachment ? title(attachment) + ' · Only printed subroutines remain while hosted' : undefined
  if (disabled) stats.push({ kind: 'suppressed', count: undefined, description: disabled })
  return stats
}
