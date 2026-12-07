import { cards } from '../../catalog.ts'
import type { Face } from '../../types.ts'

export const title = (f: Face) => f.title || cards[f.id || '']?.title || 'Facedown'
// A parent corporation's name identifies the faction. Its subtitle
// distinguishes the identity. Divisions and Runners go by name.
const parentCorporations = new Set(['Haas-Bioroid', 'Jinteki', 'NBN', 'Weyland Consortium'])
export function identityName(printed: string, original = printed) {
  const [name, subtitle] = printed.split(/\s*:\s+|\s*：\s*/u, 2)
  return subtitle && parentCorporations.has(original.split(/\s*:\s+|\s*：\s*/u, 1)[0]) ? subtitle : name
}

export const nameKey = (name: string) => name.replace(/[’ʼ]/g, "'")

// The available names change with the hand and board. Match them literally
// so each draw doesn't require compiling another Unicode regexp. Prefer the
// full title to a shorter alias and preserve the punctuation of the prose.
export function nameMatcher<T>(names: ReadonlyMap<string, T>) {
  // English titles and server codes can touch CJK prose or particles.
  // Keep boundaries within other scripts, including accented Latin words.
  const titles = [...names.keys()].sort((a, b) => b.length - a.length)
  return (prose: string) => {
    const text = nameKey(prose)
    const parts: { text: string; ref?: T }[] = []
    let end = 0
    for (const { index } of prose.matchAll(/(?:(?<![\p{L}\p{M}\p{N}])|(?<=[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}]))\S/gu)) {
      if (index < end) continue
      const match = titles.find(name => text.startsWith(name, index) &&
        !/^(?![\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}])[\p{L}\p{M}\p{N}]/u.test(prose.slice(index + name.length)))
      if (!match) continue
      if (index > end) parts.push({ text: prose.slice(end, index) })
      end = index + match.length
      parts.push({ text: prose.slice(index, end), ref: names.get(match) })
    }
    if (end < prose.length) parts.push({ text: prose.slice(end) })
    return parts
  }
}
