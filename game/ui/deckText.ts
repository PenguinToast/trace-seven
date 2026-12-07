import { cards, type Card, type Deck } from '../catalog.ts'
import { normalize } from '../searchText.ts'
import { importedName, resolvePrinting } from './deckPrintings.ts'
import type { LocalizeCard } from './workshop/search.ts'

const titles = new Map(Object.values(cards).map(card => [normalize(card.title), card]))
type Titles = ReadonlyMap<string, Card | undefined>
const languages = new WeakMap<LocalizeCard, Titles>()

function cardTitles(localize?: LocalizeCard): Titles {
  if (!localize) return titles
  const cached = languages.get(localize)
  if (cached) return cached
  // Always accept canonical exports. Don't guess when two localized
  // titles normalize to the same spelling.
  const names = new Map<string, Card | undefined>(titles)
  for (const card of Object.values(cards)) {
    const local = localize(card)
    for (const name of [local.title, local.alias]) {
      if (!name) continue
      const alias = normalize(name)
      if (!alias || titles.has(alias)) continue
      if (!names.has(alias)) names.set(alias, card)
      else if (names.get(alias) !== card) names.set(alias, undefined)
    }
  }
  languages.set(localize, names)
  return names
}

export function exportList(d: Deck) {
  return [
    cards[d.identity].title,
    '',
    ...Object.entries(d.cards).map(([id, n]) => n + 'x ' + cards[id].title),
  ].join('\n')
}

// NetrunnerDB's Markdown and BBCode exports wrap the same rows as its
// clipboard text. Keep the link labels and never follow embedded links.
function plainLine(line: string) {
  return line.trim()
    .replace(/^#{1,3}\s*|^[-*•]\s+/, '')
    .replace(/\[([^\[\]]+)\]\(https?:\/\/[^)]*\)/gi, '$1')
    .replace(/\[\/?(?:b|i|url|color)(?:=[^\]]*)?\]/gi, '')
    .trim()
}

function findCard(value: string, names: Titles) {
  const title = value.replace(/^identity:\s*/i, '').replace(/[•●○★♘]/g, '').trim()
  // Parentheses can belong to the title itself, e.g. Masterwork (v37).
  // Only strip a final pack name or collector number after a full lookup.
  const key = normalize(title)
  if (names.has(key)) return names.get(key)
  const bare = title.replace(/_?\([^()]*\)_?(?:\s+\d+ sets needed)?$/i, '')
  return names.get(normalize(bare))
}

function isMetadata(line: string) {
  return /^\d+\s+(?:influence spent|agenda points|cards)(?:\s*\(.*\))?$/i.test(line)
    || /^(?:Cards up to |Decklist published on |Deck built on |Warning: )/i.test(line)
}

const quantity = /^(\d+)(?:\s*[x×])?\s+/i

function startsWithDeckName(lines: string[], separated: boolean, names: Titles) {
  const [first, second] = lines
  if (!second || first.startsWith(';;') || findCard(second, names)?.type !== 'identity') return false
  const count = first.match(quantity)
  // Clipboard titles like “2026 Finals” have a blank line before the
  // identity. Keep an explicit “3x …” or a real counted card as a card row.
  if (count) return separated && !/[x×]/i.test(count[0]) && !findCard(first.slice(count[0].length), names)
  return findCard(first, names)?.type !== 'identity' || (separated && first === second)
}

export function parseList(text: string, format: string, fallbackName = '', localize?: LocalizeCard): Deck {
  const names = cardTitles(localize)
  const counts: Deck['cards'] = {}
  let identity: Card | undefined
  let name = ''
  const rows = text.trim().split(/\r\n?|\n/).map(plainLine)
  const lines = rows.filter(Boolean)
  if (startsWithDeckName(lines, rows[1] === '', names)) name = lines.shift()!
  for (const line of lines) {
    if (line.startsWith(';;')) {
      // NetrunnerDB's Jinteki.net export has no printed identity row.
      const code = line.match(/^;;\s*identity-code:\s*(.*)$/i)
      if (code) {
        if (identity) throw Error('Use one identity.')
        identity = resolvePrinting(code[1])
        if (identity?.type !== 'identity') throw Error('Unknown identity code · ' + code[1])
      }
      const title = line.match(/^;;\s*title:\s*(.*)$/i)
      if (title) name = title[1]
      continue
    }
    if (isMetadata(line)) continue
    const count = line.match(quantity)
    const card = findCard(line.slice(count?.[0].length ?? 0), names)
    if (!card) {
      // The grouping heading can be a type, faction or pack name.
      if (!count && /\s\(\d+\)$/.test(line)) continue
      throw Error('Unknown card · ' + line)
    }
    const n = Number(count?.[1] ?? 1)
    if (card.type === 'identity') {
      if (identity || n !== 1) throw Error('Include exactly one copy of one identity.')
      identity = card
      continue
    }
    if (!count) throw Error('Add a quantity before ' + card.title)
    const total = (counts[card.id] ?? 0) + n
    if (!n || total > 99) throw Error('Check the quantity for ' + card.title + '.')
    counts[card.id] = total
  }
  if (!identity) throw Error('Include the complete identity title.')
  return {
    identity: identity.id,
    side: identity.side,
    format,
    cards: counts,
    name: importedName(name || fallbackName, identity, localize),
  }
}
