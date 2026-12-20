import { canonicalSpelling } from '../cards/names.ts'
import { baseDesign } from '../../reboot.ts'
import { catalogKey } from '../i18n/messages.ts'
import { cards, cardFactions, cardSets, generatedIds, setNames, type Card, type Deck } from '../../catalog.ts'
import { requestHistoricalRules } from '../cards/historicalRules.ts'
import { factionName, prettify, typeLabel } from '../cards/labels.ts'
import type { Language } from '../i18n/translator.ts'
import type { LocalizedTitle } from '../i18n/slots.ts'
import { normalize } from '../../searchText.ts'
import { text } from '../symbols.ts'

export { normalize }

export type LocalizeCard = Language['card']

const compact = (value: string) => value.replaceAll(' ', '')
function plural(word: string) {
  if (/[^aeiou]y$/.test(word)) return word.slice(0, -1) + 'ies'
  return word + (/(s|sh|ch)$/.test(word) ? 'es' : 's')
}

function indexCard(card: Card, language: Language) {
  const faces = [card, ...card.faces]
  // A search scoped to an identity's front must not match its reverse.
  const names = new Set<string>(faces.map(face => face.title))
  for (const i of faces.keys()) {
    names.add(language.title({ id: card.id, face: i }))
    names.add(language.printedTitle(card, i))
  }
  const alias = language.cardAlias(card)
  if (alias) names.add(alias)
  // A search for an unqualified title ranks the eligible version first.
  const base = baseDesign(card.id)
  if (base !== card.id) {
    names.add(canonicalSpelling(cards[base]))
    names.add(language.printedTitle(cards[base]))
  }
  const titles = [...names].map(normalize)
  return { titles, joined: titles.map(compact) }
}

function indexRules(card: Card, language: Language) {
  const faces = [card, ...card.faces]
  const translation = language.card(card)
  const localized = [translation, ...translation.faces.slice(0, card.faces.length)]
  if (translation !== card) faces.push(...localized)
  const factions = cardFactions(card)
  const sets = cardSets(card)
  const types = [card.type, ...card.subtypes]
  if (card.subtypes.includes('icebreaker')) types.push('ice breaker')
  const fields = [card.side, ...factions, ...sets, ...sets.map(s => setNames[s] ?? s), ...types, ...types.map(plural)]
  if (faces.some(face => face.text.includes('[mu]'))) fields.push('mu')
  if (factions.includes('haas_bioroid')) fields.push('hb')
  if (card.unique) fields.push('unique')
  const { t } = language
  fields.push(t(catalogKey(prettify(card.side))), ...factions.map(f => t(factionName(f))), ...sets.map(s => t(catalogKey(setNames[s] ?? prettify(s)))),
    ...types.map(type => typeLabel(type, t)))
  if (card.unique) fields.push(t('Unique'))
  const rules = new Set(faces.map(face => text(face.text)))
  for (const face of localized) rules.add(language.text(face.text))
  return {
    fields: [...new Set(fields.map(normalize))].flatMap(value => value.includes(' ') ? [value, compact(value)] : value),
    rules: [...rules].map(normalize),
  }
}

// Printing galleries and restricted-card title searches need no rule or
// field translations. Add those only for ability searches in this language.
type Entry = ReturnType<typeof indexCard> & { details?: ReturnType<typeof indexRules> }
const indexes = new WeakMap<Language, WeakMap<Card, Entry>>()
function lookup(card: Card, localize: Language) {
  let index = indexes.get(localize)
  if (!index) {
    index = new WeakMap()
    indexes.set(localize, index)
  }
  let entry = index.get(card)
  if (!entry) {
    entry = indexCard(card, localize)
    index.set(card, entry)
  }
  return entry
}

const stats = {
  cost: 'cost', strength: 'strength', influence: 'influence', points: 'points',
  advancement: 'advancement', trash: 'trash', mu: 'memory', memory: 'memory', size: 'minSize',
} as const
type Stat = keyof typeof stats
type Test = { field: Stat; operator: string; value: number }

export function searchFields(language: Language) {
  if (language.locale === 'en') return {
    cost: 'cost', strength: 'strength', influence: 'influence', points: 'points',
    advancement: 'advancement', trash: 'trash', mu: 'MU', size: 'size',
  }
  const { t } = language
  return {
    cost: t('Cost'), strength: t('Strength'), influence: t('Influence'), points: t('Points'),
    advancement: t('Advancement requirement'), trash: t('Trash cost'), mu: t('Memory unit'), size: t('Cards'),
  }
}

type Term = { words: string; quoted: boolean }
function parse(query: string, language: Language) {
  const terms: Term[] = []
  const tests: Test[] = []
  // Some field names contain spaces. Match them as a single term only
  // before a comparison, leaving quoted rules and English stat keys intact.
  const aliases = new Map(Object.entries(searchFields(language)).map(([key, label]) => [label.toLowerCase(), key]))
  const fields = [...aliases.keys()].map(s => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')
  const tokens = new RegExp(String.raw`"([^"]*)"?|(${fields}|[a-z]+)\s*(<=|>=|<|>|=|:)\s*(\d+)(?=\s|$)|\S+`, 'giu')
  for (const [raw, phrase, stat, operator, count] of query.matchAll(tokens)) {
    const field = stat && (aliases.get(stat.toLowerCase()) ?? stat.toLowerCase())
    if (field && Object.hasOwn(stats, field)) {
      tests.push({ field: field as Stat, operator, value: Number(count) })
    } else {
      const words = normalize(text(phrase ?? raw))
      if (words) terms.push({ words, quoted: phrase !== undefined && raw.endsWith('"') })
    }
  }
  return { terms, tests }
}

function matches(card: Card, { field, operator, value }: Test) {
  if (field === 'size' && card.type !== 'identity') return false
  const n = field === 'influence' && card.type === 'identity' ? card.limit : card[stats[field]]
  if (n === null) return false
  switch (operator) {
    case '<': return n < value
    case '<=': return n <= value
    case '>': return n > value
    case '>=': return n >= value
    default: return n === value
  }
}

function wordStart(fields: string[], { words, quoted }: Term) {
  // A name or ability in these scripts need not have spaces between words.
  if (/[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}]/u.test(words))
    return fields.some(value => value.includes(words))
  const needle = ' ' + words + (quoted ? ' ' : '')
  return fields.some(value => (' ' + value + ' ').includes(needle))
}

// Reuse the catalog index across saved decks instead of duplicating every
// translated ability in the search text of every list that includes it.
export function deckContains(deck: Deck, term: string, localize: Language) {
  return [deck.identity, ...Object.keys(deck.cards)].some(id => {
    const card = cards[id]
    if (!card) return false
    if (generatedIds.has(id)) requestHistoricalRules()
    const entry = lookup(card, localize)
    return entry.titles.some(title => title.includes(term)) ||
      wordStart((entry.details ??= indexRules(card, localize)).rules, { words: term, quoted: false })
  })
}

// A search for "tags" should also find abilities that give a single tag.
// Quoted rules text stays literal.
function abilityMatch(rules: string[], term: Term) {
  if (wordStart(rules, term)) return true
  if (term.quoted || term.words.length < 4 || !term.words.endsWith('s')) return false
  const singular = term.words.slice(0, -1)
  return plural(singular) === term.words &&
    wordStart(rules, { words: singular, quoted: true })
}

function ranked(query: string, candidates: readonly Card[], titlesOnly: boolean, localize: Language) {
  const { terms, tests } = parse(query, localize)
  const eligible = (card: Card) => tests.every(test => matches(card, test))
  let historical = false
  if (!terms.length) return { hits: titlesOnly ? [] : candidates.filter(eligible), historical }
  const phrase = terms.map(t => t.words).join(' ')
  const title = compact(phrase)
  const quoted = terms.some(t => t.quoted)
  function rank(card: Card) {
    if (!titlesOnly && generatedIds.has(card.id)) historical = true
    const entry = lookup(card, localize)
    const { titles, joined } = entry
    // Match M.I.C., Boi-tatá and similar titles even without separators.
    if (joined.includes(title)) return terms.length * 7
    if (!quoted && joined.some(t => t.startsWith(title))) return terms.length * 6
    const details = titlesOnly ? undefined : entry.details ??= indexRules(card, localize)
    let score = 0
    for (const term of terms) {
      if (wordStart(titles, term)) score += 5
      else if (details?.fields.includes(term.words)) score += 4
      else if (details && wordStart(details.fields, term)) score += 3
      else if (!term.quoted && term.words.length >= 4 && joined.some(t => t.includes(compact(term.words)))) score += 2
      else if (details && abilityMatch(details.rules, term)) score++
      else return 0
    }
    // Prefer a complete ability, then adjacent words over scattered ones.
    if (details?.rules.includes(phrase)) return score + 0.75
    if (details && terms.length > 1 && wordStart(details.rules, { words: phrase, quoted: true })) return score + 0.5
    return score
  }
  const hits = candidates.filter(eligible).map(card => ({ card, score: rank(card) }))
    .filter(hit => hit.score).sort((a, b) => b.score - a.score).map(hit => hit.card)
  if (historical) requestHistoricalRules()
  return { hits, historical }
}

export const searchResults = (query: string, candidates: readonly Card[], localize: Language) => ranked(query, candidates, false, localize)
export const searchCards = (query: string, candidates: readonly Card[], localize: Language) => searchResults(query, candidates, localize).hits
export const searchTitles = (query: string, candidates: readonly Card[], localize: Language) => ranked(query, candidates, true, localize).hits

// A single misplaced adjacent pair counts as one typo, just like a
// missing, extra or substituted letter. Used only for an empty result.
function distance(a: string, b: string) {
  let previous = Array.from({ length: b.length + 1 }, (_, i) => i)
  let older = previous
  for (let i = 1; i <= a.length; i++) {
    const row = [i]
    for (let j = 1; j <= b.length; j++) {
      const different = a[i - 1] === b[j - 1] ? 0 : 1
      row.push(Math.min(row[j - 1] + 1, previous[j] + 1, previous[j - 1] + different))
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1])
        row[j] = Math.min(row[j], older[j - 2] + 1)
    }
    older = previous
    previous = row
  }
  return previous[b.length]
}

export function suggestTitle(query: string, candidates: readonly Card[], localize: Language): LocalizedTitle | undefined {
  const name = compact(normalize(query))
  if (name.length < 4 || parse(query, localize).tests.length) return
  let best = name.length < 7 ? 1 : 2
  let suggestion: LocalizedTitle | undefined
  for (const card of candidates) {
    for (const title of lookup(card, localize).joined) {
      if (Math.abs(title.length - name.length) > best) continue
      const edits = distance(title, name)
      if (edits === 0) return
      if (edits > best) continue
      suggestion = localize.title(card)
      best = edits - 1
    }
  }
  return suggestion
}
