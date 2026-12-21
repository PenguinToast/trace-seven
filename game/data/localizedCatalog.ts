import { readFileSync } from 'node:fs'
import { cards, generatedIds } from '../catalog.ts'
import { cardLanguage } from '../ui/i18n/cards.ts'
import type { Locale } from '../ui/i18n/messages.ts'
import { rebootTranslations } from './rebootTranslations.ts'

// Resolve reused text against the exact original printing before adding
// the Reboot keys. The inspector, printed SVG and audits use one source.
export function localizedCatalog(locale: Exclude<Locale, 'en'>) {
  const catalog: Record<string, string> = JSON.parse(readFileSync(
    new URL('languages/' + locale + '.json', import.meta.url), 'utf8'))
  const base = cardLanguage(locale, key =>
    catalog[key] ?? key.split('\n').map(line => catalog[line] ?? line).join('\n'))
  Object.assign(catalog, rebootTranslations(locale, id => {
    const c = cards[id]
    return { title: base.printedTitle(c), text: base.printedText(c), alias: base.cardAlias(c),
      faces: c.faces.length ? base.card(c).faces : [] }
  }))
  // Encounters and recorded arrows carry the instruction as a message
  // key. Reuse the printed translation in ordinal order. Existing NSG
  // keys have priority, including when two cards share an instruction.
  const arrows = (text: string) => text.replaceAll('↳', '[subroutine]')
    .split('\n').map(line => line.trim()).filter(line => line.startsWith('[subroutine]'))
  for (const id of generatedIds) {
    const c = cards[id]
    if (c?.type !== 'ice') continue
    const original = arrows(c.text).map(line => line.replace(/^\[subroutine\]\s*/, '[subroutine] '))
    if (original.every(key => catalog[key] || catalog[key.replace(/^\[subroutine\]\s*/, '')])) continue
    const translated = arrows(catalog['local/' + c.code + '/text'] ?? base.printedText(c))
    if (translated.length !== original.length) throw Error('Missing printed arrow: ' + locale + '/' + id)
    original.forEach((key, i) => { catalog[key] ??= translated[i] })
  }
  return catalog
}
