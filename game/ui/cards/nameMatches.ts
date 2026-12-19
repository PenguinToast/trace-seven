import { cards, type Card } from '../../catalog.ts'
import { normalize } from '../../searchText.ts'
import { cardLanguage } from '../i18n/cards.ts'
import { display } from '../i18n/slots.ts'
import type { Language } from '../i18n/translator.ts'
import { typeLabel } from './labels.ts'

// Cache only public catalogue fields. A loaded language pack replaces the
// Language object, so a switch also replaces its spellings and aliases.
type Entry = { names: string[]; text: string }
const indexes = new WeakMap<Language, WeakMap<Card, Entry>>()
const ambiguous = new WeakMap<Language, Set<string>>()
const english = cardLanguage('en')

// Different designs sometimes share a translated name. Use the same
// qualifier in the picker and on the board, independent of hidden copies,
// the current filter and which other cards the player may name.
export function namingTitle(card: Card, language: Language) {
  const title = language.title({ id: card.id })
  if (title === card.title) return display(title)
  let duplicates = ambiguous.get(language)
  if (!duplicates) {
    duplicates = new Set<string>()
    const seen = new Set<string>()
    for (const id of Object.keys(cards)) {
      const label = language.title({ id }).normalize()
      if (seen.has(label)) duplicates.add(label)
      seen.add(label)
    }
    ambiguous.set(language, duplicates)
  }
  if (!duplicates.has(title.normalize())) return display(title)
  return display(title + ' (' + english.title({ id: card.id }) + ')')
}

export function nameMatch(card: Card, needle: string, language: Language): 'exact' | 'partial' | undefined {
  if (!needle) return 'partial'
  let index = indexes.get(language)
  if (!index) indexes.set(language, index = new WeakMap())
  let entry = index.get(card)
  if (entry === undefined) {
    const spellings = [card.title, language.title({ id: card.id }), namingTitle(card, language), language.cardAlias(card) ?? '']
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
