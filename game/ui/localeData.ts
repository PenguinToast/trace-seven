import { localizedCatalog } from '../data/localizedCatalog.ts'
import type { Plugin } from 'esbuild-wasm'
import { cards, workshopCards } from '../catalog.ts'
import printedTitles from '../data/printedTitles.json' with { type: 'json' }
import { gameTips } from '../gameTips.ts'
import releaseNotes from '../server/releaseNotes.json' with { type: 'json' }
import { shortClauses } from './i18n/abilityShort.ts'
import { cardTranslations } from './i18n/cards.ts'
import { translated } from './i18n/messages.ts'
import { rows } from './i18n/rows.ts'
import { placeholders, type Catalog, type LocalePack, type Rulings, type RulingTranslations } from './i18n/translator.ts'

// Notes use the same exact source keys as the rest of the interface.
// Keep reused labels available with the dialog closed. checkLanguages
// flags any new overlap before a shared translation can leave the game.
const noteKeys = new Set(releaseNotes.flatMap(entry => [entry.title, ...entry.changes]))
const shared = new Set<string>([
  'Achievements', 'Blast radius', 'Card animations', 'Card art', 'From Grip to Heap', 'From R&D to Archives',
  'Ice subroutines', 'Live pointers', 'Low Orbit', 'Manage labels', 'Match controls', 'Match log', 'Name a card',
  'Opponent alerts', 'Opponent moves', 'Opponent’s hand', 'Preferred hand', 'Public cards', 'Reboot',
  'Recurring credits', 'Removed from game', 'Seats & spectators', 'Simultaneous abilities', 'View full card',
  'Watch solution',
  'When you can use a card in Archives or the heap, open that pile from the action panel. If only one card is available, the button shows its name.',
  ...Object.values(gameTips).flatMap(tip => [tip.title, tip.message, tip.instruction, ...tip.guide]),
])
for (const card of Object.values(workshopCards)) for (const face of [card, ...card.faces]) {
  shared.add(face.text)
  for (const line of face.text.split('\n')) shared.add(line)
}
export const notesOnly = new Set([...noteKeys].filter(key => !shared.has(key)))

// Use the same order as language(): authored rows override the catalog.
export async function localeData(rulings: Rulings) {
  const packs: Record<string, LocalePack | Catalog | RulingTranslations> = {}
  const published = Object.values(rulings).flat()
  // Card text and UI templates may share a literal key with a ruling.
  const rulingKeys = new Set(published.filter(r => !r.source && !shared.has(r.value) && !Object.hasOwn(rows, r.value)).map(r => r.value))
  for (const [index, locale] of translated.entries()) {
    const catalog: Catalog = localizedCatalog(locale)
    for (const [key, row] of Object.entries(rows)) catalog[key] = row[index]
    // Use the pinned index's row numbers so translated rulings don't
    // retransmit full English answers. Titles stay available for search.
    const answers: RulingTranslations = {}
    for (const r of published) answers[r.row] = r.source
      ? [catalog['ruling/' + r.row], catalog['ruling/full/' + r.row]]
      : [catalog[r.value]]
    const notes: Catalog = {}
    for (const key of noteKeys) {
      notes[key] = catalog[key]
      if (notesOnly.has(key)) delete catalog[key]
    }
    const rules: Catalog = {}
    for (const key of Object.keys(catalog)) {
      if (/^(local|print)\/.+\/text$/.test(key)) rules[key] = catalog[key]
      else if (!key.startsWith('ruling/') && !rulingKeys.has(key)) continue
      delete catalog[key]
    }
    for (const part of [catalog, rules, notes]) for (const [key, value] of Object.entries(part)) {
      if (!value || placeholders(key) !== placeholders(value)) throw Error('Invalid ' + locale + ' template: ' + key)
    }
    packs['notes-' + locale] = notes
    packs['locale-' + locale] = { catalog, cards: cardTranslations(locale) }
    packs['rules-' + locale] = rules
    packs['rulings-' + locale] = answers
  }
  return packs
}

// Only the production browser build reads the generated packs. The media
// renderer, audits and standalone walkthroughs use the authored data.
export function localeRows(): Plugin {
  // Compact corporation labels can arrive as title-only strings. names.ts
  // needs those identity spellings even before a language is selected.
  const identities = new Set(Object.values(cards).filter(c => c.type === 'identity').map(c => c.code))
  const titles = Object.fromEntries(Object.entries(printedTitles).map(([locale, sheet]) =>
    [locale, Object.fromEntries(Object.entries(sheet).filter(([code]) => identities.has(code)))]))
  return {
    name: 'browser-language-packs',
    setup(build) {
      build.onLoad({ filter: /[\\/]i18n[\\/]rows\.ts$/ }, () => ({
        // English renders its literal keys. Only the source audits need
        // a separate dictionary of authored English templates.
        contents: 'export const rows={}',
      }))
      build.onLoad({ filter: /[\\/]i18n[\\/]abilityShort\.ts$/ }, () => ({
        contents: 'export const shortClauses=new Map(' + JSON.stringify([...shortClauses]) + ')',
      }))
      build.onLoad({ filter: /[\\/]data[\\/]printedTitles\.json$/ }, () => ({
        contents: JSON.stringify(titles), loader: 'json',
      }))
      build.onLoad({ filter: /[\\/]data[\\/](?:gameTitles|translations)\.json$/ }, () => ({
        contents: '{}', loader: 'json',
      }))
    },
  }
}
