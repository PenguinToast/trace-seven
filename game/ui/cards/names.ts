import type { LocalizedTitle, PrintedTitle } from '../i18n/slots.ts'
import { cardAlias, cardName, msg } from '../../engine/messages.ts'
import { cards, printedFace } from '../../catalog.ts'
import { formerSystemTitles } from '../../heist/physical.ts'
import printedTitles from '../../data/printedTitles.json' with { type: 'json' }
import type { Face } from '../../types.ts'

// Search keys, wire messages and deck exports use the original spelling.
// This value is deliberately incompatible with every card display slot.
export function canonicalSpelling(card: { title: string }): PrintedTitle
export function canonicalSpelling(card?: { title?: string }): PrintedTitle | undefined
export function canonicalSpelling(card?: { title?: string }) { return card?.title }

// A replay may supply the former title alongside the public design ID.
// In that case use the current printing. Keep other projected labels intact.
export function titleOverride(f: Pick<Face, 'id' | 'title' | 'face'>) {
  if (f.title && f.id && !f.face && f.title === formerSystemTitles.get(f.id)) return
  return f.title
}
export const title = (f: Face) => titleOverride(f) || cards[f.id || '']?.title || 'Facedown'
// The seat projection decides which public design and face may be named.
export function titleMessage(f: Face) {
  const card = f.id && cards[f.id]
  if (!card) return f.title ? cardAlias(f.title) : msg('Facedown')
  const print = printedFace(card, f.face)
  const label = titleOverride(f)
  return label && label !== print.title ? cardAlias(label) : cardName(print)
}

// A parent corporation's name identifies the faction. Its subtitle
// distinguishes the identity. Divisions and Runners go by name.
const parentCorporations = new Set(['Haas-Bioroid', 'Jinteki', 'NBN', 'Weyland Consortium'])
const separator = /\s*:\s+|\s*：\s*/u
// Compact labels often receive only the displayed title. Index the exact
// printings of the parent identities so a translated faction name still
// selects its subtitle without treating a similarly named division as one.
const parentPrintings = new Set<string>()
for (const card of Object.values(cards)) {
  if (card.type !== 'identity' || !parentCorporations.has(card.title.split(separator, 1)[0])) continue
  for (const sheet of Object.values<Record<string, string>>(printedTitles)) {
    if (sheet[card.code]) parentPrintings.add(sheet[card.code])
  }
}
// Canonical names are also used in imports, saved messages and comparisons.
// This version deliberately cannot produce a display title.
export function originalIdentityName(printed: string, original = printed): string {
  // Keep the edition even when shortening a Runner name drops its subtitle.
  const edition = printed.match(/ \((?:Reboot|FFG)\)$/)?.[0]
  if (edition)
    return originalIdentityName(printed.slice(0, -edition.length), original.replace(/ \((?:Reboot|FFG)\)$/, '')) + edition
  // The distinguishing subtitle can be inside an English qualifier.
  // Splitting there would make the two identity faces identical again.
  if (/ \([^()]*:\s[^()]*\)$/u.test(printed)) return printed
  const [name, subtitle] = printed.split(separator, 2)
  return subtitle && (parentPrintings.has(printed) || parentCorporations.has(original.split(separator, 1)[0])) ? subtitle : name
}

// Native element children and accessible labels accept arbitrary strings.
// Keep the card-name slot typed even when the host element is generic.
export const cardLabel = (title: LocalizedTitle) => title

type IdentitySource = Face | { title: string }
export function identityName(label: LocalizedTitle, original?: IdentitySource): LocalizedTitle
export function identityName(label: LocalizedTitle, original?: IdentitySource) {
  return originalIdentityName(label, original && ('uid' in original ? title(original) : original.title))
}

// Short board plates may show a quoted alias. Keep a disambiguating
// qualifier intact even if it contains the nickname in quotation marks.
export function plateName(title: LocalizedTitle): LocalizedTitle
export function plateName(title: LocalizedTitle) {
  return title.endsWith(')') ? title : title.match(/["“]([^"”]+)["”]/)?.[1] ?? identityName(title)
}

// User deck names stay literal, even after switching languages. Only the
// secondary label can be omitted when the localized name already appears.
export function secondaryIdentity(deckName: string, printed: LocalizedTitle, original: { title: string }) {
  const identity = identityName(printed, original)
  // A release or collection prefix can accompany the full identity title.
  // Match whole labels only. A word inside a custom name can be incidental.
  const labels = deckName.trim().normalize().split(/\s+·\s+/u)
  return labels.includes(identity.normalize()) || labels.includes(printed.normalize()) ? undefined : identity
}

// Drop only identity subtitles. Other titles can also contain a colon.
export function compactName(face: Face, printed: LocalizedTitle) {
  const card = face.id && cards[face.id]
  return card && card.type === 'identity' ? identityName(printed, card) : printed
}

export const nameKey = (name: string) => name.replace(/[’ʼ]/g, "'")

// The available names change with the hand and board. Match them literally
// so each draw doesn't require compiling another Unicode regexp. Prefer the
// full title to a shorter alias and preserve the punctuation of the prose.
export function nameMatcher<T>(names: ReadonlyMap<string, T>) {
  // English titles and server codes can touch CJK prose or particles.
  // Keep boundaries within other scripts, including accented Latin words.
  let titles: string[] | undefined
  return (prose: string) => {
    const text = nameKey(prose)
    // Decision headings often consist of one complete card title.
    if (names.has(text)) return [{ text: prose, ref: names.get(text) }]
    titles ??= [...names.keys()].sort((a, b) => b.length - a.length)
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
