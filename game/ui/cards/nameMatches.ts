import type { Card } from '../../catalog.ts'
import { normalize } from '../../searchText.ts'
import type { Language } from '../i18n/translator.ts'
import { typeLabel } from './labels.ts'

// Cache only public catalogue fields. A loaded language pack replaces the
// Language object, so a switch also replaces its spellings and aliases.
type Entry = { names: string[]; text: string }
const indexes = new WeakMap<Language, WeakMap<Card, Entry>>()

export function nameMatch(card: Card, needle: string, language: Language): 'exact' | 'partial' | undefined {
  if (!needle) return 'partial'
  let index = indexes.get(language)
  if (!index) indexes.set(language, index = new WeakMap())
  let entry = index.get(card)
  if (entry === undefined) {
    const spellings = [card.title, language.title({ id: card.id }), language.printedTitle(card), language.cardAlias(card) ?? '']
    const titles = [...new Set(spellings)].filter(Boolean).map(normalize)
    const types = [card.type, ...card.subtypes].flatMap(type => [type, typeLabel(type, language.t)])
    // Keep spellings separate so a query cannot match across two labels.
    // Joined titles allow searches such as "mic" for "M.I.C.".
    const names = [...new Set([...titles, ...titles.map(s => s.replaceAll(' ', ''))])]
    entry = { names, text: [...names, ...types.map(normalize)].join('\n') }
    index.set(card, entry)
  }
  if (entry.names.includes(needle)) return 'exact'
  if (entry.text.includes(needle)) return 'partial'
}
