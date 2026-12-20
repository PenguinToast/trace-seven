import { localizedCatalog } from '../../data/localizedCatalog.ts'
import type { translated } from '../../ui/i18n/messages.ts'
import { language, type Catalog } from '../../ui/i18n/translator.ts'

const packs = new Map<string, ReturnType<typeof language> & { catalog: Catalog }>()

export function pack(locale: typeof translated[number]) {
  const cached = packs.get(locale)
  if (cached) return cached
  const catalog: Catalog = localizedCatalog(locale)
  const result = { ...language(locale, catalog), catalog }
  packs.set(locale, result)
  return result
}
