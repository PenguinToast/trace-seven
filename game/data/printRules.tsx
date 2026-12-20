import { renderToStaticMarkup } from 'react-dom/server'
import { cards } from '../catalog.ts'
import { language } from '../ui/i18n/translator.ts'
import { Glyph } from '../ui/icons.tsx'
import { symbolParts } from '../ui/symbols.ts'
import { typeLabel } from '../ui/cards/labels.ts'
import { translated } from '../ui/i18n/messages.ts'
import { readFileSync } from 'node:fs'

// Use the same named-card substitutions and symbols as the inspector, including identity backs.
const locale = translated.find(l => l === (process.argv[2] ?? 'zh-Hant'))
if (!locale) throw Error('Unknown print language')
const pack = language(locale, JSON.parse(readFileSync(new URL('./languages/' + locale + '.json', import.meta.url), 'utf8')))
const rules: Record<string, string> = {}
const titles: Record<string, string> = {}
const types: Record<string, string> = {}
const symbols: Record<string, string> = {}
for (const card of Object.values(cards)) {
  const localized = pack.card(card)
  for (const [i, face] of [localized, ...localized.faces].entries()) {
    const key = i ? card.code + '/' + i : card.code
    rules[key] = face.text
    // English qualifiers distinguish colliding titles in the inspector.
    // They are not part of the lettering on the card.
    titles[key] = face.printedTitle ?? face.title
    // The catalog stores front subtypes. Two identities change subtype when flipped.
    const subtypes = key === '26066/1' ? ['digital'] : i && card.code === '36036' ? ['department'] : card.subtypes
    types[key] = typeLabel(card.type, pack.t) +
      (subtypes.length ? ' · ' + subtypes.map(s => typeLabel(s, pack.t)).join(' – ') : '')
    for (const part of symbolParts(face.text) ?? []) {
      if (typeof part !== 'string') {
        const key = part.raw.match(/\[[\w-]+\]/)?.[0]
        if (key) symbols[key] ??= renderToStaticMarkup(<Glyph name={part.icon} />)
      }
    }
  }
}
console.log(JSON.stringify({ rules, titles, types, symbols }))
