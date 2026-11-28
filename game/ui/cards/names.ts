import { cards } from '../../catalog.ts'
import type { Face } from '../../types.ts'

export const title = (f: Face) => f.title || cards[f.id || '']?.title || 'Facedown'
// A parent corporation's name identifies the faction. Its subtitle
// distinguishes the identity. Divisions and Runners go by name.
const parentCorporations = new Set(['Haas-Bioroid', 'Jinteki', 'NBN', 'Weyland Consortium'])
export function identityName(printed: string) {
  const [name, subtitle] = printed.split(': ')
  return subtitle && parentCorporations.has(name) ? subtitle : name
}

export const nameKey = (name: string) => name.replace(/[’ʼ]/g, "'")

// Keep punctuation and accents in names, and never match Server 1 inside Server 10.
export function namePattern(names: Iterable<string>) {
  const list = [...names].sort((a, b) => b.length - a.length)
    .map(name => nameKey(name).replace(/[.*+?^$(){}|[\]\\]/g, '\\$&').replaceAll("'", "['’ʼ]"))
  return new RegExp('(?<![\\p{L}\\p{N}])(' + list.join('|') + ')(?![\\p{L}\\p{N}])', 'u')
}
