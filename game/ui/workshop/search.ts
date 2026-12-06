import { cards, type Card, type Deck } from '../../catalog.ts'
import type { LocalizedCard } from '../i18n/cards.ts'
import { normalize } from '../../searchText.ts'
import { text } from '../symbols.ts'

export { normalize }

export type LocalizeCard = (card: Card) => LocalizedCard
const original: LocalizeCard = card => card

const compact = (value: string) => value.replaceAll(' ', '')
function plural(word: string) {
  if (/[^aeiou]y$/.test(word)) return word.slice(0, -1) + 'ies'
  return word + (/(s|sh|ch)$/.test(word) ? 'es' : 's')
}

function indexCard(card: Card, localize: LocalizeCard) {
  const faces = [card, ...card.faces]
  const translation = localize(card)
  // A search scoped to an identity's front must not match its reverse.
  if (translation !== card) faces.push(translation, ...translation.faces.slice(0, card.faces.length))
  const titles = faces.map(face => normalize(face.title))
  if (translation.alias) titles.push(normalize(translation.alias))
  const types = [card.type, ...card.subtypes]
  if (card.subtypes.includes('icebreaker')) types.push('ice breaker')
  const fields = [card.side, card.faction, card.set, ...types, ...types.map(plural)]
  if (faces.some(face => face.text.includes('[mu]'))) fields.push('mu')
  if (card.faction === 'haas_bioroid') fields.push('hb')
  if (card.unique) fields.push('unique')
  return {
    titles,
    joined: titles.map(compact),
    fields: fields.map(normalize).flatMap(value => value.includes(' ') ? [value, compact(value)] : value),
    rules: faces.map(face => normalize(text(face.text))),
  }
}

// Keep results canonical. A language change replaces the translation
// function, so old terms disappear without rebuilding the whole catalog.
const indexes = new WeakMap<LocalizeCard, WeakMap<Card, ReturnType<typeof indexCard>>>()
function lookup(card: Card, localize: LocalizeCard) {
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

type Term = { words: string; quoted: boolean }
function parse(query: string) {
  const terms: Term[] = []
  const tests: Test[] = []
  // Keep quoted words together. An unfinished quote still works while typing.
  const tokens = /"([^"]*)"?|([a-z]+)\s*(<=|>=|<|>|=|:)\s*(\d+)(?=\s|$)|\S+/gi
  for (const [raw, phrase, stat, operator, count] of query.matchAll(tokens)) {
    const field = stat?.toLowerCase()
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
export function deckContains(deck: Deck, term: string, localize: LocalizeCard) {
  return [deck.identity, ...Object.keys(deck.cards)].some(id => {
    const card = cards[id]
    if (!card) return false
    const { titles, rules } = lookup(card, localize)
    return titles.some(title => title.includes(term)) || wordStart(rules, { words: term, quoted: false })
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

function ranked(query: string, candidates: readonly Card[], titlesOnly: boolean, localize: LocalizeCard) {
  const { terms, tests } = parse(query)
  const eligible = (card: Card) => tests.every(test => matches(card, test))
  if (!terms.length) return titlesOnly ? [] : candidates.filter(eligible)
  const phrase = terms.map(t => t.words).join(' ')
  const title = compact(phrase)
  const quoted = terms.some(t => t.quoted)
  function rank(card: Card) {
    const { titles, joined, fields, rules } = lookup(card, localize)
    // Match M.I.C., Boi-tatá and similar titles even without separators.
    if (joined.includes(title)) return terms.length * 7
    if (!quoted && joined.some(t => t.startsWith(title))) return terms.length * 6
    let score = 0
    for (const term of terms) {
      if (wordStart(titles, term)) score += 5
      else if (!titlesOnly && fields.includes(term.words)) score += 4
      else if (!titlesOnly && wordStart(fields, term)) score += 3
      else if (!term.quoted && term.words.length >= 4 && joined.some(t => t.includes(compact(term.words)))) score += 2
      else if (!titlesOnly && abilityMatch(rules, term)) score++
      else return 0
    }
    // Prefer a complete ability, then adjacent words over scattered ones.
    if (!titlesOnly && rules.includes(phrase)) return score + 0.75
    if (!titlesOnly && terms.length > 1 && wordStart(rules, { words: phrase, quoted: true })) return score + 0.5
    return score
  }
  return candidates.filter(eligible).map(card => ({ card, score: rank(card) }))
    .filter(hit => hit.score).sort((a, b) => b.score - a.score).map(hit => hit.card)
}

export const searchCards = (query: string, candidates: readonly Card[], localize = original) => ranked(query, candidates, false, localize)
export const searchTitles = (query: string, candidates: readonly Card[], localize = original) => ranked(query, candidates, true, localize)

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

export function suggestTitle(query: string, candidates: readonly Card[], localize = original): string | undefined {
  const name = compact(normalize(query))
  if (name.length < 4 || parse(query).tests.length) return
  let best = name.length < 7 ? 1 : 2
  let suggestion: string | undefined
  for (const card of candidates) {
    for (const title of lookup(card, localize).joined) {
      if (Math.abs(title.length - name.length) > best) continue
      const edits = distance(title, name)
      if (edits === 0) return
      if (edits > best) continue
      suggestion = localize(card).title
      best = edits - 1
    }
  }
  return suggestion
}
