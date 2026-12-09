import { createRequire } from 'node:module'
import type { translated } from '../../ui/i18n/messages.ts'
import { language, type Catalog } from '../../ui/i18n/translator.ts'

const require = createRequire(import.meta.url)
const packs = new Map<string, ReturnType<typeof language> & { catalog: Catalog }>()

export function pack(locale: typeof translated[number]) {
  const cached = packs.get(locale)
  if (cached) return cached
  const catalog: Catalog = require('../../data/languages/' + locale + '.json')
  const result = { ...language(locale, catalog), catalog }
  packs.set(locale, result)
  return result
}
