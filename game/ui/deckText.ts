import { canonicalSpelling } from './cards/names.ts'
import { opaque, cardName, msg } from '../engine/messages.ts'
import { MessageError } from '../engine/messageError.ts'
import { baseDesign } from '../reboot.ts'
import { cardLegality, cards, catalogOnly, formatSpec, rebootIds, setNames, type Card, type Deck } from '../catalog.ts'
import { latest } from '../ruleChoice.ts'
import reboot from '../data/rebootPools.json' with { type: 'json' }
import { normalize } from '../searchText.ts'
import { importedName, resolvePrinting } from './deckPrintings.ts'
import type { LocalizeCard } from './workshop/search.ts'

const importable = Object.values(cards).filter(card => !catalogOnly(card))
const titles = new Map(importable.map(card => [normalize(canonicalSpelling(card)), [card]]))
// Text copied from a Reboot list often omits the qualifier. Resolve a
// bare title in the selected edition only. A printing code always wins.
const variants = new Map([...rebootIds].filter(id => baseDesign(id) !== id)
  .map(id => [baseDesign(id), cards[id]]))

function editionCard(card: Card, format?: string) {
  const variant = variants.get(card.id)
  return variant && format && cardLegality(variant, format) === 'legal' ? variant : card
}

const packs = new Set(Object.values(setNames).map(normalize))
type Titles = ReadonlyMap<string, Card[]>
const languages = new WeakMap<LocalizeCard, Titles>()

function cardTitles(localize?: LocalizeCard): Titles {
  if (!localize) return titles
  const cached = languages.get(localize)
  if (cached) return cached
  // Always accept canonical exports. Don't guess when two localized
  // titles normalize to the same spelling.
  const names = new Map(titles)
  for (const card of importable) {
    const local = localize(card)
    for (const name of [local.title, local.printedTitle, local.alias]) {
      if (!name) continue
      const alias = normalize(name)
      if (!alias) continue
      const matches = names.get(alias)
      if (!matches) names.set(alias, [card])
      else if (!matches.includes(card)) names.set(alias, [...matches, card])
    }
  }
  languages.set(localize, names)
  return names
}

const retekiCards = new Set(Object.values(reboot.codes))
export function canShareOnReteki(deck: Deck) {
  return retekiCards.has(deck.identity) && Object.keys(deck.cards).every(id => retekiCards.has(id))
}

// RetekiDB discards parenthesized text before matching cards. A standalone
// footer preserves the edition on a return trip without creating a card row.
const rebootFooter = '(Format: Reboot)'
export function identifiesReboot(text: string) {
  // A published Markdown or BBCode list links back to its actual source;
  // RetekiDB's plain-text footer still says netrunnerdb.com.
  return /^[ \t]*\(Format: Reboot\)[ \t]*$/m.test(text)
    || /^Decklist .*https?:\/\/nrdb\.reteki\.fun\/(?:[a-z]{2}\/)?decklist\/\d+/im.test(text)
}

export function retekiSpelling(id: string) {
  return canonicalSpelling(cards[baseDesign(id)]).replace(/[“”]/g, '"').replaceAll('’', "'").replaceAll('₂', '2')
}

export function exportList(d: Deck) {
  const reboot = formatSpec(d.format)?.pool.family === 'reboot'
  const title = (id: string) => {
    const c = cards[id]
    if (reboot && retekiCards.has(id)) return retekiSpelling(id)
    // A draft may contain an FFG original that would import as the patch.
    const name = canonicalSpelling(c)
    return editionCard(c, d.format) === c ? name : name + ' (' + c.code + ')'
  }
  return [
    title(d.identity),
    '',
    ...Object.entries(d.cards).map(([id, n]) => n + 'x ' + title(id)),
    ...(reboot ? ['', rebootFooter] : []),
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

export class AmbiguousCard extends Error {
  readonly choices: Card[]
  constructor(choices: Card[]) {
    super('Ambiguous card · ' + choices.map(card => card.code).join(', '))
    this.choices = choices
  }
}

function findCard(value: string, names: Titles, reportAmbiguity = false, format?: string) {
  const title = value.replace(/^identity:\s*/i, '').replace(/[•●○★♘]/g, '').trim()
  // Parentheses can belong to the title itself, e.g. Masterwork (v37).
  // Only strip a final pack name or collector number after a full lookup.
  const full = normalize(title)
  const suffix = !names.has(full) && /_?\(([^()]*)\)_?(?:\s+\d+ sets needed)?$/i.exec(title)
  const key = suffix ? normalize(title.slice(0, suffix.index)) : full
  const matches = names.get(key)
  if (!matches) return
  const canonical = titles.get(key)?.[0]
  // The Reboot workshop labels a replaced original when it is present
  // in a draft. Pasting that label must not upgrade it to the patch.
  if (/ \(FFG\)$/i.test(title)) {
    const originals = matches.filter(c => variants.has(c.id))
    if (canonical && originals.includes(canonical)) return canonical
    if (originals.length === 1) return originals[0]
    if (originals.length > 1 && reportAmbiguity) throw new AmbiguousCard(originals)
    return
  }
  // Five-digit printing codes disambiguate names such as the two German
  // Gesamtbild operations. Never let a code silently change the named card.
  if (suffix && /^\d{5}$/.test(suffix[1].trim())) {
    const printed = resolvePrinting(suffix[1].trim())
    if (printed && (matches.includes(printed) || matches.includes(cards[baseDesign(printed.id)]))) return printed
    if (!canonical && reportAmbiguity && matches.length > 1) throw new AmbiguousCard(matches)
    return
  } else if (suffix) {
    // In another UI language a qualifier might look like a pack label.
    // Never drop a conflicting design name. Some sets share a card title.
    const label = normalize(suffix[1])
    const design = titles.get(label)?.[0]
    if (design && !packs.has(label)) return matches.includes(design) ? editionCard(design, format) : undefined
  }
  // French Trade-In prints as Reprise, itself another English title.
  // Without a printing code the canonical export must still round-trip.
  if (canonical) return editionCard(canonical, format)
  const candidates = matches.filter(c => baseDesign(c.id) === c.id || !matches.includes(cards[baseDesign(c.id)]))
    .map(c => editionCard(c, format))
  if (candidates.length === 1) return candidates[0]
  if (reportAmbiguity) throw new AmbiguousCard(candidates)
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
  // An explicitly marked source pins the designs even in a different
  // target format. Let the usual legality check flag ineligible cards.
  const edition = identifiesReboot(text) ? latest('reboot') : format
  const counts: Deck['cards'] = {}
  let identity: Card | undefined
  let name = ''
  const rows = text.trim().split(/\r\n?|\n/).map(plainLine)
  const lines = rows.filter(line => line && line !== rebootFooter)
  if (startsWithDeckName(lines, rows[1] === '', names)) name = lines.shift()!
  for (const line of lines) {
    if (line.startsWith(';;')) {
      // NetrunnerDB's Jinteki.net export has no printed identity row.
      const code = line.match(/^;;\s*identity-code:\s*(.*)$/i)
      if (code) {
        if (identity) throw Error('Use one identity.')
        identity = resolvePrinting(code[1])
        if (identity?.type !== 'identity') throw new MessageError(msg('{0} · {1}', msg('Unknown identity code'), opaque(code[1])))
      }
      const title = line.match(/^;;\s*title:\s*(.*)$/i)
      if (title) name = title[1]
      continue
    }
    if (isMetadata(line)) continue
    const count = line.match(quantity)
    // Pack headings can also name a playable card (e.g. The Source).
    const group = !count && /^(.*)\s\(\d+\)$/.exec(line)
    if (group && packs.has(normalize(group[1]))) continue
    const card = findCard(line.slice(count?.[0].length ?? 0), names, true, edition)
    if (!card) {
      // The grouping heading can be a type, faction or pack name.
      if (group) continue
      throw new MessageError(msg('{0} · {1}', msg('Unknown card'), opaque(line)))
    }
    const n = Number(count?.[1] ?? 1)
    if (card.type === 'identity') {
      if (identity || n !== 1) throw Error('Include exactly one copy of one identity.')
      identity = card
      continue
    }
    if (!count) throw new MessageError(msg('Add a quantity before {0}', cardName(card)))
    const total = (counts[card.id] ?? 0) + n
    if (!n || total > 99) throw new MessageError(msg('Check the quantity for {0}.', cardName(card)))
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
