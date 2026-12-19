import { readFile } from 'node:fs/promises'
import type { Plugin } from 'esbuild-wasm'
import { cards } from '../catalog.ts'
import printedTitles from '../data/printedTitles.json' with { type: 'json' }
import { shortClauses } from './i18n/abilityShort.ts'
import { cardTranslations } from './i18n/cards.ts'
import { translated } from './i18n/messages.ts'
import { rows } from './i18n/rows.ts'
import type { Catalog, LocalePack } from './i18n/translator.ts'

// Use the same order as language(): authored rows override the catalog.
export async function localeData() {
  const packs: Record<string, LocalePack> = {}
  for (const [index, locale] of translated.entries()) {
    const catalog: Catalog = JSON.parse(await readFile('data/languages/' + locale + '.json', 'utf8'))
    for (const [key, row] of Object.entries(rows)) catalog[key] = row[index]
    packs['locale-' + locale] = { catalog, cards: cardTranslations(locale) }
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
