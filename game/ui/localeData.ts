import { readFile } from 'node:fs/promises'
import type { Plugin } from 'esbuild-wasm'
import { cards, workshopCards } from '../catalog.ts'
import printedTitles from '../data/printedTitles.json' with { type: 'json' }
import { shortClauses } from './i18n/abilityShort.ts'
import { cardTranslations } from './i18n/cards.ts'
import { translated } from './i18n/messages.ts'
import { rows } from './i18n/rows.ts'
import type { Catalog, LocalePack, Rulings, RulingTranslations } from './i18n/translator.ts'

// Use the same order as language(): authored rows override the catalog.
export async function localeData(rulings: Rulings) {
  const packs: Record<string, LocalePack | Catalog | RulingTranslations> = {}
  const published = Object.values(rulings).flat()
  // Card text and UI templates may share a literal key with a ruling.
  const shared = new Set(Object.keys(rows))
  for (const card of Object.values(workshopCards)) for (const face of [card, ...card.faces]) {
    shared.add(face.text)
    for (const line of face.text.split('\n')) shared.add(line)
  }
  const rulingKeys = new Set(published.filter(r => !r.source && !shared.has(r.value)).map(r => r.value))
  for (const [index, locale] of translated.entries()) {
    const catalog: Catalog = JSON.parse(await readFile('data/languages/' + locale + '.json', 'utf8'))
    for (const [key, row] of Object.entries(rows)) catalog[key] = row[index]
    // Use the pinned index's row numbers so translated rulings don't
    // retransmit full English answers. Titles stay available for search.
    const answers: RulingTranslations = {}
    for (const r of published) answers[r.row] = r.source
      ? [catalog['ruling/' + r.row], catalog['ruling/full/' + r.row]]
      : [catalog[r.value]]
    const rules: Catalog = {}
    for (const key of Object.keys(catalog)) {
      if (/^(local|print)\/.+\/text$/.test(key)) rules[key] = catalog[key]
      else if (!key.startsWith('ruling/') && !rulingKeys.has(key)) continue
      delete catalog[key]
    }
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
        contents: 'export const rows={}, englishKeys=new Set(' + JSON.stringify(Object.keys(rows)) + ')',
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
