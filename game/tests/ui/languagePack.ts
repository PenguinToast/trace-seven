import { createRequire } from 'node:module'
import type { translated } from '../../ui/i18n/messages.ts'
import { language, type Catalog } from '../../ui/i18n/translator.ts'

const require = createRequire(import.meta.url)

export function pack(locale: typeof translated[number]) {
  const catalog: Catalog = require('../../data/languages/' + locale + '.json')
  return { ...language(locale, catalog), catalog }
}
