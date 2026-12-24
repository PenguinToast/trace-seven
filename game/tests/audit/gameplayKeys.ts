import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { localizedCatalog } from '../../data/localizedCatalog.ts'
import { translated } from '../../ui/i18n/messages.ts'

// Use the same check for a single local test and the union of gameplay
// messages from the release suite. Some keys come from printed card text.
export function gameplayTranslations() {
  const packs = new Map<string, Record<string, string>>()
  return (key: string) => {
    for (const locale of translated) {
      if (!packs.has(locale)) packs.set(locale, JSON.parse(readFileSync('data/languages/' + locale + '.json', 'utf8')))
      let pack = packs.get(locale)!
      if (!Object.hasOwn(pack, key) && !Object.hasOwn(pack, '[subroutine] ' + key)) {
        pack = localizedCatalog(locale)
        packs.set(locale, pack)
      }
      assert.ok(Object.hasOwn(pack, key) || Object.hasOwn(pack, '[subroutine] ' + key), locale + ' missing gameplay key ' + key)
    }
  }
}
